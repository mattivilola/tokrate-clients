import CryptoKit
import Foundation

/// One model call: a step whose metadata carries the usage message.
struct AntigravityModelCall: Sendable {
    let stepIndex: Int64
    let executionID: String?
    let createdAt: AntigravityInstant
    let completedAt: AntigravityInstant
    let outputTokens: Int
    let thinkingTokens: Int
    let inputTokens: Int
    let cacheReadTokens: Int
    let generationIndex: Int64
    let generation: AntigravityGeneration?

    var durationSeconds: TimeInterval { completedAt.seconds(since: createdAt) }

    /// Whether the call counts as one response under the shared response rules.
    var qualifiesAsResponse: Bool {
        ResponseSpeed.qualifies(outputTokens: outputTokens, durationSeconds: durationSeconds)
    }
}

/// An execution (one agent run from the user's prompt to its final answer) that finished and reads
/// completely, with the turn it measures.
struct AntigravityFinishedExecution: Sendable {
    let executionID: String
    let metric: TurnMetric
}

/// Builds measurements from the decoded rows of one conversation database. Pure: no file access, no
/// clock, so the contract's rules ("Antigravity (0.1.18)") can be tested directly.
struct AntigravityTurnBuilder: Sendable {
    static let client = "antigravity"
    static let parserVersion = "antigravity-conversation-v1"
    static let metricVersion = "antigravity-observed-execution-v1"

    let conversationID: String
    /// Where the conversation ran, from the folder its database was found in.
    let surface: ToolSurface
    let steps: [AntigravityStep]
    let executors: [AntigravityExecutor]
    /// Decoded generations by `gen_metadata.idx`; a missing entry is a generation that is absent or unreadable.
    let generations: [Int64: AntigravityGeneration]

    /// Every model call whose timestamps read completely and in order, whatever its execution's state.
    var modelCalls: [AntigravityModelCall] {
        steps.compactMap(modelCall)
    }

    /// The finished executions that produce a record. Each is emitted by the caller once.
    func finishedExecutions() -> [AntigravityFinishedExecution] {
        var stepsByExecution: [String: [AntigravityStep]] = [:]
        for step in steps { if let id = step.executionID { stepsByExecution[id, default: []].append(step) } }
        let generationUse = Dictionary(grouping: steps.filter(\.isModelCall), by: \.generationIndex).mapValues(\.count)
        // An execution id with more than one executor row is ambiguous and skipped.
        let executorsByID = Dictionary(grouping: executors, by: \.executionID).compactMapValues { $0.count == 1 ? $0[0] : nil }
        return executorsByID.values.sorted { $0.executionID < $1.executionID }.compactMap { executor in
            guard executor.isFinished, let steps = stepsByExecution[executor.executionID],
                  let metric = turn(for: executor, steps: steps, generationUse: generationUse) else { return nil }
            return AntigravityFinishedExecution(executionID: executor.executionID, metric: metric)
        }
    }

    /// The effort of the executor that ran a call, read against the call's own model.
    func effort(of call: AntigravityModelCall) -> String? {
        guard let executionID = call.executionID else { return nil }
        let matching = executors.filter { $0.executionID == executionID }
        guard matching.count == 1, let executor = matching.first else { return nil }
        return AntigravityModelID.effort(variantID: executor.variantID, model: call.generation?.model)
    }

    // MARK: Rules

    private func modelCall(_ step: AntigravityStep) -> AntigravityModelCall? {
        guard let usage = step.usage, !step.hasUnreadableField,
              let created = step.createdAt, let completed = step.completedAt, completed >= created else { return nil }
        return AntigravityModelCall(
            stepIndex: step.idx, executionID: step.executionID, createdAt: created, completedAt: completed,
            outputTokens: usage.outputTokens, thinkingTokens: usage.thinkingTokens,
            inputTokens: usage.inputTokens, cacheReadTokens: usage.cacheReadTokens,
            generationIndex: step.generationIndex, generation: generations[step.generationIndex]
        )
    }

