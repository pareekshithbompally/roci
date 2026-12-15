import Foundation

/// A cost in dollars, worded the same everywhere: cents, or two digits that count when it is under a cent.
enum CostWords {
    static func cost(_ value: Double) -> String {
        value > 0 && value < 0.01
            ? value.formatted(.currency(code: "USD").precision(.significantDigits(2)))
            : value.formatted(.currency(code: "USD").precision(.fractionLength(2)))
    }
}
