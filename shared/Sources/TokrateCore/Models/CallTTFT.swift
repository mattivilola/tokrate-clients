import Foundation

/// All-call first-token timing summary for one completed Antigravity execution.
public struct CallTTFT: Codable, Hashable, Sendable {
    public static let upperBoundsMs: [Double] = [100, 250, 500, 750, 1_000, 1_250, 1_500, 1_750, 2_000, 2_500, 3_000, 3_500, 4_000, 5_000, 6_000, 7_500, 10_000, 15_000, 20_000, 30_000, 45_000, 60_000, 120_000, 300_000, 86_400_000]
    public let calls: Int
    public let totalMs: Double
    public let bins: [Int]

    public init?(calls: Int, totalMs: Double, bins: [Int]) {
        guard (1...100_000).contains(calls), totalMs.isFinite, totalMs >= 0,
              bins.count == Self.upperBoundsMs.count, bins.allSatisfy({ $0 >= 0 }),
              bins.reduce(0, +) <= calls else { return nil }
        self.calls = calls
        self.totalMs = totalMs
        self.bins = bins
    }
}