    private func turn(for executor: AntigravityExecutor, steps: [AntigravityStep], generationUse: [Int64: Int]) -> TurnMetric? {
        let modelSteps = steps.filter(\.isModelCall)
        // Every step of the run must read completely, and every model call must have ordered timestamps.
        guard !modelSteps.isEmpty, !steps.contains(where: \.hasUnreadableField) else { return nil }
        let calls = modelSteps.compactMap(modelCall)
        guard calls.count == modelSteps.count,
              let startedAt = steps.compactMap(\.createdAt).min(),
              let completedAt = steps.compactMap({ $0.completedAt ?? $0.createdAt }).max() else { return nil }
        let duration = completedAt.seconds(since: startedAt)
        let outputTokens = calls.reduce(0) { $0 + $1.outputTokens }
        guard duration.isFinite, duration > 0,
              ResponseSpeed.isPlausibleTurnThroughput(outputTokens: outputTokens, durationSeconds: duration) else { return nil }

        // All model calls need a generation, and they must agree, for the turn to have a model.
        let names = calls.map { $0.generation?.model }
        let model: String? = names.first.flatMap { $0 }.flatMap { first in names.allSatisfy { $0 == first } ? first : nil }
        let provider = model != nil && calls.allSatisfy({ $0.generation?.provider == "google" }) ? "google" : "unknown"

        let firstCall = calls.min { $0.createdAt < $1.createdAt }
        let ttft = firstCall.flatMap { first -> Double? in
            guard model != nil, generationUse[first.generationIndex] == 1,
                  calls.filter({ $0.createdAt == first.createdAt }).count == 1,
                  let value = first.generation?.ttftSeconds, value <= first.durationSeconds else { return nil }
            return value
        }

        // Keep the historical earliest-call field above. This separate aggregate counts every model
        // call, while only including TTFTs with a unique generation link and timing inside that call.
        let callTtft: CallTTFT? = model == nil ? nil : {
            var totalMs = 0.0
            var bins = Array(repeating: 0, count: CallTTFT.upperBoundsMs.count)
            for call in calls {
                guard generationUse[call.generationIndex] == 1,
                      let seconds = call.generation?.ttftSeconds,
                      seconds.isFinite, seconds > 0, seconds <= call.durationSeconds else { continue }
                let milliseconds = seconds * 1_000
                guard milliseconds.isFinite, milliseconds <= CallTTFT.upperBoundsMs.last! else { continue }
                totalMs += milliseconds
                if let bin = CallTTFT.upperBoundsMs.firstIndex(where: { milliseconds <= $0 }) { bins[bin] += 1 }
            }
            return CallTTFT(calls: calls.count, totalMs: totalMs, bins: bins)
        }()

        let responses = calls.filter(\.qualifiesAsResponse)
        let responseTokens = responses.reduce(0) { $0 + $1.outputTokens }
        let responseSeconds = responses.reduce(0) { $0 + $1.durationSeconds }
        var promptUsage = PromptSizeUsageAccumulator()
        var promptInputTotal = 0
        var promptReadTotal = 0
        var promptTotalsValid = true
        for call in calls {
            let (requestInput, requestOverflow) = call.inputTokens.addingReportingOverflow(call.cacheReadTokens)
            let (nextInput, inputOverflow) = promptInputTotal.addingReportingOverflow(requestInput)
            let (nextRead, readOverflow) = promptReadTotal.addingReportingOverflow(call.cacheReadTokens)
            guard !(requestOverflow || inputOverflow || readOverflow) else {
                promptTotalsValid = false
                promptUsage.invalidate()
                continue
            }
            promptInputTotal = nextInput
            promptReadTotal = nextRead
            promptUsage.record(id: String(call.stepIndex), inputTokens: requestInput, cacheReadInputTokens: call.cacheReadTokens)
        }
        let reportedPromptInput = promptTotalsValid ? promptInputTotal : nil
        let reportedPromptRead = promptTotalsValid ? promptReadTotal : nil
        let promptSizeBuckets = promptUsage.buckets(inputTokens: reportedPromptInput, cacheReadInputTokens: reportedPromptRead)
        let digest = SHA256.hash(data: Data("antigravity|\(conversationID)|\(executor.executionID)".utf8))
        let metric = TurnMetric(
            id: digest.map { String(format: "%02x", $0) }.joined(),
            completedAt: completedAt.date,
            model: model,
            outputTokens: outputTokens,
            durationSeconds: duration,
            codexTTFTSeconds: nil,
            antigravityTTFTSeconds: ttft,
            callTtft: callTtft,
            turnThroughputTPS: Double(outputTokens) / duration,
            streamingTPS: nil,
            client: surface == .other ? T3Runtime.client : Self.client,
            clientVersion: nil,
            parserVersion: Self.parserVersion,
            metricVersion: Self.metricVersion,
            reasoningOutputTokens: calls.reduce(0) { $0 + $1.thinkingTokens },
            sourceKind: "primary",
            provider: provider,
            reasoningEffort: AntigravityModelID.effort(variantID: executor.variantID, model: model),
            responseOutputTokens: responses.isEmpty ? nil : responseTokens,
            responseDurationSeconds: responses.isEmpty ? nil : responseSeconds,
            responseCount: responses.isEmpty ? nil : responses.count,
            // Subagent work started by this run is not part of its tokens and cannot be attributed yet:
            // the turn stays pending (shown locally, never shared) instead of claiming zero.
            delegatedOutputTokens: steps.contains(where: \.hasSubtrajectory) ? nil : 0,
            surface: surface,
            // 9.2 counts the uncached input, 9.5 the cache reads; the total includes both. Cache
            // writes are not recorded. TurnMetric drops an inconsistent set.
            inputTokens: reportedPromptInput,
            cacheReadInputTokens: reportedPromptRead,
            cacheWriteInputTokens: nil,
            promptSizeBuckets: promptSizeBuckets
        )
        let hasResponse = metric.responseOutputTokens != nil
        return hasResponse && !metric.hasPlausibleResponseTiming ? metric.withoutResponseTiming() : metric
    }
}
