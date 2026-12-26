import SwiftUI

/// The ring's silk: its teals, and what its threads keep from frame to frame.
struct HorizonSilk: Equatable {
    let deep, mid, sheen: Color.Resolved
    let isDark: Bool

    /// One thread's colours: its soft halo and its line.
    struct Paint {
        let halo, line: Gradient
    }

    /// Every thread's colours, as they stood at `weave`.
    struct Paints {
        let silk: HorizonSilk
        let weave: Double
        let threads: [Paint]
    }

    /// Sines and cosines of a point's angle round the ring, and of twice and three times it.
    struct Round {
        let sin1, cos1, sin2, cos2, sin3, cos3: Double

        init(_ angle: Double) {
            (sin1, cos1) = (sin(angle), cos(angle))
            (sin2, cos2) = (sin(2 * angle), cos(2 * angle))
            (sin3, cos3) = (sin(3 * angle), cos(3 * angle))
        }
    }

    /// The threads' points round the ring, the same on every frame.
    static let angles = (0...Horizon.Fold.threadSamples).map {
        Round(.pi * (-1 + 2 * Double($0) / Double(Horizon.Fold.threadSamples)))
    }

    /// Where `thread` lies across the ring, -1…1.
    static func side(_ thread: Int) -> Double { Double(thread) / Double(Horizon.Fold.threads - 1) * 2 - 1 }

    /// How far one thread waves off the ring now, in whole waves so its ends always meet.
    struct Weave {
        private let side: Double
        private let sin1, cos1, sin2, cos2, sin3, cos3: Double

        init(_ thread: Int, at weave: Double) {
            side = HorizonSilk.side(thread)
            let (one, two, three) = (side * 0.95 - weave * 0.8, side * 1.35 - weave * 1.25, side * 1.75 - weave * 1.7)
            (sin1, cos1) = (0.12 * sin(one), 0.12 * cos(one))
            (sin2, cos2) = (0.56 * sin(two), 0.56 * cos(two))
            (sin3, cos3) = (0.38 * sin(three), 0.38 * cos(three))
        }

        /// The spread at point `at` of `angles`, a share of the free height.
        func spread(_ at: Int) -> Double {
            let round = HorizonSilk.angles[at]
            let wave =
                round.sin1 * cos1 + round.cos1 * sin1 + round.sin2 * cos2 + round.cos2 * sin2 + round.sin3 * cos3
                + round.cos3 * sin3
            return Horizon.Fold.wave * wave + Horizon.Fold.spread * side
        }
    }
}
