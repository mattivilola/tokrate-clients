# Tokrate local metrics contract

Version 1 is derived from the observed Codex session JSONL structure available in Codex 0.159.2. That event layout is not a stable public API. Unsupported and legacy `token_count` events are ignored.

## Source interpretation

- A record is emitted only for a completed `event_msg` / `task_complete` turn with a valid `turn_token_usage.output_tokens` total and a positive whole-turn duration.
- `outputTokens` is Codex's per-turn output token count and may include reasoning output. Repeated usage records are cumulative totals; Tokrate uses the latest reported total instead of adding them.
- `durationSeconds` uses Codex's `duration_ms`, or derives elapsed time from valid start and completion timestamps when the duration is null or missing.
- `turnThroughputTPS` is `outputTokens / durationSeconds`. It includes tool time, waits, and reasoning time, so it is a completed-turn throughput metric rather than generation speed.
- `codexTTFTSeconds` carries Codex's `time_to_first_token_ms` value. It is Codex-reported TTFT and does not claim first visible text timing.
- `streamingTPS` is always `null` until a verified generation-only source is available. Tokrate never subtracts tool duration to estimate it.
- A model is `null` when absent or when more than one model is observed during a turn. Agent sessions marked by `parent_thread_id` or `agent_path`, or a structured subagent source, are omitted to avoid silently combining subagent work; from 0.1.16 the output of spawned child sessions is counted separately as delegated output (see "Delegated output and efficiency indicator (0.1.16)").
- Incomplete/aborted turns, malformed lines, non-finite values, negative values, missing output totals, and invalid durations produce no record.

## JSON representation

`tokrate inspect <path>` prints the normalized metric records of a local file, for example (abridged; each record carries every `TurnMetric` field, including client, parser and metric versions, reasoning effort, response-speed totals, surface, prompt-cache counts, delegated output tokens and provider region, with `null` where a value is unknown):

```json
{
  "schemaVersion": 1,
  "metrics": [
    {
      "id": "<64-character SHA-256 pseudonym>",
      "completedAt": "2026-10-03T10:00:10Z",
      "model": "example-model",
      "outputTokens": 200,
      "durationSeconds": 10,
      "codexTTFTSeconds": null,
      "turnThroughputTPS": 20,
      "streamingTPS": null
    }
  ]
}
```

The ID is a local SHA-256 digest of the session and turn identifiers for deduplication. Raw identifiers and source paths are never emitted or persisted. No prompts, response bodies, account fields, or other source event payload fields enter the normalized record. The native app's local file stores only this versioned metric record collection and prunes entries older than seven days. Optional metadata includes sanitized Codex client version, reasoning-output tokens, provider (`openai` or `unknown`), and source kind. Recognized CLI, VS Code/desktop, and exec sessions are primary; absent or unrecognized source metadata is unknown. Only explicit OpenAI provider metadata is classified as OpenAI.

Monitoring starts automatically on launch. From 0.1.11, sharing starts only after affirmative consent: “Yes, let's contribute” or “Only for local use”. Legacy ON without current consent requires reconfirmation; saved OFF remains OFF. Enabling presents the notice; disabling is immediate. Only turns completed after this launch or the latest successful enable/retry are eligible; old turns are never backfilled. Sample records use the JSON allowlist in `SharedSample.swift`, a random UUID instead of the local digest, a five-minute UTC time bucket, and explicit nulls for missing numeric fields. Sample records retain `schemaVersion` 1. From 0.1.22, their signed request envelope uses `schemaVersion` 2 and can also carry request-count entries; see "Request outcomes (0.1.22)". See the README for saved preferences, queue, Keychain failure/retry, and request-lifetime behavior.

## Dashboard presentation

A persisted model/provider/Codex-version cohort selection scopes the gauge, rolling 24-hour / 7-day chart, summaries, history, menu-bar value and matching community data. The latest completed cohort is the initial selection. All models displays separate comparison rows without pooling a headline rate or slowdown signal. The static gauge shows the selected cohort’s latest eligible completed turn in the chosen range; it never measures live decoding. Summary medians use individual eligible turns, not chart-bucket averages. Throughput eligibility requires at least 20 output tokens. Median/min/max and sample counts are independent for throughput and reported TTFT; missing measurements stay unavailable. The full history table is bounded to 500 matching rows.

Personal baseline signals use last 24 hours versus the preceding six days within the exact cohort. Each metric independently requires 5 recent eligible measurements and a last observation within 60 minutes; its baseline requires 20 eligible measurements across at least two days. TTFT eligibility is independent of the throughput token minimum. Positive baseline medians are required. Throughput must decrease at least 30%, or TTFT increase at least 50% and one second. The UI labels insufficient/stale baselines and possible workload changes. This descriptive heuristic is separate from the public detector; no OS notifications or provider-intent inference is made. Recorded reasoning effort stays separate, while Fast/service mode and task complexity are not controlled, and model quality is not measured.

## Public aggregation and reporting counts

The payload is performance telemetry, not browsing or behavioral analytics. It excludes user content and account details. A stable random signing key makes contributions pseudonymous: the service stores the public-key hash with accepted samples, and retains a minimal hash/first-report/last-report registry for lifetime reporting-installation counts. No extra install beacon or tracking event is sent. Never-reporting installations cannot be counted. Samples expire after 30 days; the minimal registry persists and backups may retain data longer.

Normal aggregate publication requires 10 contributors and 50 eligible turns. The launch-only administrator-controlled Early data mode lowers publication coverage to one reporting installation and one eligible turn, with a public small-sample label. Such an aggregate may describe one installation; no contributor identity is published. The slowdown detector keeps its stricter coverage requirements.

Local summaries may include unknown-source turns preserved in local history; community comparisons use only reported primary-client samples. Explicit subagent sessions are excluded by the current parser.

## Explicit reasoning effort (0.1.6)

The parser reads only `turn_context.payload.effort` for the same turn ID. Allowed values are `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`, and `ultra`. Missing, invalid or conflicting values become `unknown`. No inference uses reasoning-output tokens, global settings or Fast mode. Local decoding remains compatible with records that omit the optional field. New uploads include `reasoningEffort`; schemaVersion remains 1. Older server submissions without it normalize to unknown.

Local cohort selections now include effort; legacy three-part selections restore as unknown. Public cohort IDs retain model/provider/clientVersion/parserVersion/metricVersion first, followed by effort and coding client. The native client uses this exact scope for community comparisons.

## Decision summaries (0.1.7)

Local recent observations cover 15 minutes. A 24-hour comparison uses the immediately preceding 24 hours and needs five eligible measurements per period and a nonzero previous median before calculating percentage change. Throughput and TTFT eligibility are independent. The seven-day retention cannot support a previous seven-day comparison. These descriptive comparisons do not replace the personal slowdown detector.

Optional public cohort fields `recent`, `comparison`, and `signals` keep older cached responses decodable. Public periods end at the latest complete five-minute boundary and preserve model/provider/client version/parser/metric/effort identity. Community signals retain independent contributor floors even during early publication. Processing freshness does not imply recent observations or worldwide provider health; geography, quality and Fast mode remain unknown.

## Multiple coding tools (0.1.9)

`client` identifies the coding tool and is independent of inference `provider`. Carry `client`, `parserVersion`, and `metricVersion` in saved history and uploads; old records without them decode as Codex / codex-rollout-v1 / turn-v1. Exact local/community cohorts include model, provider, tool, source version, parser, metric and effort. Provider stays unknown absent explicit routing evidence; model family is not routing evidence.

| Tool | Parser | Metric | Scope |
| --- | --- | --- | --- |
| Codex | codex-rollout-v2 (v1 before 0.1.14) | turn-v1 | Existing completed-turn accounting, plus response speed |
| Claude Code | claude-transcript-v4 (v3 before 0.1.14) | claude-observed-turn-v1 | Human prompt through terminal response in the primary transcript; unique API message usage, plus response speed |
| Claude Code subagent | claude-transcript-v4 (v3 before 0.1.14) | claude-observed-subagent-turn-v1 | Subagent task prompt through its terminal response; sourceKind `subagent` |
| Grok Build | grok-session-v2 (v1 before 0.1.15) | grok-observed-work-turn-v1 | Matched completed work-turn events and usage; includes nested agent output, plus whole-turn response speed (see "Grok Build response speed (0.1.15)") |
| Antigravity | antigravity-conversation-v1 | antigravity-observed-execution-v1 | One finished agent execution (prompt through final answer, including tools and waiting) from the local conversation database, plus per-model-call response speed (see "Antigravity (0.1.18)") |
| OpenCode | opencode-db-v1 | opencode-observed-turn-v1 | Prompt through final answer of a primary session from the local OpenCode database, plus per-model-call response speed and subagent sessions as delegated output (see "OpenCode (0.1.18)") |
| Kimi Code | kimi-wire-v1 | kimi-observed-turn-v1 | Prompt through final answer of the main agent in the Kimi Code CLI or the Kimi desktop app, plus per-model-call response speed and subagent turns as delegated output (see "Kimi Code (0.1.21)") |

Claude/Grok TTFT and streaming rate are null. Reasoning token details are not added to output tokens. Exclude ambiguous/incomplete windows rather than fabricate timing. Claude tool-result records are not human turn starts; deduplicate repeated content blocks by API message ID. Primary turns exclude sidechains; subagent transcripts are measured separately (0.1.12, below). Grok usage timestamps record persistence after completion: require exact session/unique turn-number joins (Grok events `turn_number` is 0-based while the usage ledger `turnNumber` is 1-based, so event turn N joins ledger turn N+1), usage time from one second before to 60 seconds after completion, and no later than the next known primary start. The 60-second cap is a conservative Tokrate bound; incomplete/colliding/ambiguous joins are excluded, repeated snapshots are deduplicated, and child sessions are not separately counted. Grok model attribution requires exactly one modelUsage entry: older missing breakdowns stay Unknown even if a selected/primary model is recorded. Grok reasoning effort comes only from the session folder's `summary.json` `reasoning_effort` (64 KiB cap; nothing else is retained, and `chat_history.jsonl` is never read). Because the user can change it between turns, a turn gets an effort only when it started while Tokrate was already watching the session and the value read at start equals the value at emission; turns read during initial catch-up or after a change stay Unknown.

Default roots are `~/.claude/projects` (or `CLAUDE_CONFIG_DIR/projects`) and `~/.grok/sessions` (or `GROK_HOME/sessions`). Only source metadata and numeric usage are retained. Raw messages, paths, session IDs, diagnostic logs and auth data are never uploaded. The same saved OFF and future-only sharing behavior applies to all tools. Unknown geography/provider/model must not be presented as a provider health signal. Rates with different metric versions cannot be ranked interchangeably.

## Software update traffic

From 0.1.10, automatic software update checks are independently configurable and on by default. Sharing OFF still blocks contribution/board requests, not update requests. Updates use a fixed platform/channel feed, no contributor key or measurements, and embedded public-key signature verification. Sparkle system-profile reporting is disabled. Installation requires user action. UI, README and website must disclose the separate switch and ordinary infrastructure network metadata. Native fixture smoke must disable all updater network activity.

## Claude Code transcript v2 and subagent turns (0.1.12; current rules are v3 below)

Claude metrics emitted by 0.1.12 carry parser `claude-transcript-v2`; earlier versions emitted `claude-transcript-v1`. Both stay displayable locally as separate cohorts. From 0.1.13 new metrics carry `claude-transcript-v3` (next section) and `SharedSample` refuses to share v1 and v2 Claude records. The primary metric version stays `claude-observed-turn-v1`. The turn rules below still apply in v3, refined by the origin and synchronisation rules.

A turn starts at a human text user record and ends at the first assistant message with `stop_reason` `end_turn` or `stop_sequence`. Output tokens are summed over unique API message IDs across the whole turn. The v2 rules are:

- **Mid-turn messages.** A human text message sent while the turn is still active continues the turn: the original start time, accumulated messages, model, effort and client version are kept, and the turn identity stays the original prompt. It continues only if its timestamp is at most 30 minutes after the latest user or assistant record already consumed in that turn (tool-result records count as activity). Otherwise the stale turn is discarded and the message starts a new turn.
- **Interruptions.** A user record whose content (a string or a text block) starts with `[Request interrupted by user` discards the in-progress turn and does not start a new one.
- **Synthetic messages.** An assistant message whose model is `<synthetic>` (client-generated placeholder or error text) invalidates the turn. When that turn reaches a terminal stop reason it emits nothing. Synthetic messages never make the model ambiguous.
- **Meta records.** User records marked `isMeta` are ignored for turn starts and interjections.

Subagent transcripts (`<session>/subagents/agent-<id>.jsonl`) are read with the same turn rules but accept records marked `isSidechain: true`, `userType: external` and a safe `agentId` instead of the primary predicate. Their `.meta.json` files are not read; the model comes from assistant records. A subagent turn runs from the task prompt (or a later follow-up prompt, which is a separate turn) to its terminal response and includes tools and waiting. Metrics use client `claude-code`, parser `claude-transcript-v2` (v3 from 0.1.13), metric `claude-observed-subagent-turn-v1`, sourceKind `subagent`, provider `unknown` (attributed from 0.1.13, see below) and no TTFT. The local digest hashes `sessionId|agentId|userTurnUUID`, so subagent identities never collide with primary turns. The UI labels this metric "Subagent turn speed": subagent task prompt to final answer, including tools and waiting.

Subagent and primary turns are separate local cohorts (metric version and source differ) and are never pooled or ranked against each other. Subagent samples are shared exactly like primary ones, through the same allowlist with `sourceKind` `subagent`. The Mac app watches primary and subagent transcript files with two independent monitors under the same root, each with the existing live-tail/archive fairness, byte budgets and 2,000-file limit, so subagent files cannot starve primary monitoring.

## Claude Code transcript v3: origin-aware prompts and mid-file start (0.1.13)

Claude metrics from 0.1.13 carry parser `claude-transcript-v3`; metric versions are unchanged and cohorts of different parser versions stay separate. The v3 tuples `(claude-code, claude-transcript-v3, claude-observed-turn-v1)` and `(…, claude-observed-subagent-turn-v1)` are the only Claude tuples that are shared. v1 and v2 tuples remain supported for local display only.

**Origin-aware prompts.** Current Claude Code writes `origin: {kind: …}` on user records. For a user record that is not a tool result and has a parseable timestamp:

- If `origin` is an object, only these kinds are prompts: `human` in a primary transcript; `human` or `coordinator` in a subagent transcript. Any other kind (for example `task-notification`, a background event delivered as a non-meta user string record) is activity only: it extends the turn's last-activity time like a tool result and never starts a turn, continues one as an interjection or discards one. An object without a `kind` is not a prompt.
- If `origin` is absent (older Claude Code versions), the v2 rules apply unchanged.
- A subagent follow-up prompt (SendMessage to a running subagent) arrives in the subagent file as a user record with `origin.kind` `coordinator` and `isMeta: true`. In subagent scope it is a prompt despite `isMeta`: it continues an active turn within 30 minutes, otherwise it starts a new turn (the v2 rules). Every other `isMeta` record stays ignored. The subagent's first task prompt has no origin and no `isMeta`.
- Interruption detection is unchanged.

**Mid-file start synchronisation.** The live reader starts at a recent tail offset, so it can see the end of a turn whose start it never saw. A Claude parser whose reader started mid-file (a recent-tail reader with offset greater than 0) begins unsynchronised: it ignores prompts, so it starts no turns, until it has seen either an assistant record with stop reason `end_turn` or `stop_sequence`, or a user prompt whose `parentUuid` key is present and JSON null (an absent key does not synchronise). From then on the normal rules apply. Archive readers and tail readers whose offset clamps to 0 read from the start and are always synchronised. The archive reader measures the turns the tail reader skipped; the existing local ID deduplication removes the overlap.

**Codex start requirement.** The Codex parser emits a turn only if that parser instance observed the turn's `task_started` event, unconditionally. A completion without an observed start emits nothing. This removes model-less Codex turns measured when the app launches in the middle of a turn, whose `turn_context` was never read.

## Claude Code provider attribution and model ids (0.1.13)

Provider is attributed from explicit evidence only and never from the model name.

Each consumed non-synthetic assistant record (primary and subagent scope) yields at most one provider from its `message.id` and top-level `requestId`:

| Evidence | Provider |
| --- | --- |
| `message.id` matches `^msg_bdrk_[A-Za-z0-9]{8,64}$` | `amazon-bedrock` |
| `message.id` matches `^msg_vrtx_[A-Za-z0-9]{8,64}$` | `google-vertex` |
| `message.id` matches `^msg_01[A-Za-z0-9]{22}$` and `requestId` matches `^req_[A-Za-z0-9]{20,40}$` | `anthropic` |
| anything else | no evidence for that record |

The turn provider is that provider when every counted assistant record in the turn produced the same evidence. If any record lacks evidence or two records differ, the provider is `unknown`. Rationale: the Anthropic API returns `msg_01…` message IDs with `req_…` request IDs, AWS documents Bedrock Claude message IDs of the form `msg_bdrk_01…`, and Google documents Vertex Claude IDs of the form `msg_vrtx_01…`.

Claude model IDs are normalised before the safe-identifier check, and the normalised value is used for the turn's model-consistency comparison:

- Bedrock `^(?:[a-z]{2,6}(?:-[a-z]+)?\.)?anthropic\.(claude-[a-z0-9.-]+?)(?:-v[0-9]+(?::[0-9]+)?)?$` yields the captured model: `us.anthropic.claude-sonnet-4-5-20250929-v1:0` becomes `claude-sonnet-4-5-20250929`, `anthropic.claude-3-haiku-20240307-v1:0` becomes `claude-3-haiku-20240307`, `global.anthropic.claude-opus-4-6-v1` becomes `claude-opus-4-6`.
- Vertex `^(claude-[a-z0-9.-]+)@([0-9]{8})$` becomes `\1-\2`: `claude-sonnet-4-5@20250929` becomes `claude-sonnet-4-5-20250929`.
- Anything else containing `:`, `/` or other unsafe characters after normalisation (for example Bedrock ARNs and application inference profiles) leaves the model unknown. `<synthetic>` handling is unchanged.

Sharing accepts the providers `openai`, `anthropic`, `xai` and `unknown` for every client, and `amazon-bedrock` and `google-vertex` only for client `claude-code`; other clients carrying them are not shared. The local cohort identity and the community board ID use the same provider allowlist.

Limitation: subagent measurement requires Claude Code versions that write `<session>/subagents/agent-*.jsonl`. Older 2.0.x layouts place `agent-*.jsonl` directly in the project folder; their subagent turns are not measured, while primary turns are.

On the Mac, the default roots can be overridden in Settings > Sources (Codex session folder, Claude Code projects folder, Grok Build sessions folder), because Finder-launched apps do not inherit `CLAUDE_CONFIG_DIR` or `GROK_HOME`. Environment variables remain the defaults when set. A chosen folder is persisted in user defaults as a path plus a security-scoped bookmark, applies only while monitoring is paused, and **Reset to default** removes it.


## Response speed (0.1.14)

Response speed (contract name `response-v1`) is the primary metric from 0.1.14. It is the output-token rate **while the model is responding**: tools and the user's own time are excluded. Turn speed stays as a secondary metric because it mostly measures workload (tool runs, automated check-ins): Sonnet subagents showed 3.6 tok/s turn speed against about 116 tok/s per response on real data. UI vocabulary: "Response speed · tok/s"; definition line "Output tokens per second while the model is responding — tools and your time excluded." Response speed is one definition across coding tools and source kinds; it never claims to be streaming speed.

### What counts as a response

A **response** is one API response. For each response:

- **start** is the timestamp of the latest record that triggered the request, **end** is the timestamp of the response's last record, and `duration = end − start`.
- It **qualifies** when its output tokens are at least 200 (`RESPONSE_MIN_OUTPUT_TOKENS`), `0 < duration ≤ 600 s`, and it is not synthetic. Output tokens include thinking/reasoning tokens, exactly as turn speed does.

Per turn three optional fields are recorded: `responseOutputTokens` (sum of the qualifying responses' output tokens), `responseDurationSeconds` (sum of their durations) and `responseCount` (how many qualified). They are all absent when no response qualified or when the source cannot provide per-response timing. Turn response speed is `responseOutputTokens / responseDurationSeconds`. Only responses that began inside the reported turn are counted; a turn that is discarded (interrupted, synthetic, unsynchronised, incomplete usage) reports no turn and therefore no response fields. Metric versions are unchanged; the emitted record carries a new measurement, so parser versions are `claude-transcript-v4` and `codex-rollout-v2` (earlier parser versions stay displayable locally; records saved before 0.1.14 decode with no response fields and Codex records without a parser version decode as `codex-rollout-v1`). Cohorts of different parser versions stay separate for turn speed; response speed merges a model across them.

### Claude Code

A response is one unique `message.id` (all records that share it). Primary and subagent transcripts use the same rules.

- **start**: the timestamp of the record whose `uuid` equals the `parentUuid` of the response's *first* assistant record, when that record was seen in this file (any type: real data shows the parent is usually an `attachment` record written just before the request, sometimes a meta or regular user record) and its timestamp is not later than the first assistant record's. Otherwise (parent missing, forgotten or later) the fallback is the timestamp of the latest user-type record before the response's first record: a human prompt, a `tool_result`, a notification or any `isMeta` record. A user record written while the response streams never moves its start. The parser remembers a bounded `uuid → timestamp` map of the last 4,096 accepted records per file, reset on file replacement. Bookkeeping `attachment` records (`deferred_tools_record`) are not request triggers; see "Measurement sanity (0.1.16)".
- **end**: the timestamp of the last assistant record with that `message.id`.
- **tokens**: the largest `message.usage.output_tokens` over the message's records (live files carry partial counts on the earlier records and the final count on the last).
- Messages with the model `<synthetic>`, a missing or unsafe `message.id`, or missing usage never qualify.

**Terminal hold.** About a third of `end_turn` messages are written thinking-first: the first record already carries `stop_reason` `end_turn` with a partial usage snapshot and the text block follows in another record with the same `message.id`. After a terminal record (`end_turn` or `stop_sequence`) the turn is therefore **pending**. Further records with the same `message.id` update its usage and end time. The turn (and its final response) closes when:

1. a record with a different `message.id`, or any user-type record, arrives; or
2. at the end of a poll in which the reader is caught up with the file, the pending message's latest content block is not `thinking`; or
3. the pending turn has waited 30 seconds (checked at the end of a poll with the injectable poll clock); or
4. the read is an archive or command-line read and the end of the file is reached.

The turn's `completedAt` is the timestamp of the terminal message's last record. A completed (stop-reason carrying) non-terminal response closes the same way (rules 1, 2, 3, 4) and is then final.

### Codex

Codex rollouts record one `token_usage_record` per API response. Its payload (`turn_id`, `response_id`, `usage`, `turn_token_usage`) has `usage`, the response's own token usage, and `turn_token_usage`, the cumulative turn total (the per-response outputs sum to the turn total). The record's own top-level `timestamp` is the response end. Per-response counts, types and timestamps were checked against real rollouts under Codex 0.159.2.

- **tokens**: `usage.output_tokens` (includes reasoning output, as the turn metric's output does). The `token_count` event's `last_token_usage` repeats the same numbers, sometimes more than once per response; it is not used.
- **start**: the timestamp of the latest *trigger* record before the response's first output item. Triggers are `event_msg` `task_started`, a `response_item` `message` with role `user`, any `response_item` whose type ends in `_output` (`function_call_output`, `custom_tool_call_output`, …) and a `response_item` `agent_message` (a message delivered from another agent). Output items are the other `response_item` types (`reasoning`, `function_call`, `custom_tool_call`, assistant `message`, …); developer messages are ignored. A trigger arriving after the first output item (before the usage record) does not move the start.
- **end**: the usage record's `timestamp`. Records are deduplicated by `response_id` within a turn. A response needs a known start (a trigger seen by this parser instance).
- The turn still completes at `task_complete` as before and must have been observed to start. Agent sessions are excluded as before.

### Grok Build

From 0.1.15 (parser `grok-session-v2`) Grok Build turns carry response speed; see "Grok Build response speed (0.1.15)" below. Records saved by earlier versions (`grok-session-v1`) have no response fields and keep displaying as turn speed only.

### Live response stream (local only)

The parsers also expose each qualifying response as it completes (model, provider, client, sourceKind, metricVersion = the turn metric version, effort, completedAt, output tokens, duration). The Mac app keeps the latest 200 in memory. They are never persisted, uploaded or shared, and carry no prompt, response, path or session identifier. They come only from live (tail) readers or archive readers, and only for responses completed after the monitor started, so replaying history never fakes a "live" value.

For the live stream responses are timed file-wide: also responses outside a human turn (for example after a notification) and in turns that are later discarded. A response is left out only for its own problems: synthetic, unsafe or missing id, missing usage, no trigger before it, tokens below 200 or a duration outside `(0, 600]`. Per-turn response fields still count only responses inside the turn.

### Menu bar, gauge and automatic model

- **Live value**: the median of the last 5 live responses of the followed model (model and provider) that completed within the last 10 minutes. The popover gauge shows the same value with the caption "last 5 responses · 2 min ago"; with no live value it shows the selected cohort's latest turn response speed and its relative time, and for a cohort without response data (for example Grok Build history recorded before 0.1.15) its latest turn speed labelled as turn speed. From 0.1.18 the menu-bar (tray) value is that same reading, computed by one shared function, so it never shows "— tok/s" while the popover has a value; "— tok/s" means no measurement in scope or paused monitoring. The delta line compares with the 24-hour median of the model's per-turn response speed. The gauge scale rule is unchanged but computed over response speeds. Accessibility label pattern: "Tokrate, Anthropic, Codex, response speed: 112.4 tokens per second" (live), "…response speed of the latest turn: …" or "…turn speed of the latest turn: …" (fallbacks).
- **Selection**: "Auto (most active)" is the default (a saved "latest" selection migrates to Auto); "Auto within a coding tool" restricts Auto to one tool; specific cohorts can still be pinned. Auto evaluates the live stream (qualifying responses only): the candidate is the model and provider with the most response output tokens in the last 3 minutes. The active model changes when the candidate has led continuously for at least 30 seconds, or at once when the active model has no qualifying response left in that window (0.1.18; before: 10 minutes, 2 minutes). With no live responses at all it falls back to the cohort of the most recent turn with response data, else the most recent turn.
- **Provider badge** (Settings > General, default on): a small filled circle with a white letter before the number: Anthropic (`claude-` models, or provider anthropic) terracotta `#D97757` "A"; OpenAI (`gpt-*`, `o<digit>*`, `codex*`, or provider openai) green `#10A37F` "O"; xAI (`grok-*`, or provider xai) black circle with a white "X" in a light menu bar and a white circle with a black "X" in a dark one; otherwise a neutral grey dot. Letters only, no company logos.
- **Coding tool chip** (0.1.18, Settings > General "Show coding tool chip", default on): the neutral two-letter tool chip of the reading's coding tool (the newest live response's tool, else the fallback turn's tool) after the provider badge.
- **Lists**: "Your models" and Compare all rank by the per-turn response speed median, grouped by model and provider across coding tools and source kinds, with turn speed as secondary text; Compare all can switch to Turn speed, which keeps the measurement groups. The trend chart defaults to response speed and can switch to turn speed (and first token when reported). The personal slower-than-usual signal and the 24-hour comparison use response speed, and fall back to turn speed for sources without response data; turn speed stays in Details. The history window adds a response-speed column (tok/s and response count).

### Sharing

`SharedSample` adds `responseOutputTokens` (Int), `responseDurationMs` (Double) and `responseCount` (Int), always encoded (null when absent) from 0.1.14. They are shared only when `1 ≤ responseOutputTokens ≤ outputTokens`, `0 < responseCount ≤ responseOutputTokens`, `responseDurationMs ≤ durationMs` and the implied speed is at most 2,000 tok/s; from 0.1.16 also `responseOutputTokens ≥ 200 × responseCount` and `responseDurationMs ≤ 600,000 × responseCount` (see "Measurement sanity (0.1.16)"); otherwise all three are null. `appVersion` is `0.1.18` (0.1.17 before).

## Grok Build response speed (0.1.15)

Grok Build records output tokens per turn, not per response, so its response speed is a whole-turn average over all model calls (short calls included). It is computed from `events.jsonl` and the `usage.json` ledger only; `updates.jsonl` and `chat_history.jsonl` are never read.

For a completed primary turn, while no nested agent frame is open:

1. A **generation window** per model call: `loop_started` opens it (closing a still-open one at that timestamp); the first following `tool_started`, or the primary `turn_ended`, closes it. Later `tool_started` events of the same call (parallel tools) and the tool and permission time that follows do nothing. Each window must satisfy `0 < duration ≤ 600 s`, otherwise the turn has no response timing.
2. Any nested `turn_started` (subagent or otherwise) inside the primary turn means the turn has no response timing: the ledger's output includes the nested output.
3. `responseCount` is the window count, which must be at least 1 and equal the ledger row's `modelCalls` when the row has one (a row without it accepts the window count; a malformed value does not).
4. `responseOutputTokens` is the turn's ledger `outputTokens` and `responseDurationSeconds` is the sum of the windows.
5. The shared response rules then apply: tokens ≥ 200 × `responseCount` (an average of at least 200 output tokens per call), tokens ≤ the turn's output tokens, duration ≤ the turn duration, and at most 2,000 tok/s. Otherwise all three fields are null.

Until 0.1.17 Grok contributed no live response. From 0.1.18 each primary Grok turn that completes after launch and whose response timing qualifies is one live entry (id = turn id, value = the turn's response average), so Auto can follow Grok Build and the live value covers it; the entry is a whole-turn response average, not a single response. Sums of windows matched Grok's own API duration within 0.2 s on three real turns (179.9 s, 99.2 s and 41.3 s; 9, 6 and 3 model calls, equal to the ledger's `modelCalls`; 69.7, 81.0 and 68.5 tok/s). Metric version `grok-observed-work-turn-v1` and record ids are unchanged; parser version becomes `grok-session-v2`, and `grok-session-v1` stays displayable locally.

Copy. Short note (row and badge tooltips, app caption): "Grok Build: average over all model calls in a turn". Explanation (methodology, info popovers and app help): "Grok Build records output tokens per turn, not per response, so its response speed is the turn's output tokens divided by the time its model calls spent generating (tool runs and permission waits excluded). Short calls are included, which can make it read lower than per-response measurements from Codex and Claude Code. Turns with nested agents are not counted." The Mac chart shows "No response speed for these Grok Build turns: they were recorded before Tokrate 0.1.15." for Grok history that has none.

## Measurement sanity (0.1.16)

Three rules keep physically impossible numbers out of every view and upload. No parser or metric versions change.

1. **`deferred_tools_record` is not a request trigger.** Claude Code writes an `attachment` record with `attachment.type` `deferred_tools_record` when the API response *arrives*, in the same millisecond as the response's first assistant record, which names it as `parentUuid`. Taking its timestamp as the request start collapsed the response duration (336 output tokens in 0.002 s, 167,992 tok/s). When the parser remembers its `uuid → timestamp` map, such a record is remembered under its own parent's timestamp (so chains resolve to the first real trigger) and not at all when the parent is unknown, which falls back to the latest user-type record. Primary and subagent transcripts, per-turn response fields and the live response stream all share this rule. On real transcripts 847 of 6,916 responses had such a parent and 401 of 2,103 qualifying responses (19%) were inflated: their median read 284 tok/s instead of 90 tok/s, with a maximum of 572,973; after the fix the maximum over all real transcripts is 206 tok/s.
2. **2,000 tok/s is a measurement bound.** A response qualifies only when `outputTokens / duration ≤ 2,000` (`ResponseSpeed.maximumTokensPerSecond`), for Claude Code and Codex per-turn sums and the live stream alike. A turn whose whole-turn throughput exceeds 2,000 tok/s is a measurement error: Codex, Claude Code (primary and subagent) and Grok Build emit no record for it, like any other invalid duration. Grok's response rule 5 uses the same constant. History saved by earlier builds is cleaned when it loads: such turns are dropped.
3. **One response-validity rule.** The three response fields are valid only when `1 ≤ responseCount`, `responseOutputTokens ≥ 200 × responseCount`, `responseOutputTokens ≤ outputTokens`, `0 < responseDurationSeconds ≤ 600 × responseCount`, `responseDurationSeconds ≤ durationSeconds` and the implied speed is at most 2,000 tok/s. Sharing and history loading both use it (`TurnMetric.hasPlausibleResponseTiming`): an upload carries null response fields for a failing turn, and loading history sets all three fields to nil on a failing record. A turn above the 2,000 tok/s bound is not shared at all, because the server would reject the whole batch.

## Provider region and consent notice 2 (0.1.14)

- **providerRegion.** For Claude models routed through Amazon Bedrock the inference-profile region prefix that model normalisation strips (`us`, `eu`, `apac`, `global`, `jp`, `au`, `ca`, `us-gov`) is kept as the new `TurnMetric.providerRegion`: that value, or `unknown` when the ID has no prefix, an unrecognised prefix, or the turn's messages disagree. It is nil for every other provider. It is part of the local cohort identity and is shared as `providerRegion` (always encoded for 0.1.14, null unless the provider is `amazon-bedrock`). It is not part of the public board's cohort ID.
- **Region derivation.** From 0.1.14 the server derives the contributor's continent from the connection's country at upload time (via Cloudflare). Only the continent is stored: the country and IP address are not. Regions are shown publicly only with at least 3 contributors. The app sends no location field.
- **Consent notice version 2.** The sharing consent notice version is 2 and mentions the region derivation and the response-speed fields. A saved consent for notice version 1 with sharing on is treated like a legacy default-on setting: sharing is paused, with no identity access and no community requests, and the consent choice is shown again until the user chooses. A saved OFF stays OFF.

## Delegated output and efficiency indicator (0.1.16)

Tokrate gets a third metric next to response speed and turn speed: the **Efficiency indicator**. It is a heuristic *indicator*, not a benchmark, and is labelled that way everywhere. It asks how many output tokens a model spends to finish one request compared with a typical request; higher means fewer tokens. No parser or metric versions change, and turn speed and response speed are unchanged. The new per-turn field is gated by app version 0.1.16.

### `delegatedOutputTokens`

An optional non-negative integer in local history, the UI snapshot and uploads: the output tokens of delegated subagent work started during this primary turn that are not already part of `outputTokens`. `nil`/`null` means the attribution is not final yet, or does not apply (subagent records, history saved before 0.1.16).

| Source | Value |
| --- | --- |
| Grok Build primary turns | `0` at emission. Grok's ledger `outputTokens` already includes nested agent output, so these turns are final immediately. |
| Claude Code primary turns | The sum of the output tokens of the Claude subagent turns attributed to the turn. |
| Codex primary turns | The sum of the output tokens of the spawned child-session turns attributed to the turn. |
| Claude Code subagent records (`sourceKind` `subagent`) | Always `nil`. They are recorded, shown and shared exactly as before. |

### Delegated work sources

A delegated work item is one subagent or child turn; parsers report its lifecycle (`started`, `finished` with output tokens, `discarded`) through a side channel beside the live-response one. Work items exist in memory only.

- **Claude Code.** Subagent transcripts `<project>/<sessionId>/subagents/agent-<agentId>.jsonl` carry the parent's `sessionId`. Each subagent turn, from task prompt to terminal response, is one work item: root session `sessionId`, work id the turn's existing identity digest, start the turn start, finish its `completedAt`, tokens the turn's `outputTokens`. An interrupted or stale subagent turn is a discarded item.
- **Codex.** Child sessions whose first-line `session_meta.payload.source` is `{ "subagent": { "thread_spawn": { … } } }` are delegated work. From 0.1.16 they are read fully from their first line (the live tail shortcut and the archive pass do not apply), only to produce work items: they still emit no `TurnMetric` and no live response sample. Root session is `payload.session_id` when present (the children's `session_id` is the root thread id), else `payload.parent_thread_id`; a child of a child therefore attributes to the root. Each child turn (`task_started` to `task_complete`) is one item with the turn's final `turn_token_usage.output_tokens`. Aborted (`turn_aborted`) or incomplete turns are discarded. Every other subagent kind stays fully skipped: `source.subagent.other` (for example `"guardian"` approval reviews, which are harness overhead rather than the model's choice) and structured sources without `thread_spawn`. Primary Codex sessions use `payload.session_id`, else `payload.id`, as their root (equal for primary sessions).
- **Grok Build.** No work items: nested output is already in `outputTokens`.

### Attribution (in memory only)

Root-session identifiers are kept in memory only, as a SHA-256 digest of `client|rawRootSessionId`; they are never written to disk or uploaded, and nothing identifier-bearing is logged. The monitor that owns both the primary and the delegated source attributes: `ClaudeSessionMonitor` (its primary and subagent monitors) and `CodexSessionMonitor`.

A work item W belongs to primary turn T when W's root session equals T's and `T.startedAt ≤ W.startedAt ≤ T.completedAt`, where `T.startedAt = completedAt − durationSeconds`.

A primary turn is emitted immediately as before, with `delegatedOutputTokens = nil`, so speeds update without delay, and the monitor keeps a pending entry for it. On every poll a pending entry becomes **final** when all of these hold:

1. `now ≥ completedAt + 30 s` (`DELEGATION_SETTLE_SECONDS`);
2. no delegated-source file that could still hold unread work items started inside T's window is behind (turn-scoped backlog, below);
3. no *open* work item (started, neither finished nor discarded) of the root session started inside T's window, or `now ≥ completedAt + 30 min` (`DELEGATION_MAX_WAIT_SECONDS`), in which case open items are ignored.

**Turn-scoped backlog (0.1.17).** Until 0.1.16 condition 2 waited for the delegated source to have no historical backlog at all. Because every launch re-reads seven days of files (gigabytes of Codex sessions at about 1 MiB per 2 s poll), every turn stayed `nil`, and unshared, for about an hour after each launch, however recent it was. Condition 2 is now evaluated per pending turn T with start `S = completedAt − durationSeconds`. A work item's start record is written at or after S, so a delegated-source file last modified before `S − 2 s` (the tolerance covers timestamp precision) cannot hold one and never blocks T. Every other file blocks T only when:

- **live part:** its live reader is not caught up, or the file has a modification the live reader has not read (`modifiedAt > liveServicedModification`), and `modifiedAt ≥ S − 2 s`;
- **archive part:** its archive reader (which only covers the content before the live tail's start offset) is not done, `modifiedAt ≥ S − 2 s`, and `liveStartedAt ≥ S − 2 s`, where `liveStartedAt` is the wall-clock `now` of the poll that created and positioned the live reader (a live reader not positioned yet counts as positioned after S). Records at or after S can only sit in the archive part when the live tail was positioned after S. Codex delegated child files are read from their header line by the live reader and have no archive part;
- a file discovered but not yet given a live reader blocks T when `modifiedAt ≥ S − 2 s`.

For Claude Code only the subagent monitor's files count, and a failed subagent poll keeps every pending turn blocked. For Codex the monitor's own files count. The monitor exposes the predicate (`hasBacklog(affectingWorkStartedAt:)` / `has_delegation_backlog_since(S)`) over a per-file snapshot `(modifiedAt, livePending, archivePending, liveStartedAt)`; the attributor evaluates it for each pending entry with that entry's start. A turn finished after launch is therefore final about 30 s after completion, once its own session's files are caught up, while older history is still replayed; historical turns finalize progressively as the replay passes their period. Conditions 1 and 3, the caps and the upload fields are unchanged (notice version stays 3; no parser or metric version change).

On finalization the monitor re-emits the same record id with `delegatedOutputTokens = Σ finished W.outputTokens` (0 when none); the store's upsert by id replaces the stored record, and a settled total is never replaced by a pending re-emission of a replay. Memory is bounded: work items older than the 7-day history retention are dropped, pending entries are dropped when final, and hard caps of 20,000 work items and 10,000 pending entries discard the oldest. Every launch re-parses seven days of files, so history is re-attributed after an upgrade; records that never finalize keep `nil` and are excluded from the indicator.

### Sharing and consent notice 3

- `SharedSample` gains `delegatedOutputTokens`, always encoded (explicit `null` when nil). It is shared only when `0 ≤ delegatedOutputTokens ≤ 100,000,000`; a primary turn outside that range, or without a total, builds no sample. Subagent records always share `null`. `appVersion` is `0.1.18` (0.1.17 before).
- **Primary turns are enqueued for sharing only once final** (`delegatedOutputTokens != nil`). Subagent records are enqueued as before. The existing rules still apply: future-only `completedAt ≥ consentStartedAt`, the seen-id dedupe and the queue caps. The old "only ids not yet in history" pre-filter is replaced by this readiness rule so the settled re-emission is shared, and each record is shared at most once.
- **Consent notice version 3.** `SharingPreferences.currentNoticeVersion` is 3 (desktop: `SHARING_NOTICE_VERSION = "2026-10-05-v3"`). Re-consent behaves as for version 2: a saved OFF stays OFF. The notice adds: "From 0.1.16 each turn also includes the output tokens of subagent work it started (delegated output tokens), used for the efficiency indicator." The consent example payload includes the new key.
- **Server rule.** Before 0.1.16 the key is forbidden; from 0.1.16 it is required. For `sourceKind` `primary` it is a non-negative integer ≤ 100,000,000; for `subagent` it is `null`.

### Efficiency indicator definition (`efficiency-v1`)

- **Total tokens of a turn** = `outputTokens + delegatedOutputTokens`. Output includes reasoning tokens in all three tools.
- **Eligible turn:** `sourceKind` `primary`, known model, supported source tuple, `delegatedOutputTokens != nil`, and total ≥ 200 (`EFFICIENCY_MIN_TOTAL_TOKENS`, the response-speed floor; it drops trivial and automated turns).
- **Group (row)** = model + reasoning effort (missing effort is `unknown`), combined across coding tools, providers, client versions and parser versions.
- **Reference median R** = median total tokens over all eligible turns in the same window (all models). **Group median M** = median total tokens over the group's eligible turns. **Indicator** = `round(100 × R / M)`: 100 is typical, 200 means half the tokens, 50 twice the tokens.
- **Local (Mac and desktop apps).** The window is the whole local history (last 7 days), independent of the 24 h / 7 d chart toggle. A group gets an indicator only with ≥ 20 eligible turns (`EFFICIENCY_MIN_TURNS`); below that the app shows "n of 20 requests" and no value. R needs ≥ 20 eligible turns overall, else there are no indicators.
- **Local trend chart.** Per bucket of the selected range, indicator = `round(100 × R / median(bucket totals))` for the selected group, using the same 7-day R; a bucket needs ≥ 3 eligible turns, else it is a gap. With "all models" selected the chart shows the reference itself, median total tokens per request (unit "tokens/request").
- **Details per group:** eligible turns, median total tokens, p25 and p75 total tokens, median reasoning share (`reasoningOutputTokens / outputTokens` where known, "—" otherwise) and delegated share (Σ delegated / Σ total).
- **Community (tokrate.dev).** Same definition per board window with contributor weighting: group median = median of per-contributor medians, R = median of per-contributor medians over all eligible turns. Floors: normal ≥ 10 contributors and ≥ 50 eligible turns per group; Early data mode ≥ 1 contributor and ≥ 20 eligible turns; R needs the same floors over all eligible turns. p25/p75 and reasoning share are pooled over turns (detail only); delegated share is Σ delegated / Σ total. History points use the window's R and the bucket's group median and need ≥ 3 eligible turns, else `null`.

Copy. Definition: "Fewer output tokens per request scores higher. 100 = a typical request." The metric is **Efficiency indicator** (short label **Efficiency**), always shown with an "Indicator" badge or label, as a unitless integer without "%" or "tok/s", as a bar relative to the row maximum with a thin tick at 100 labelled "typical" where space allows. Empty state: "Not enough requests yet: the efficiency indicator needs 20 eligible requests per model."

### Methodology note

- Subagent work is counted for the request that started it.
- Background subagents still running 30 minutes after the request ends are not counted.
- Codex approval-review ("guardian") sessions are not counted.
- Requires Tokrate 0.1.16 or newer.

## Surface (0.1.18)

A new nullable per-turn field, `surface`, records where the coding tool ran. It is gated by app version 0.1.18 and changes no parser or metric version; turn speed, response speed and the efficiency indicator are unchanged. It is analysed server-side first: it is not part of any cohort identity (`ModelCohort`, the public board's cohort ID) and no local UI shows it.

### `surface`

One of `cli`, `desktop`, `ide`, `sdk`, `other`, or `nil`/`null` when the source gives no signal. It is derived in the parser from one source string, compared case-insensitively after trimming whitespace; an empty string is the same as absent. Rules are evaluated top to bottom.

| Client | Source field | Value | Matches |
| --- | --- | --- | --- |
| Codex | `session_meta.payload.originator` | `nil` | absent or empty |
| | | `desktop` | `codex desktop`, `codex_work_desktop` |
| | | `cli` | `codex_cli_rs`, `codex-tui`, `codex_tui` |
| | | `sdk` | `codex_exec` |
| | | `ide` | contains `vscode`, `jetbrains`, `cursor` or `windsurf` (for example `codex_vscode`) |
| | | `sdk` | starts with `codex_sdk` (for example `codex_sdk_ts`) |
| | | `other` | anything else (third-party integrations such as `vibe-codex-executor`, `buzz-acp`, `t3code_desktop`) |
| Claude Code | top-level `entrypoint` of a transcript record | `nil` | absent or empty |
| | | `cli` | `cli` |
| | | `desktop` | `claude-desktop` |
| | | `ide` | contains `vscode`, `jetbrains`, `cursor`, `windsurf` or `ide` (for example `claude-vscode`) |
| | | `sdk` | starts with `sdk` (for example `sdk-ts`, `sdk-py`, `sdk-cli`) |
| | | `other` | anything else (for example `mcp`) |
| Grok Build | none | `nil` | Grok Build's files carry no such signal. |
| Antigravity | the folder the conversation database was found in | `desktop` | `antigravity` (the Antigravity app) |
| | | `ide` | `antigravity-ide` |
| | | `cli` | `antigravity-cli` (`agy`) |
| OpenCode | none | `nil` | OpenCode's database carries no such signal. |
| Kimi Code | the root the session was found under | `cli` | the Kimi Code CLI home (`KIMI_CODE_HOME`, default `~/.kimi-code`) |
| | | `desktop` | the Kimi desktop app's embedded Kimi Code home (see "Kimi Code (0.1.21)") |

- **Codex.** `session_meta.payload.source` is deliberately not used: real logs show it is unreliable (Codex Desktop sessions report `vscode`). The originator read from the session's `session_meta` applies to every turn of that file.
- **Claude Code.** `entrypoint` is read the same way and at the same points as the top-level `version` is read for `clientVersion`: the user-turn start record, falling back to the turn's assistant records. The first non-empty value of the turn wins.
- **Subagent turns** (Codex child sessions, Claude sidechain transcripts) take the surface of their own session's metadata by the same rules; there is no special casing.
- **Test vectors.** Codex: `Codex Desktop`→`desktop`, `codex_work_desktop`→`desktop`, `codex_cli_rs`→`cli`, `codex-tui`→`cli`, `codex_vscode`→`ide`, `codex_exec`→`sdk`, `codex_sdk_ts`→`sdk`, `vibe-codex-executor`→`other`, `buzz-acp`→`other`, `t3code_desktop`→`other`, empty and absent→`nil`. Claude Code: `cli`→`cli`, `claude-desktop`→`desktop`, `claude-vscode`→`ide`, `sdk-ts`→`sdk`, `sdk-py`→`sdk`, `mcp`→`other`, absent→`nil`.

### Privacy

Only the category is stored and shared. The raw originator or entrypoint string, which can name a third-party tool, is never persisted in history, never part of the UI snapshot and never uploaded; it is dropped as the parser maps it. A stored record whose `surface` is not one of the five categories (for example written by a newer version) decodes with `surface` `nil` instead of failing; records saved before 0.1.18 have none.

### Sharing and consent notice 4

- `SharedSample` gains `surface` (the category string, or an explicit `null`), always encoded like the other nullable fields. `appVersion` is `0.1.18` (0.1.17 before). The server accepts the key only from 0.1.18, where it is required (a category or `null`).
- **Consent notice version 4.** `SharingPreferences.currentNoticeVersion` is 4. Re-consent behaves as for versions 2 and 3: a saved OFF stays OFF. The notice adds: "From 0.1.18 each turn also includes where the coding tool ran, as a category (command line, desktop app, editor extension, SDK or automation, other), never the app's own name." The consent example payload includes the new key.


## Prompt cache (0.1.18)

Three new nullable per-turn fields describe the prompt tokens of a turn and how many came from the provider's prompt cache. They are part of the same 0.1.18 contract and sharing notice 4 as `surface`: no parser or metric version changes, and turn speed, response speed and the efficiency indicator are unchanged. They are analysed server-side first: not part of any cohort identity and shown by no local UI.

### Fields

| Field | Type | Meaning |
| --- | --- | --- |
| `inputTokens` | Int? | Total input (prompt) tokens processed across all model requests of the turn, **including** cached tokens. |
| `cacheReadInputTokens` | Int? | Input tokens served from the provider's prompt cache. Never more than `inputTokens`. |
| `cacheWriteInputTokens` | Int? | Tokens written to the prompt cache. Reported by Claude Code and by OpenCode turns whose provider is `anthropic`; `null` for Codex, Grok Build, Antigravity and every other OpenCode provider. |

Hit ratio = `cacheReadInputTokens / inputTokens` (defined only when `inputTokens > 0`).

### Per-source mapping

| Client | Source | `inputTokens` | `cacheReadInputTokens` | `cacheWriteInputTokens` |
| --- | --- | --- | --- | --- |
| Claude Code (primary and subagent turns) | assistant `message.usage` | Σ (`input_tokens` + `cache_read_input_tokens` + `cache_creation_input_tokens`) | Σ `cache_read_input_tokens` | Σ `cache_creation_input_tokens` |
| Codex | `token_usage_record` payload `turn_token_usage`, the last one seen in the turn (cumulative) | `input_tokens` (already includes cached) | `cached_input_tokens` | `null` |
| Grok Build | usage ledger turn row (`usage.json`) | `inputTokens` (already includes cached) | `cachedReadTokens` | `null` |
| Antigravity | each model call's usage message (`steps.metadata` field 9) | Σ (9.2 + 9.5) | Σ 9.5 | `null` |
| OpenCode | each assistant message's `tokens` | Σ (`input` + `cache.read` + `cache.write`) | Σ `cache.read` | Σ `cache.write` when the turn's provider is `anthropic`, else `null` |
| Kimi Code | each step's `step.end` `usage` | Σ (`inputOther` + `inputCacheRead` + `inputCacheCreation`) | Σ `inputCacheRead` | `null` |

- **Claude Code.** `input_tokens` excludes cached tokens, so the input total adds all three counts. Records repeated for one `message.id` carry identical input and cache values (only `output_tokens` grows): each count is taken once per unique `message.id`, from the first record that has it, over the same unique messages the turn already counts for output. If any counted message lacks `input_tokens`, `cache_read_input_tokens` or `cache_creation_input_tokens`, all three fields are `null` for the turn: a missing count is not zero, and a partial sum would understate the input.
- **Codex.** Only `turn_token_usage` of `token_usage_record` is used (it is cumulative, so the last record of the turn wins, like `output_tokens`); `event_msg`/`token_count` is not used. A record without `input_tokens` or `cached_input_tokens` gives `null`. Codex's logs carry a cache-write field that is always 0; it is treated as not reported, never as 0.
- **Grok Build.** `cacheCreationTokens` is always 0 and is ignored for the same reason. A row without `inputTokens` or `cachedReadTokens` gives `null`.
- **Antigravity.** 9.2 counts the uncached input and 9.5 the cache reads; Antigravity writes proto3, so an absent count is 0 (a call that read nothing from the cache), not missing. 9.1 is a model enum, not a token count. Cache writes are not recorded.
- **OpenCode.** `tokens.input` excludes cached tokens (it is the non-cached input), so the total adds all three counts. A message without a `tokens.input` or `tokens.cache.read` number makes all three fields `null` for the turn. Only Anthropic reports cache writes explicitly; other providers log 0, which is treated as not reported.
- Delegated work events are unchanged: subagent output is not added to `inputTokens`.

### Null and consistency rules

- `inputTokens` and `cacheReadInputTokens` are both `null` or both non-null. `cacheWriteInputTokens` is `null` whenever `inputTokens` is `null`.
- If `cacheReadInputTokens > inputTokens` (inconsistent source data), or any value is negative, all three are `null`.
- `0` is a valid value (a request that read nothing from the cache); `null` means not reported. The two are never mixed up.
- The rules are enforced where a record is built, and where stored history is loaded (a stored inconsistent set reads as not reported); the desktop core checks it once more when a shared sample is built.

### Persistence

The three fields are stored with each history record. Records saved before 0.1.18 carry none and decode with all three `null`.

### Sharing and consent notice 4

- `SharedSample` gains `inputTokens`, `cacheReadInputTokens` and `cacheWriteInputTokens`, always encoded (explicit `null` when not reported) for every client and source kind, like `surface`. `appVersion` stays `0.1.18`.
- The consent notice stays at version 4 and adds: "From 0.1.18 each turn also includes its input token count and how many of those tokens were read from or written to the provider's prompt cache." The consent example payload includes the three keys.

## Launch checkpoints (0.1.18)

Every launch used to re-read seven days of session files (gigabytes of Codex transcripts at about 1 MiB per 2 s poll) although their records were already in the history. A **checkpoint** records that a file was read to its end, so the next launch skips it. The Windows/Linux client follows the same contract.

- **What is stored**, in the history file beside the records (one write, so records and checkpoints never disagree; optional `checkpoints` key, schema version unchanged, ignored by builds that do not know it): per source (Codex, Claude Code primary transcripts, Claude Code subagent transcripts) at most 2,000 entries of `pathDigest` (SHA-256 of the standardized file path), the file identity (inode), the size in bytes read, the modification time (a plain number of seconds, not a rounded date) and a version key (`parserVersion|metricVersion` of the records read). Source paths themselves are never persisted. A missing or unreadable history file has no checkpoints.
- **When a file is checkpointed:** the monitor has read it to its end on a complete line, has no pending record sequence, and holds no primary turn waiting for its delegated total (the previous set is kept while any is pending, since skipping the file would leave that turn non-final). Entries for files older than the seven-day retention are dropped.
- **When a checkpoint applies:** at discovery, only to a new file with the same path digest, identity, size, modification time and version key that has also been quiet for at least 600 s (`minimumQuietSeconds`), so a turn that was still running when the app quit is never resumed mid-turn. The file then gets no archive reader and its live reader starts at the end of the file; a later append is read like any other (Codex first re-reads the session header line; Claude Code records carry their own context). Every other file (no checkpoint, any mismatch, grown since) is read in full as before.
- **Delegated work:** work items are memory only, so a skipped file contributes none. A primary turn that a skipped file could have contributed to (its modification time is not before the turn's start minus the 2 s tolerance) is therefore never re-finalized: the total already in the history stays, and no total computed from fewer files can replace it.
- Grok Build, Antigravity and OpenCode have no checkpoints: Grok rescans whole session folders, and the two SQLite sources re-read only the metadata columns of databases changed within the retention, which is cheap and bounded, at launch.
- The app writes the history when a replay finishes (the set of checkpointed files grew while the monitors are idle), when monitoring stops and when the app quits. A parser or metric version change invalidates every checkpoint.

## Antigravity (0.1.18)

Antigravity is Google's agentic coding tool (the Antigravity desktop app, Antigravity IDE and the `agy` CLI). Client id `antigravity`, parser `antigravity-conversation-v1`, metric `antigravity-observed-execution-v1` (label "Turn speed"; short explanation "Prompt through final answer of one agent run, including tools & waiting"), sourceKind `primary`. Gemini models get the new inference provider `google`.

### Source

Antigravity keeps one SQLite database per conversation. The layout below was observed in Antigravity 2.15.1 and `agy` 1.2.17; it is not a public API, so every field is optional and anything malformed or missing makes Tokrate skip the record instead of guessing.

- **Root.** The Antigravity data folder `~/.gemini` (Mac: overridable in Settings > Sources like the other roots; Rust: `~/.gemini` from the home directory). Tokrate scans exactly `<root>/antigravity/conversations`, `<root>/antigravity-ide/conversations` and `<root>/antigravity-cli/conversations`, non-recursively, for files named `<conversationId>.db`. Legacy `.pb` conversation files are encrypted and are ignored. Files last modified more than 7 days ago (the history retention) are not opened.
- **Opening.** Read-only through a `file:` URI with `mode=ro` (never `immutable=1`, which would ignore the write-ahead log), a busy timeout of 500 ms and no writes or schema changes. Each read runs in one short read transaction, which takes SQLite's normal shared read lock for its duration (waiting at most the busy timeout for a writer). A locked, busy, corrupt or schema-mismatched database is skipped for this poll and retried on the next one. A database is re-read when the modification time or size of `<id>.db` or `<id>.db-wal` changes.
- **Columns read.** Only `steps(idx, has_subtrajectory, metadata)`, `executor_metadata(idx, data)`, `gen_metadata(idx, data)` and the row count of `parent_references`. `step_payload`, `trajectory_metadata_blob`, `render_info`, `task_details`, `permissions`, `error_details` and `battle_mode_infos` are never read. Blobs are protobuf messages without a published schema; Tokrate decodes the wire format (varint, 64-bit, length-delimited, 32-bit; anything else, or a truncated value, makes the blob unreadable) and reads only the field numbers below. Only numeric usage, timestamps, model ids and the effort suffix are kept; prompts, responses, paths, repository URLs and conversation ids are never retained, logged or uploaded.
- **Subagent trajectories.** A database with any `parent_references` row is a subagent trajectory and is not measured.

Field map (field numbers; `a.b` is field `b` inside the message in field `a`). A *timestamp* is a message with seconds in field 1 and nanoseconds in field 2. Antigravity writes proto3, which omits zero values: an absent varint field means 0 (a missing 20.3 is generation 0, a missing execution state is 0, a missing 9.9 is 0 thinking tokens), while an absent message field (a timestamp, the usage message 9) means absent.

| Blob | Field | Meaning |
| --- | --- | --- |
| `steps.metadata` | 1 | Step created (for a model call: the request start) |
| | 7 | Step completed |
| | 9 | Usage of a model call: 9.2 input tokens, 9.3 output tokens (thinking included), 9.5 cache-read input tokens, 9.9 thinking tokens |
| | 12 | Execution id (string) |
| | 20.3 | Generation index (joins `gen_metadata.idx`) |
| `executor_metadata.data` | 1 | Execution state; `4` is finished, the only value accepted |
| | 9 | Execution id (string) |
| | 10.1.28 | Selected model variant id, such as `gemini-3.8-flash-medium` |
| `gen_metadata.data` | 1.19 | Model id of the generation, such as `gemini-3.8-flash` |
| | 1.20 | Repeated key/value pairs (1 = key, 2 = value); key `used_non_gemini_model` |

A **model call** is a step whose metadata has the usage message (field 9). Its generation is the `gen_metadata` row whose `idx` equals the step's 20.3.

### Turns (executions)

One turn is one finished execution: the agent run from the user's prompt to its final answer, including tool runs, permission waits and any follow-up message the user sends while it runs. An execution is emitted once, when all of these hold:

1. its `executor_metadata` row has state 4;
2. it has at least one model call, and every model call has created and completed timestamps with completed ≥ created;
3. `durationSeconds > 0` and the turn throughput is at most 2,000 tok/s (the measurement bound).

Values:

- **Steps of the execution**: the steps whose metadata field 12 equals the execution id.
- `startedAt` = the earliest created timestamp of its steps; `completedAt` = the latest completed timestamp of its steps (a step without one contributes its created timestamp); `durationSeconds = completedAt − startedAt`.
- `outputTokens` = Σ 9.3 over its model calls; `reasoningOutputTokens` = Σ 9.9 over its model calls.
- **Model**: the 1.19 value of each model call's generation. When every model call has a generation and all of them agree, that is the model; otherwise the model is nil (unknown), as with other tools.
- **Reasoning effort**: let V be the executor's variant id (10.1.28) and M the model. When V is exactly `M + "-" + e` and `e` is one of `minimal`, `low`, `medium`, `high`, `xhigh`, `max`, the effort is `e`; otherwise `unknown`. Examples: `gemini-3.8-flash-medium` with model `gemini-3.8-flash` gives `medium`; `claude-opus-4-6-thinking` gives `unknown`.
- **Provider**: `google` when the model starts with `gemini-` and every model call's generation has `used_non_gemini_model` = `false`; otherwise `unknown`. Antigravity serves Gemini models through Google's own API, so the client is the routing evidence; other models it offers stay `unknown`.
- `surface` from the folder the database was found in: `antigravity` → `desktop`, `antigravity-ide` → `ide`, `antigravity-cli` → `cli`.
- `clientVersion` nil, `codexTTFTSeconds` nil (older builds do not report first-token timing), `providerRegion` nil.
- **Delegated output**: `0` at emission. When any step of the execution has `has_subtrajectory` true, the execution started subagent work that is not part of `outputTokens` and cannot be attributed yet, so `delegatedOutputTokens` stays nil: the turn is shown locally but is never final, so it is not shared and not used by the efficiency indicator.
- **id**: SHA-256 hex of `antigravity|<conversationId>|<executionId>`, where the conversation id is the database file name without `.db`.

### First-token latency (0.1.32)

The installed Antigravity CLI protobuf descriptor identifies `gen_metadata.data` field `1.11` as `ChatModelMetadata.time_to_first_token` of type `google.protobuf.Duration` (seconds in field 1, nanoseconds in field 2). Read-only metadata checks found this duration joined to model-call steps in existing desktop, IDE and CLI stores. It is separate from `streaming_duration`. This evidence does not establish the exact start event, retry accounting, or whether the first token is visible text.

For each completed execution with a known common model, select the model call with the earliest recorded start. The start must be unique and its linked generation must belong to only one model call in the conversation snapshot. Use its reported duration only if positive and no longer than that model call. Missing or malformed durations never fall back to a later call, the whole turn or response speed. The same rule applies to Antigravity under T3 Code. Only the numeric `ttftMs` value enters the existing wire field and only with sharing enabled. No raw records are sent and prior uploads are not backfilled. The existing consent notice already covers first-token timing where available.

### All-call latency (0.1.35)

For Antigravity and T3 Code running Antigravity, each eligible completed execution with a known common model can additionally carry `callTtft`. Count all model calls in `calls` (1–100,000), including short calls and calls after tools. Include a duration only when the generation link is unique and the reported TTFT is finite, positive and within that call. A missing first timing does not disqualify later calls. Preserve the existing earliest-call field independently.

Sum valid durations as fractional milliseconds in `totalMs`. Count them in 25 `bins` with these inclusive upper bounds in milliseconds, in order:

```
100 250 500 750 1000 1250 1500 1750 2000 2500 3000 3500 4000 5000 6000 7500 10000 15000 20000 30000 45000 60000 120000 300000 86400000
```

The board divides the combined total by the sum of the bin counts. Each timed call has equal weight. The median and 95th percentile are nearest-rank intervals. Coverage compares timed calls with reported calls, including executions with no valid timings. No call sequence, generation IDs, payloads or individual call timestamps are added. Older samples are never extrapolated. Provider-internal retries and unlogged calls cannot be measured.

### Response speed

Each model call is one response: start = its created timestamp, end = its completed timestamp. The standard response rules apply unchanged: it qualifies with at least 200 output tokens (9.3), `0 < duration ≤ 600 s` and at most 2,000 tok/s. The turn's `responseOutputTokens`, `responseDurationSeconds` and `responseCount` sum its qualifying model calls; all three are absent when none qualified.

**Live responses.** A qualifying model call that completed after the monitor started is published to the live response stream the first time it is seen completed, without waiting for its execution to finish: model from its generation, provider by the rule above applied to that generation, effort from the executor row when one exists (else `unknown`), client `antigravity`, sourceKind `primary`, metric `antigravity-observed-execution-v1`. Each model call is published at most once (tracked per database by step index).

### Presentation

Tool name "Antigravity". Provider "Google", provider badge a filled circle in Google blue `#4285F4` with a white "G" (model prefix `gemini-` or provider `google`), letters only and no logo, like the other badges. In Settings > Sources the Mac app shows "Antigravity data folder" (default `~/.gemini`).

## OpenCode (0.1.18)

OpenCode (sst/opencode: the TUI, `opencode run`, its desktop app and IDE integrations) is a multi-provider coding agent. Client id `opencode`, parser `opencode-db-v1`, metric `opencode-observed-turn-v1` (label "Turn speed"; short explanation "Prompt through final answer, including tools & waiting"), sourceKind `primary`. Tool title "OpenCode", chip "OC".

### Source

OpenCode keeps all sessions in one SQLite database (Drizzle schema). The layout below was observed in OpenCode 1.14.21 to 1.18.31; it is not a public API, so anything malformed or missing makes Tokrate skip the record instead of guessing.

- **Root.** `$XDG_DATA_HOME/opencode` when `XDG_DATA_HOME` is set, else `~/.local/share/opencode` (on every platform, Windows included, as OpenCode itself resolves it). Mac: overridable in Settings > Sources as the "OpenCode data folder". The database is exactly `<root>/opencode.db`; the older JSON `storage/` folder and every other file are ignored.
- **Opening.** As for Antigravity: read-only `file:` URI with `mode=ro` (never `immutable=1`), busy timeout of 500 ms, no writes, one short read transaction per read (see "Antigravity (0.1.18)"). A locked, busy, corrupt or schema-mismatched database is skipped and retried with the same backoff (10 s doubling to 5 min). It is re-read when the modification time or size of `opencode.db` or `opencode.db-wal` changes.
- **Columns read.** `session(id, parent_id, version, time_created)` and, from `message(id, session_id, time_created, time_updated, data)`, only these JSON paths extracted in SQL with `json_extract` (the full `data` text is never loaded into the app): `$.role`, `$.parentID`, `$.modelID`, `$.providerID`, `$.variant`, `$.finish`, `$.error.name`, `$.time.created`, `$.time.completed`, `$.tokens.output`, `$.tokens.reasoning`, `$.tokens.input`, `$.tokens.cache.read`, `$.tokens.cache.write`. The `part` table (prompts, responses, tool output), session titles, directories, paths, summaries and every other table are never read. Only numeric usage, timestamps, model and provider ids and the effort are kept; session and message ids are used in memory and for the record digest only.
- **Incremental reads.** The first read takes messages with `time_created` within the 7-day retention. Later reads take messages with `time_updated ≥ watermark − 2000` (milliseconds; the watermark is the largest `time_updated` seen) and merge them into an in-memory index of message metadata, bounded to the retention window. Sessions are re-read when a message names a session not in the index. A full re-read (rebuilding the index) runs as a safety net every 5 minutes of activity, so messages OpenCode deleted (revert) leave the index.
- **Version floor.** Only sessions whose `version` parses as `major.minor[.patch]` with `major.minor ≥ 1.14` are measured. From 1.14 OpenCode's `tokens.output` counts visible output only and `tokens.reasoning` counts reasoning separately (its own statistics add them); for older versions this is unverified.
- **Subagent sessions.** A session with a non-null `parent_id` is a subagent (task tool) session. It produces no turns and no live responses; its output is delegated output of the primary turn that started it.

### Messages

An **assistant message** is one model call (one OpenCode step). Its values:

- `outputTokens` = `tokens.output + tokens.reasoning` (both default to 0 when absent; a negative, non-integer or larger than 100,000,000 value makes the message malformed).
- `start` = `time.created`, `end` = `time.completed` (milliseconds since the epoch). A message without `time.completed` is still running.
- `failed` when `error.name` is present (for example `MessageAbortedError`).
- model = `modelID`; effort = `variant` when it is one of the shared allowed reasoning efforts, else unknown.
- **provider**: `providerID` mapped as `anthropic` → `anthropic`, `openai` → `openai`, `google` → `google`, `xai` → `xai`. Any other id (gateways such as `openrouter` or `opencode`, `amazon-bedrock`, `google-vertex`, vendor plans such as `kimi-for-coding`, local or custom servers) is kept as the provider string locally when it matches `^[a-z0-9][a-z0-9._-]{0,39}$` (else `unknown`), so the user sees where it ran, but such records are never shared: `SharedSample` accepts an OpenCode record only with provider `anthropic`, `openai`, `google`, `xai` or `unknown`. A missing `providerID` is `unknown`.

A **user message** starts a turn. Its assistant messages are the assistant messages of the same session whose `parentID` is the user message id.

### Turns

A turn is emitted once, when all of these hold:

1. its session is a primary session (`parent_id` null) at or above the version floor;
2. it has at least one assistant message, every assistant message has `time.completed`, and none failed;
3. the last assistant message (by `time.created`, then id) has a terminal `finish`: present and not `tool-calls` or `unknown`. A turn that ends in `tool-calls` or without a finish (OpenCode leaves an empty, finish-less message when the user interrupts) is incomplete or interrupted and never emitted;
4. `durationSeconds > 0` and the turn throughput is at most 2,000 tok/s.

Values: `startedAt` = the user message's `time.created`; `completedAt` = the latest `time.completed` of its assistant messages; `durationSeconds = completedAt − startedAt`; `outputTokens` = Σ assistant `outputTokens`; `reasoningOutputTokens` = Σ `tokens.reasoning`; model = the common `modelID` when all assistant messages agree, else nil; provider = the common mapped provider when all agree, else `unknown`; effort = the common effort when all agree, else unknown; `clientVersion` = the session's `version`; `surface` nil (OpenCode records no surface signal); `codexTTFTSeconds` nil; `providerRegion` nil; **id** = SHA-256 hex of `opencode|<sessionId>|<userMessageId>`.

**Response speed.** Each assistant message is one response (start `time.created`, end `time.completed`) under the standard rules: not failed, at least 200 output tokens, `0 < duration ≤ 600 s`, at most 2,000 tok/s. Turn response fields sum the qualifying messages.

**Live responses.** A qualifying assistant message of a primary session that completed after the monitor started is published once (tracked by message id), with its own model, provider, effort, client `opencode`, sourceKind `primary`, metric `opencode-observed-turn-v1`.

### Delegated output

Delegated output of primary turn T = Σ `outputTokens` of the assistant messages in sessions descending from T's session (following `parent_id` to the root) whose `time.created` lies within `[T.startedAt, T.completedAt]`. It is final when every such message has `time.completed` (failed messages count with their recorded tokens), or 30 minutes (`DELEGATION_MAX_WAIT`) after `T.completedAt`, when unfinished ones are ignored. A turn is emitted with `delegatedOutputTokens` nil while not final and re-emitted under the same id once final (the existing upsert-by-id and share-when-final rules apply); with no subagent work it is `0` at emission.

## Kimi Code (0.1.21)

Kimi Code is Moonshot AI's coding agent: the `kimi` CLI and the Kimi desktop app, which runs the same engine embedded. Client id `kimi-code`, parser `kimi-wire-v1`, metric `kimi-observed-turn-v1` (label "Turn speed"; short explanation "Prompt through final answer, including tools & waiting"), sourceKind `primary`. Tool title "Kimi Code", chip "KC". Kimi models served by Moonshot get the new inference provider `moonshot`.

### Source

Kimi Code writes one append-only JSONL event log per agent of a session (`wire.jsonl`). The layout below was observed in Kimi Code CLI 2.1.1 (wire protocol 1.5) and in the Kimi desktop app's embedded engine (wire protocols 1.3 and 1.4); it is not a public API, so every field is optional and anything malformed or missing makes Tokrate skip the record instead of guessing.

- **Roots.** Two independent roots, each read only when it exists:
  - CLI: `$KIMI_CODE_HOME` when set, else `~/.kimi-code` (as Kimi Code itself resolves it). Surface `cli`.
  - Desktop: the desktop app's embedded home `<userData>/kimi-desktop/daimon-share/daimon/runtime/kimi-code/home`, where `<userData>` is `~/Library/Application Support` on macOS, `%APPDATA%` on Windows and `$XDG_CONFIG_HOME` (else `~/.config`) on Linux, Electron's convention. Only the macOS path has been observed. Surface `desktop`.
  - Mac: both are overridable in Settings > Sources ("Kimi Code folder", "Kimi desktop folder") like the other roots, because Finder-launched apps do not inherit `KIMI_CODE_HOME`.
- **Files.** Exactly `<root>/sessions/<workspace>/<session>/agents/<agentId>/wire.jsonl`. The agent `main` is the main agent; any other agent folder is a subagent of the same session. Session folders whose name starts with `ctitle-` are the desktop app's chat-title generation and are ignored completely (no turns, no live responses, no delegated work). Every other file (`state.json`, `session_index.jsonl`, logs, configuration, credentials, input history) is never opened.
- **Reading.** As for Claude Code transcripts: incremental reads with a recent-tail live reader and an archive reader, the shared per-poll byte budgets, the 2,000-file limit per file set, the seven-day modification-time filter and launch checkpoints. Main-agent and subagent files are two separate file sets per root (like Claude Code's primary and subagent transcripts), so neither starves the other. Lines can be long (the engine logs system prompts and tool schemas); a line above the existing maximum line length is dropped. The Windows/Linux client's 1 MiB aggregate poll budget makes room for Kimi Code: Codex and Claude Code go from 360,448 to 294,912 bytes each (Claude: 221,184 primary, 73,728 subagents), each Kimi Code home gets 65,536 (49,152 main, 16,384 subagents), and Antigravity (131,072), OpenCode (65,536) and Grok Build (the remaining 131,072) are unchanged.
- **Fields read.** Only the record `type`, the top-level `time` (milliseconds since the epoch; a record without a finite integer `time` is ignored), `turn.prompt` `origin.kind` and `origin.trigger`, `llm.request` `turnStep`, `model`, `provider` and `thinkingEffort`, and from `context.append_loop_event` records the `event.type`, `event.turnId`, `event.step`, `event.finishReason` and `event.usage` (`inputOther`, `output`, `inputCacheRead`, `inputCacheCreation`). For turn ends: `turn.step.interrupted` `turnId`, `turn.ended` `turnId` and `reason`, `agent.turn.ended` `turnId` and `outcome`, and the type `prompt.aborted`. Prompts, content parts, tool calls and results, system prompts, tool schemas, error messages, working directories and session titles are never retained, logged or uploaded; session folder names and turn ids are used in memory and for the record digest only.

### Steps (model calls)

A **step** is one model call of an agent: a `context.append_loop_event` whose `event.type` is `step.begin`, closed by the `step.end` with the same `turnId` and `step`. Its **request** is the latest `llm.request` whose `turnStep` equals `"<turnId>.<step>"` written after its `step.begin` and before its `step.end` (a retried call writes another request; the latest one is the call that answered).

- `step.end` `finishReason` `tool_use` continues the turn; `end_turn` is terminal. Every other value (`interrupted`, `error`, `filtered`, `max_tokens`, `paused`, `other`), a missing `finishReason`, or a `step.end` without a complete `usage` (all four counts present, non-negative integers, at most 100,000,000) fails the step.
- A step without a request cannot be measured. The desktop app's protocol 1.3 writes no `llm.request`, so its sessions produce no turns: their only model id was the alias `daimon-kimi-code`.
- Values: start = the request's `time`, end = the `step.end` `time`; output tokens = `usage.output`, which includes thinking tokens (Kimi does not report them separately); model = the request's `model`; effort = the request's `thinkingEffort` when it is one of the shared allowed reasoning efforts, else unknown (Kimi also writes `on` and `off`, which stay unknown); **provider** `moonshot` when the request's `provider` is exactly `kimi` (Kimi Code's provider type for Moonshot's own API, the managed `kimi-code` provider of the CLI and the desktop app's provider), else `unknown` (a CLI configured for another OpenAI- or Anthropic-compatible service).
- Kimi records first-token latency per step (`llmFirstTokenLatencyMs`); 0.1.21 does not report it, so `codexTTFTSeconds` stays nil.

### Turns (main agent)

- **User prompt.** A `turn.prompt` record whose `origin` is absent or has kind `user`, or kind `skill_activation` or `plugin_command` with `trigger` `user-slash` (Kimi Code's own definition of a prompt the user typed). Other kinds (system triggers, injections, automations) are not user prompts.
- **Turn identity.** A turn is the set of steps with one `turnId`. The parser keeps the latest `turn.prompt` seen since the previous turn began. A `step.begin` with a `turnId` it has not seen starts that turn: the turn is measured only when that latest prompt is a user prompt **and** the step number is 1; its `startedAt` is the prompt's `time`. Otherwise (a system-triggered turn, or a reader that started mid-file and missed the turn's first step) the turn's steps belong to no measured turn. Starting a turn clears the remembered prompt. A user message sent while a turn runs (Kimi queues or steers it) does not end the turn: only a new `turnId` does.
- **Completion.** A measured turn completes at its first `step.end` with `end_turn` when every step of the turn so far has ended successfully, and is emitted at once; its `completedAt` is that record's `time`. The desktop app writes no turn-end records, so this is the only completion signal there. Kimi can continue a turn after `end_turn` (queued user input, or a hook that runs after the step): those later steps of the same `turnId` belong to no measured turn and only feed the live response stream. Completing at the first answer keeps the result independent of when a poll happens to read the file (a live reader and an archive reader measure the same turn identically), and a reported turn is never re-reported with different totals.
- **Discarded turns.** A turn that has not completed is never emitted when any of its steps failed or has no request, when a `step.begin` of the same `turnId` arrives while one of its steps is still open, when a `step.begin` of another `turnId` arrives first (the desktop app writes nothing for a call that failed, for example when Kimi is over capacity), on `turn.step.interrupted` with its `turnId`, on `turn.ended` with its `turnId` and a `reason` of `failed`, `aborted`, `cancelled`, `interrupted` or `error`, on `agent.turn.ended` with its `turnId` and an `outcome` of `failed` or `aborted`, or on `prompt.aborted`. Other end values are ignored. A `turn.prompt` whose `origin` is present but not an object is not a user prompt; a `turnId` may be written as a string or an integer and is compared as its decimal string.
- **Values.** `durationSeconds = completedAt − startedAt`, which must be positive with a turn throughput of at most 2,000 tok/s; `outputTokens` = Σ step output; `reasoningOutputTokens` nil; model = the common model of its steps (after the safe-identifier check), else nil; provider = the common step provider, else `unknown`; effort = the common step effort, else unknown; input and prompt-cache counts from the steps' usage (see "Prompt cache (0.1.18)"; `inputCacheCreation` is always 0 in observed logs and cache writes are not reported, so `cacheWriteInputTokens` is `null`); `clientVersion` nil (the log carries only its wire protocol version); `surface` from the root; `providerRegion` nil; **id** = SHA-256 hex of `kimi-code|<session folder name>|<turnId>|<startedAt milliseconds>`.

### Response speed

Each successful step is one response (start = its request, end = its `step.end`), so the duration includes the wait for the first token, as for the other tools. The standard rules apply: at least 200 output tokens, `0 < duration ≤ 600 s`, at most 2,000 tok/s. A turn's `responseOutputTokens`, `responseDurationSeconds` and `responseCount` sum its qualifying steps; all three are absent when none qualified. On the real desktop session 9 steps of Kimi K2.8 (`k2d8-preview`, effort `high`) took 6.7 to 18.7 s to the first token and produced 207 to 1,772 output tokens.

**Live responses.** A qualifying main-agent step whose `step.end` was read after the monitor started is published once, from any turn (also unmeasured and later discarded ones, as for Claude Code), with its own model, provider and effort, client `kimi-code`, sourceKind `primary`, metric `kimi-observed-turn-v1`. Subagent steps and title sessions publish none.

### Delegated output

Subagent files (`agents/<agentId>/wire.jsonl` with `agentId` other than `main`) produce no `TurnMetric` and no live responses; they are read only for delegated work. A subagent turn (from a `turn.prompt` of any origin to its first `end_turn`, with the turn rules above except that every prompt counts) is one work item: root session = the session folder name, start = its prompt's `time`, finished with Σ its step output at completion, discarded when the turn is discarded. Attribution, settling, the 30-minute cap, the turn-scoped backlog and re-emission follow "Delegated output and efficiency indicator (0.1.16)" exactly as for Claude Code, with the subagent file set as the delegated source. A main turn with no subagent work is final once settled, with `0`.

### Sharing and presentation

- `SharedSample` accepts a `kimi-code` record only with provider `moonshot` or `unknown`, and with `cacheWriteInputTokens` `null`. The server accepts the Kimi Code tuple only from client version 0.1.21 onward. Client `appVersion` advances with each release; the consent notice stays at version 4 because Kimi Code adds a tool, not a field.
- Provider "Moonshot AI", badge a filled circle in violet `#6C47FF` with a white "M" (provider `moonshot`, or a model starting with `kimi-` or matching `^k[0-9]`), letters only and no logo, like the other badges.

## Upload timing and request format (0.1.20)

In 0.1.20, a request or key access needed an affirmative choice on the then-current consent notice (version 4); “Only for local use” and a saved OFF stayed OFF, switching ON showed the notice and switching OFF was immediate. In 0.1.22 the notice is version 5; see "Sharing and consent notice 5" below. Mac checks `SharingPreferences`, the Windows/Linux client `sharing_authorized`.

- **Envelope at 0.1.20.** The original upload body was `{ "schemaVersion": 1, "sentAt": <send time>, "samples": [ … ] }`, with 1 to 50 samples and at most 65,536 bytes. From 0.1.22 the envelope is version 2 and may also contain request counts; sample records themselves remain version 1. The signature covers the whole body: `X-Tokrate-Key` is the base64 public key and `X-Tokrate-Signature` the base64 Ed25519 signature of the body. A retry keeps each sample's UUID and is sent in a new envelope with a fresh `sentAt`.
- **Timing (0.1.27).** Observation timestamps remain five-minute UTC buckets. Let B be the sample's bucket start, E its queue time, and S = max(B + 300 s, ceil((E - 60 s) / 300 s) × 300 s). The upload is eligible at S + 60 s + J(S), with one cryptographically random delay J from 0 to 60 seconds shared by every sample and request-count entry assigned to that slot. Normally settled turns queued by B + 360 s therefore leave together, about 1–7 minutes after completion. This grace accommodates the usual 30-second delegation settle and polling; delayed discovery, outstanding delegated work, sleep, offline retries or large queues can take longer. Late queueing stays grouped in shifted five-minute readiness windows (S - 240 s, S + 60 s], never a per-turn queue-time-plus-random-delay rule. Completion timestamps still expose only their five-minute bucket. The shorter grace tolerates less unusually delayed collection than 0.1.26; it does not claim mathematically identical privacy in every delayed-arrival case. The same jitter draw is retained for a slot even after acknowledgement, bounded to 24 hours. All hosts make at most one upload attempt per 30 seconds, independently of community-board polling. Memory-only queues, 1,000-entry caps, 24-hour expiry, stable UUIDs across retries and future-only consent are unchanged. Versions through 0.1.26 use the older B + 600 s schedule, normally about 5–11 minutes after completion.
- **Model names.** A model is sent exactly as the coding tool reports it when it matches `^[a-zA-Z0-9._-]{1,80}$`, otherwise `unknown`, so a custom deployment name is shared as is. Client versions use `^[a-zA-Z0-9.+_-]{1,40}$`, otherwise `unknown`.
- **Request headers.** The Mac app sends `User-Agent: Tokrate/<app version>` (for example `Tokrate/0.1.22`) on every community request, replacing the system default that carried CFNetwork and Darwin versions. The Windows/Linux client sends the same `User-Agent: Tokrate/<app version>`, replacing its HTTP library's default (`reqwest/<version>`), and builds sharing requests over HTTPS only without redirects.

## Source and network hardening (0.1.20)

No metric, parser or upload field changes.

- **Source files.** A session log, usage ledger or summary is read only when it is a regular file: a FIFO, device, socket or folder in its place is skipped (Mac: checked on the open descriptor, opened without blocking; desktop: file type checked before reading, non-blocking open for logs). A symbolic link to a regular file is followed. Reads are bounded: JSONL files are read incrementally within the per-poll budgets, a Grok usage ledger above 256 KiB and a summary above 64 KiB are not read.
- **SQLite sources.** OpenCode and Antigravity databases are opened read-only (`mode=ro`, never `immutable=1`) and never written, with a 500 ms busy timeout. Each read runs in one short read transaction, which holds SQLite's shared read lock for its duration; it does not read without locking. The database and its write-ahead log must be regular files. Reads are bounded: Antigravity at most 100,000 steps and 10,000 executors per database, blobs of at most 8 MiB, decoded strings of at most 512 bytes; OpenCode at most 200,000 messages per read on the desktop and 100,000 on the Mac, 100,000 sessions, ids of at most 512 characters, values of at most 200 characters, and at most 64 MiB of values per read. Oversized rows are dropped in SQL and never leave SQLite.
- **Live response ids.** The identifiers of Claude Code live response entries are SHA-256 digests held in memory, not the raw session, agent or message ids (both clients).
- **Community responses.** A response of the community board larger than 1 MiB is refused: the Mac app stops the transfer while it streams, the desktop client stops reading and discards the response once the limit is crossed. Neither buffers a larger body.
- **History retention.** The Mac app also saves its history when records expire, so the file keeps no turn more than about an hour past its seven days, even while no new record arrives or monitoring is paused (hourly while paused on the Mac; the desktop client prunes expired turns at most every ten minutes on its poll). Nothing is pruned while Tokrate is not running. If the desktop client cannot read its history file (corrupt, from a newer version, not a regular file or too large), it keeps that file untouched for the user to repair or delete and does not prune it; it starts with an empty history and says so.

## Request outcomes (0.1.22)

From 0.1.22 sharing also counts, per model and five-minute period, how many API requests succeeded and how many failed on the provider's side. The counts are collected to validate a future community error signal; nothing is shown locally or publicly yet. Evidence for every mapping below is in the step 0 inventory of 2026-10-09 (local transcripts, tool source code and shipped binaries).

### Definitions

- **Request outcome.** One event per model request the coding tool finished: `succeeded`, `overloaded` or `serverError`. Every other failure is dropped and never counted or uploaded: the user's own plan, quota or rate limits (every 429 except the explicit Claude Code "not your usage limit" case), sign-in and key problems, invalid or too-long requests, policy refusals, requests the user cancels, local network failures, timeouts and stream drops whose cause cannot be told apart from the user's connection.
- **succeeded**: every completed model response, counted **before** the response-speed filter (short responses, tool-call-only responses and responses over 600 s count). Synthetic, incomplete or unusable records are not responses.
- **overloaded**: the provider is at capacity or throttling everyone: HTTP 529, an explicit overloaded/at-capacity/high-load error, or a provider-wide throttle that the tool labels as not the user's limit.
- **serverError**: any other HTTP 5xx failure (500–599 except 529) on the provider's side, including a 5xx that ends a response mid-stream.
- A failed request is counted **once**, from the tool's final record after its own retries. Intermediate retry records (Claude Code `system`/`api_error`, Kimi Code `turn.step.retrying`) are never counted.
- Only tools whose logs record the failure cause take part: Claude Code, Codex, OpenCode and Kimi Code. **Grok Build and Antigravity send no request outcomes at all** (neither successes nor failures), because a success-only count would read as a 0% error rate.
- An outcome needs a known model and a known hosted provider; with model or provider `unknown` it is dropped (custom gateways, local servers and unknown routes are the user's own infrastructure).

### Per-tool mapping

| Tool | succeeded | overloaded | serverError | model / provider of a failure |
|---|---|---|---|---|
| Claude Code (transcripts, primary and subagent files) | each distinct real response (`msg_…` message id, non-`<synthetic>` model) when it closes, before `response_qualifies` | synthetic record (`isApiErrorMessage: true`) with `apiErrorStatus` 529, or text starting `API Error: Repeated 529`, or text containing `is experiencing high load`, or text containing `not your usage limit` | synthetic record with `apiErrorStatus` 500–599 except 529, or text starting `API Error: Server error mid-response` | model and provider of the most recent real response in the same file; none yet → dropped |
| Codex (rollouts with `session_meta` `cli_version` ≥ 0.145.0) | each distinct `token_usage_record` `response_id`, before `response_qualifies` | `task_complete.error.codex_error_info` = `server_overloaded` | `internal_server_error`; `response_too_many_failed_attempts`, `http_connection_failed` or `response_stream_connection_failed` with `http_status_code` 500–599 | model of the turn (ambiguous → dropped); provider `openai` only |
| OpenCode | each completed assistant message without `error` | assistant message `error.name` `APIError` with `error.data.statusCode` 529 | `APIError` with `statusCode` 500–599 except 529 | the message's own `modelID` / `providerID`, mapped as for samples; `unknown` → dropped |
| Kimi Code | each successful `step.end` (`tool_use` / `end_turn`) with usage | the failed step's `turn.ended.error.code` `provider.overloaded`, or `provider.api_error` with `error.details.statusCode` 529 | `provider.api_error` with `error.details.statusCode` 500–599 except 529 | model of the step's `llm.request`; provider `moonshot` only |

Requests of every session the parser reads count, including Claude Code subagent files, Kimi Code subagent steps and Codex spawned child sessions; sessions a parser skips for samples (for example Codex approval-review sessions, or OpenCode sessions below its 1.14 version floor) produce no outcomes. A model that fails the sample model pattern becomes `unknown` and is dropped. Codex compares `cli_version` as strict semantic versions, so a 0.145.0 pre-release does not qualify.

Codex records at most one terminal error per turn (its retries are not persisted), so its failures are a lower bound. Codex rollouts older than 0.145.0 never record the cause and contribute no outcomes. A Claude Code first request that fails has no earlier model and is dropped.

Only the `apiErrorStatus`, error enum, error code and status fields and the fixed prefixes above are read. Error message text is never stored, persisted, shown or uploaded; matching a fixed prefix happens in memory and is discarded.

### Collection

- Outcomes live in memory only. They are never written to the local history file and never shown in the UI.
- Each outcome carries a local dedupe key (a SHA-256 digest of its source identifiers, for example session and record uuid, or session and turn id); an outcome already seen in this run is ignored, so re-reading a file never double counts.
- Future-only, like samples: an outcome is eligible only when its timestamp is at or after the start of the current sharing consent and not in the future, and only while sharing is on. Switching sharing off clears every pending count.
- Outcomes are summed per (five-minute UTC bucket of the outcome's timestamp, client, client version, parser version, model, provider). From 0.1.27, a bucket's totals are enqueued at its earliest release time (bucket start + 360 s), then share the slot's jitter with samples. Outcomes found during the one-minute grace join that group. A late outcome or an outcome for an already-enqueued bucket starts a group at the next eligible shifted slot, using the same S + 60 s rule as samples. Versions through 0.1.26 enqueue at bucket start + 600 s. Entries whose counts are all zero are never sent. Entries older than 24 hours are dropped.
- The queue holds at most 1,000 request-count entries, oldest dropped first, separately from the sample queue.

### Upload format

- From 0.1.22 every upload uses envelope `schemaVersion` 2: `{ "schemaVersion": 2, "sentAt": …, "samples": [ … ], "requestCounts": [ … ] }` with 0 to 50 samples and 0 to 50 request-count entries, at least one item in total, at most 65,536 bytes, signed exactly like version 1. Both keys are always present (an empty array when there is nothing).
- A request-count entry (`requestCounts[]`), keys sorted like samples:

```json
{
  "countId": "<random UUID, kept across retries>",
  "observedAt": "2026-10-09T12:05:00Z",
  "client": "claude-code",
  "clientVersion": "2.1.295",
  "appVersion": "0.1.22",
  "parserVersion": "claude-transcript-v4",
  "metricVersion": "request-outcome-v1",
  "model": "claude-opus-5-5",
  "provider": "anthropic",
  "succeeded": 41,
  "overloaded": 3,
  "serverError": 0
}
```

- `client` is `claude-code`, `codex`, `opencode` or `kimi-code`; `parserVersion` is that client's current sample parser (`claude-transcript-v4`, `codex-rollout-v2`, `opencode-db-v1`, `kimi-wire-v1`); `metricVersion` is always `request-outcome-v1`. `model` and `clientVersion` follow the sample rules (`^[a-zA-Z0-9._-]{1,80}$` / `^[a-zA-Z0-9.+_-]{1,40}$`, else `unknown`; an `unknown` model is never sent). `provider` is one the sample rules allow for that client, never `unknown` (Claude Code: `anthropic`, `amazon-bedrock`, `google-vertex`; Codex: `openai`; OpenCode: `anthropic`, `openai`, `google`, `xai`; Kimi Code: `moonshot`). Each count is an integer from 0 to 10,000, and their sum is at least 1.
- Samples keep their 0.1.21 shape with `appVersion` `0.1.22`. Upload slots, jitter, the 30-second attempt limit and retry handling are shared: a batch takes the eligible samples and the eligible request-count entries together, and a 2xx removes both, a 400/413/422 drops both, a 426 stops sharing.

### Server rules

- Envelope version 1 is unchanged for 0.1.11–0.1.21. Version 2 is accepted only when every sample and every entry reports an app version that introduced it (0.1.22 and later); a 0.1.22 sample in a version 1 envelope is rejected.
- Request-count entries are validated like samples (UUID, five-minute bucket, the same 24-hour observation window, the client/parser/provider allowlists above, the count bounds), deduplicated per contributor by `countId`, stored with the contributor continent like samples and expire after 30 days. They count as a report in the reporting-installation registry.
- Request counts are not part of the public board or any public API. Administrators see them in the admin dashboard to validate the signal before anything is published.

### Sharing and consent notice 5

- **Consent notice version 5.** `SharingPreferences.currentNoticeVersion` is 5 (desktop: `SHARING_NOTICE_VERSION = "2026-10-09-v5"`). Re-consent behaves as for versions 2 to 4: a saved OFF stays OFF. The notice adds: "From 0.1.22 sharing also counts, per model and five-minute period, how many requests succeeded and how many failed because the provider was overloaded or had a server error (Claude Code, Codex, OpenCode and Kimi Code). Only the counts are sent, never error messages." The consent example payload includes one request-count entry.
- `appVersion` is `0.1.22` (both clients).

## Local provider errors (0.1.23)

No upload field changes. Both clients show the user's own provider-side failures, so a "model at capacity" error is recognised as the provider's, not the user's connection.

- **Source.** The request outcomes of "Request outcomes (0.1.22)" with kind `overloaded` or `serverError`, exactly as classified there. They are collected whether or not sharing is on (sharing still receives only what its consent and future-only rules allow). Only outcomes the monitors produce while Tokrate is running count; nothing is backfilled after a restart.
- **Memory only.** The clients keep, per (client, model, kind), the times of the failures in the last 24 hours, so the count falls as failures age out, bounded (at most 200 groups with the oldest latest failure dropped first, 1,000 times per group); an outcome stamped in the future counts as now. Nothing is persisted, exported or uploaded, and no error text exists to show. On the desktop only this summary crosses into the webview snapshot.
- **The line.** When at least one failure happened in the last 24 hours, the dashboard shows one passive line for the group with the most recent failure: on the Mac next to the existing slower-than-usual notice, on the desktop at the top of the dashboard (it has no such notice). It is not an OS notification. With the model id as the tool reports it:
  - overloaded, Codex: "You hit “model at capacity” {n} time(s) on {model} in the last 24 hours, most recently {relative time}. That’s the provider at capacity, not your connection."
  - overloaded, other tools: the same with “overloaded” in place of “model at capacity”.
  - serverError: "{model} returned {n} server error(s) in the last 24 hours, most recently {relative time}. That’s a failure at the provider, not your connection."
  - When other groups also had failures, the line ends with " Also: {model} ({n})" for at most two more groups, most recent first.
- The line disappears 24 hours after the latest failure, and when monitoring is paused it keeps its last state.

## Community error alerts (0.1.23)

No upload field changes and no new network request. While sharing is on, the clients already fetch the community board every 30 seconds; from this version they also read its error alerts and show them next to the local provider-error line. With sharing off nothing is fetched, as before.

- **Source.** `errors.alerts` of `GET /board` (the same list in every window): `{ model, provider, clients, failingContributors, overloaded, serverError, firstFailureAt, lastFailureAt }`, the (model, provider) pairs with provider failures from enough contributors in the last hour (one in early-data mode, three otherwise). A board without `errors` or `alerts` (an older server) or with malformed entries decodes as no alerts; a malformed alert never fails the board decode. At most 20 alerts are read.
- **Relevance.** An alert concerns the user when its model is one the user used in the last 7 days (a turn of that exact model id in local history) or one with a local provider failure in the last 24 hours. Other alerts are not shown.
- **The community line.** For the most relevant alert (local failure in the last hour first, then the server's order), one passive line under the local line (Mac: same place; desktop: same place at the top of the dashboard), not an OS notification:
  - When the user had a provider failure on that model in the last hour: "It’s not just you: {others} other contributor(s) hit provider errors on {model} in the last hour." where others = failingContributors − 1 when sharing is on (the user's own counts may be among them), shown only when others ≥ 1; otherwise the alert is only the user's own report and is skipped (the next relevant alert is used, if any).
  - Otherwise: "Tokrate contributors are reporting provider errors on {model}: {counts} from {k} contributor(s) in the last hour, latest {relative time}." where {counts} is "{n} overloaded / at capacity", "{m} server error(s)" or both joined with " and ".
  - When more relevant alerts exist, the line ends with " Also: {model}" for at most two more, joined with ", ".
- **Recovery.** When a model whose alert was shown in this run is no longer in the alerts, the client shows "{model}: contributors no longer report provider errors (cleared {relative time})." for 30 minutes, in place of the community line when no alert is shown. In memory only.
- **Sharing off.** When the local line is shown and sharing is off, a muted hint follows it: "Turn on sharing to see whether other contributors hit the same errors."
- Model ids are shown as the tools report them. Nothing about alerts is persisted, exported or uploaded.

## Error notifications (0.1.23)

No upload field changes and no new network request. The companions can turn the community error alerts of "Community error alerts (0.1.23)" into operating-system notifications.

- **Opt-in.** A setting "Notify me when contributors report provider errors on models I use", off by default and saved with the other preferences. It can be switched on in Settings or with a "Notify me" button shown next to an active community alert line while the setting is off. Switching it on asks the operating system for permission where the platform requires it (macOS); when permission is denied the setting stays off and Settings says that notifications are turned off for Tokrate in the system settings. Switching it off is immediate. Notifications need sharing on, because alerts come from the community board.
- **What notifies.** The relevant alerts exactly as the community line selects them (models used in the last 7 days or with a local provider failure in the last 24 hours, the user's-own-report skip applied). Per model, one notification when its alert first appears (an episode), and one when that episode clears, only if its start was notified. An episode ends when the model has been absent from the alerts for 30 minutes (the recovery window); a reappearance within it continues the same episode without a new notification. At most 3 notifications per hour in total; a suppressed start also suppresses its recovery notification. Alerts present when the setting is switched on, or at the first board after launch or after sharing turns on, are treated as already notified (no burst of old alerts).
- **Text.** Model ids as the tools report them.
  - Start, after a local failure on that model in the last hour: title "Provider errors on {model}", body "It’s not just you: {others} other contributor(s) hit provider errors on this model in the last hour."
  - Start, otherwise: title "Provider errors on {model}", body "{k} Tokrate contributor(s) reported {counts} in the last hour." with {counts} as in the community line.
  - Recovery: title "{model} looks healthy again", body "Contributors no longer report provider errors on this model."
- **Activation.** Clicking a notification opens the companion's dashboard. Notifications carry no other action and nothing is persisted about them beyond the setting.
- On the desktop the notifications are sent by the native runtime from its own board data, never by the webview, and the community line uses the same relevant-alert list the runtime computes.

## Provider throttling (0.1.24)

A third provider-side failure class, `throttled`: the provider rejected requests with "too many requests" while the user's own plan still had quota left. Providers can tighten limits without notice; counting these separately shows it. Evidence: Codex rollouts record `response_too_many_failed_attempts` with `http_status_code` 429 after its retries and, in the same file, `token_count` events carry the plan usage snapshot `rate_limits` (`primary` / `secondary` with `used_percent`, `window_minutes`, `resets_at`, plus `credits`).

### Classification

- **Codex.** A terminal `task_complete.error` whose `codex_error_info` is `response_too_many_failed_attempts` with `http_status_code` 429, or `rate_limit_exceeded`, is `throttled` only when the most recent `rate_limits` snapshot in the same rollout file is at most 60 minutes older than the failure and every reported window (`primary`, and `secondary` when present) has `used_percent` below 95. Without such a snapshot (for example API-key setups), or with a window at 95% or more, the failure is dropped as before. `usage_limit_exceeded` stays the user's own limit and is never counted. Other rules of "Request outcomes (0.1.22)" are unchanged (cli_version ≥ 0.145.0, provider `openai`).
- **Claude Code.** A synthetic error record whose text contains `not your usage limit` moves from `overloaded` to `throttled` (Claude Code says explicitly that it is not the user's limit). Every other 429 stays excluded.
- **OpenCode and Kimi Code.** No plan usage is recorded, so their 429s stay excluded.
- The plan usage figures are read in memory only. They are never stored, uploaded or exported; the local line may show the latest used percentage.

### Upload

- A request-count entry from app version 0.1.24 always carries `throttled` (integer 0–10,000) next to `succeeded`, `overloaded` and `serverError`; the at-least-one rule counts it. Entries from 0.1.22 and 0.1.23 must not carry it. `appVersion` is `0.1.24` (both clients); samples are unchanged.
- **Consent notice version 6.** `SharingPreferences.currentNoticeVersion` is 6 (desktop: `SHARING_NOTICE_VERSION = "2026-10-14-v6"`), with the same re-consent behaviour as earlier bumps (a saved OFF stays OFF). The notice adds: "From 0.1.24 the request counts also include requests the provider rejected as too many while your plan still had quota left (throttled). Your plan usage itself is never sent." The consent example payload includes `throttled`.

### Local and community lines, notifications

- Local provider errors gain a `throttled` kind, grouped per (client, model, kind) like the others. Its line: "You were rate limited {n} time(s) on {model} in the last 24 hours while your plan still had quota left ({p}% used). That’s the provider throttling, not your plan limit." — the "({p}% used)" part only when a plan percentage is known (Codex: the highest `used_percent` of the snapshot used for the latest failure, rounded down); without it the sentence reads "…while your plan still had quota left. That’s the provider throttling, not your plan limit."
- Community alert counts phrasing adds "{t} throttled (not plan limits)" to the "{n} overloaded / at capacity" and "{m} server error(s)" parts, joined with ", " and a final " and ". The alert entries of `GET /board` carry `throttled` (servers from this version); a missing value reads as 0.
- Notifications use the same counts phrasing. A start notification body for a throttle-only alert reads "{k} Tokrate contributor(s) reported {counts} in the last hour." like the other kinds.

### Server

- The detector counts `throttled` as a provider failure, like `overloaded` and `serverError`. Rows, totals, alerts, watch entries and incidents carry `throttled` separately. Apps 0.1.22–0.1.23 ignore the field; they drop an alert entry without overloaded or server errors, so a throttle-only incident reaches only 0.1.24 apps.

## T3 Code (0.1.25)

`client` is `t3-code` for supported T3 observations. The parser/metric pair is preserved and resolves the runtime: `codex-rollout-v2`/`turn-v1`; `claude-transcript-v4`/`claude-observed-turn-v1` or `claude-observed-subagent-turn-v1`; `antigravity-conversation-v1`/`antigravity-observed-execution-v1`. Every native numeric rule, source-kind constraint, provider rule, cache rule and TTFT availability follows that runtime, including Antigravity’s first model call from 0.1.32. `clientVersion` is the native runtime version. No new wire fields or envelope version are introduced; T3 tuples and outcomes require app version 0.1.25. Request outcomes allow Codex/Claude parser-provider pairs only; Antigravity has no outcomes.

Codex attribution uses exact, case-folded/trimmed session originators `T3 Code` or `t3code_desktop`. Claude SDK records also require a strong native session UUID and an unambiguous containing T3 turn interval, read with explicit SQL `json_extract` from the v2 provider-thread/turn projections. Bounds: seven-day lookback, 20,000 rows, ordered timestamps, completed interval at most 24 hours, active interval at most one hour, two-second boundary tolerance. Missing, stale, malformed or overlapping evidence does not classify a native turn as T3. No thread titles, messages, whole JSON payloads or debug logs are selected.

T3 userdata defaults to `~/.t3/userdata` and can be changed in Sources. Antigravity profiles are under `providers/antigravity/<64 lowercase hex>/antigravity-acp/conversations`: inspect at most 1,024 immediate entries and 128 profiles, reject symlink directories, and read direct known database files only. T3 stores use surface `other`; Claude retains its observed `sdk` category. Native stores remain enabled by default; choosing a custom native Antigravity source disables additive profile scanning. State-database/WAL and relevant conversation/directory changes wake the monitor; auth/settings/log churn does not.

Stable native metric IDs, response IDs, outcome dedupe keys and delegation root keys do not change with tool attribution. Local checkpoints gain an attribution revision, allowing local reclassification by upsert; sharing accepts only post-consent/post-launch completed observations. Already uploaded samples are not backfilled or relabeled. Source roots remain protected export destinations.

For an idle WAL-mode database that system SQLite cannot read normally, a memory-only fallback accepts at most 64 MiB, actual absence of all journal/WAL/SHM paths, matching descriptor and pathname device/inode/size/nanosecond mtime/ctime before and after capture, two byte-identical reads and memory quick_check. Only the memory copy's format-version bytes are adapted as documented by SQLite, with READONLY/FREEONCLOSE and zeroed padding. A changing/uncertain source is skipped and retried; no immutable-source mode, source mutation or raw database artifact is used. This is a conservative observational snapshot, not a SQLite transaction guarantee. Normal readable live WAL uses the existing read transaction.


## Faster grouped uploads (0.1.27)

Mac, Windows/Linux desktop and Debian headless use the same one-minute bucket-close grace plus shared jitter, normally about 1–7 minutes after a turn completes. No field, timestamp precision, parser definition, retention or identity changes. Notice version 6 remains current: it already describes five-minute completion buckets and grouped uploads after bucket closure. Disclosure text now states the shorter schedule and its delayed-client limits. Saved OFF remains OFF, and historical turns are never backfilled.

## Independent software update checks (Rust clients 0.1.28)

Software-update availability is separate from contribution consent. Mac, Windows NSIS, and Linux AppImage companions already expose an independent automatic-check setting. From 0.1.28 the Linux desktop `.deb` uses that same independent setting and about-daily throttle, including startup and periodic checks while open. It reports availability and opens the download page; privileged `.deb` installation remains manual. Sharing OFF must never disable those checks or permit a community request.

Headless uses a separate machine-wide oneshot under a dedicated non-login system account and randomized daily systemd timer. The local collector remains restricted to AF_UNIX and cannot contact an update host. The checker cannot access account settings, logs, measurement state, encrypted credentials, or signing keys; it writes only public version/check status to a bounded cache. The root-managed `update-checks on|off` setting is independent of sharing. Explicit `check-update` and `update` remain available when automatic checks are OFF. Demo rendering must perform no networking or installation.

Update checks fetch a fixed static feed from tokrate.dev. They contain no contribution identity, measurements, paths, prompts, responses, code, or credentials; infrastructure receives ordinary connection metadata such as IP address and user agent. Headless verifies the exact signed manifest bytes with the embedded public key, bounds versions/dates/platform/package URL/size/hash, and re-verifies after privilege escalation before an explicit update. Downloads come from the fixed GitHub release repository. Installation never turns sharing ON or changes its consent, identity, source paths, or local history.

## Headless operational dashboard (0.1.29)

Collector uptime/heartbeat, next-attempt eligibility and per-tool completed-turn activity are local display/status information. None enters a signed community envelope. Uptime uses the collector process monotonic clock; countdown uses actual queue bucket/grace/jitter and the runtime retry gate. Missing/stale collector status must never appear as a live timer or successful collection. Activity counts may aggregate local cohorts only as workload counts, never as response-speed medians. The headless package reports its own Cargo version as `appVersion` through the unchanged core serializer; separately released desktop versions remain unchanged.

Headless may explicitly configure up to three additional Codex session roots while retaining its original root. They share the existing Codex byte allowance and aggregate checkpoint/history caps; stable distinct watcher IDs are local metadata, while source attribution stays `codex`. Roots are never discovered automatically. Newly read older profile history remains local under the existing activation cutoff.

## Request prompt sizes (0.1.30)

The sample contract adds required nullable `promptSizeBuckets`; older sample versions omit the key. Envelope schemaVersion remains 2, and existing parser and metric identities are unchanged. Input means full model-request input including cached context, not just the newest user message. Existing `inputTokens` remains the total across a turn. `responseCount` counts only speed-qualified responses and must never be used as the request-size denominator.

A non-null value is a sparse, canonically ordered array of 1–6 objects, each with exactly `bucket`, `requestCount`, `inputTokens`, `cacheReadInputTokens`. Bucket keys and decimal lower-inclusive/upper-exclusive bounds are `under-8k` [0,8000), `8k-32k` [8000,32000), `32k-64k` [32000,64000), `64k-128k` [64000,128000), `128k-256k` [128000,256000), `256k-plus` [256000,+∞). Counts are positive integers; input/read totals are nonnegative bounded integers and reads cannot exceed input. Each bin total must be feasible for its request count. Bin identities are unique and input/read sums exactly equal the turn's corresponding totals.

The parser must observe every source request, including short and zero-output responses, independently of response-speed timing and output filters. Missing usage/IDs, conflicting duplicates, incomplete replay, overflow or exceeded tracking limits invalidate the new statistic rather than reporting a partial distribution. Codex uses each unique response_id's usage, reconciled against final cumulative turn_token_usage. Claude uses unique message.id input + read + creation usage, including primary/subagent/T3 records. Other sources report buckets only when complete individual request input/cache usage is available; Grok's aggregate ledger cannot provide sizes and reports null. No prompt content, request IDs or per-request raw arrays are retained/uploaded in the new field.

Old history decodes missing buckets as unavailable; do not reconstruct a distribution or backfill uploads. Complete buckets allow exact mean input per request and token-weighted cache-read/input ratios by size, but cannot establish an exact prompt-size median. Admin analytics always display covered turns/requests, separately from all cache-reporting turns.

Sharing notice 7 describes request counts and input/cache token totals grouped by prompt-size range. Existing OFF remains OFF; earlier affirmative sharing choices pause until the new notice is accepted. Preserve bounded 65,536-byte envelopes and stable retry identities. Deploy backend 0.1.30 acceptance before releasing updated clients. Source implementation and local tests do not by themselves establish native release packaging, notarization, distribution or live reporting.

## Provider edge blocks (0.1.31)

A fourth provider-side failure class, `blocked`: the provider's network edge (its firewall or CDN in front of the API) rejected a request with a block page before it reached the model. The tool usually labels it as a sign-in failure, but the user's login is not the cause. A single installation cannot tell whether the block targets its own network (for example a VPN or a shared IP with poor reputation) or is a provider-side firewall misfire hitting many users; the community detector tells these apart. Evidence: two Claude Code sessions run through T3 Code on 2026-11-13 recorded synthetic API-error records with `apiErrorStatus` 403, `error` `authentication_failed` and text "Failed to authenticate. API Error: 403 Attention Required! | Cloudflare", about 240 ms after the request and without retry records, while the same machine's other requests succeeded before and after.

### Classification

- **Claude Code** (native and T3 Code runs, primary and subagent files). A synthetic record (`isApiErrorMessage: true`) with `apiErrorStatus` 403 whose text contains `Attention Required! | Cloudflare` is `blocked`. The model and provider are those of the most recent real response in the same file, as for the other classes; none yet → dropped. Every other 401/403 (expired or revoked OAuth tokens, invalid keys, accounts on hold) stays the user's own and is never counted.
- **Codex, OpenCode and Kimi Code.** Their records carry no evidence of an edge block page, so nothing is classified as `blocked`. Grok Build and Antigravity still send no request outcomes.
- The fixed fragment is matched in memory only, like the earlier fragments; the error text is never stored, shown or uploaded. Claude Code writes one final record per failed request here, so each record counts once.

### Upload

- A request-count entry from app version 0.1.31 always carries `blocked` (integer 0–10,000) next to `succeeded`, `overloaded`, `serverError` and `throttled`; the at-least-one rule counts it. Entries from 0.1.22–0.1.30 must not carry it. `appVersion` is `0.1.31` (Mac, desktop and headless); samples are unchanged.
- **Consent notice version 8.** `SharingPreferences.currentNoticeVersion` is 8 (desktop: `SHARING_NOTICE_VERSION = "2026-11-13-v8"`), with the same re-consent behaviour as notice 7. The notice adds: "From 0.1.31 the request counts also include requests the provider’s network firewall blocked before they reached the model (blocked). Only the count is sent, never the error page." The consent example payload includes `blocked`.

### Local and community lines, notifications

- Local provider errors gain a `blocked` kind, grouped per (client, model, kind) like the others. Its line: "The provider’s firewall blocked {n} request(s) to {model} in the last 24 hours, most recently {relative time}. It shows as a sign-in error, but it isn’t your login: the block comes from the provider’s firewall or your network (for example a VPN)." The " Also: {model} ({n})" suffix behaves as before.
- Community alert counts phrasing adds "{b} blocked by the provider’s firewall" after the throttled part, with the same ", " / " and " joining. The alert entries of `GET /board` carry `blocked` (servers from this version); a missing value reads as 0.
- Notifications use the same counts phrasing; a block-only alert uses the generic start body "{k} Tokrate contributor(s) reported {counts} in the last hour."

### Server

- The detector counts `blocked` as a provider failure, like `overloaded`, `serverError` and `throttled`: its contributor floors and, in standard mode, the continent/tool independence rule are what separate a provider-wide block from one network's. Rows, totals, alerts, watch entries, incidents, the admin request-error views and the public Errors tab carry `blocked` separately, labelled as blocked by the provider's firewall. Stored rows and incidents from before 0.1.31 lack `blocked` and read as 0. Apps 0.1.22–0.1.30 ignore the field; an alert entry with only blocked failures reaches only 0.1.31 apps (older apps drop an entry whose counts they know are all zero).
- Deploy backend 0.1.31 acceptance before releasing 0.1.31 clients.
