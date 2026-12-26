import SwiftUI

/// A voice conversation's own motion of the line: it rolls into a turning ring for Roci, and wears the speaker's colours.
struct HorizonRoll {
    /// Whose colours the line wears, shares that add up to 1.
    struct Voice {
        var user = 1.0
        var roci = 0.0
        var nobody = 0.0

        /// It has finished changing from one's colours to another's.
        var isOne: Bool { max(user, roci, nobody) > Horizon.Fold.closed }
    }

    private(set) var voice = Voice()
    private var rolled = SpringState(0)
    private var spin = 0.0
    private var spinSpeed = 0.0
    /// How far Roci's voice swells the ring.
    private var beat = SpringState(0)
    /// Where the ring comes to rest before it opens; nil while it turns.
    private var landing: Double? = 0
    /// The threads' weave.
    private(set) var weave = 0.0

    /// 0 the line, 1 the closed ring.
    var fold: Double { clamp(rolled.value, 0, 1) }

    /// The ring's size over its own: it bounces with Roci's voice.
    var swell: Double { 1 + Horizon.Fold.swell * beat.value * fold }

    /// How teal the line is at `share` (0 its centre, 1 its ends): it runs from the top down, and leaves from the ends up.
    static func cool(_ cool: Double, along share: Double) -> Double {
        let front = 0.3
        return 1 - smoothstep(cool * (1 + front) - front, cool * (1 + front), share)
    }

    /// `loudness`: of whoever speaks, 0–1.
    mutating func step(_ stage: HorizonView.Stage, loudness: Double, reduceMotion: Bool, _ h: Double) {
        follow(stage, h)
        guard !reduceMotion else {
            rolled.jump(stage.isRing ? 1 : 0)
            beat.jump(0)
            (spin, spinSpeed, landing) = (0, 0, 0)
            return
        }
        weave += h * (Horizon.Fold.weave + Horizon.Fold.weaveFolded * fold)
        beat.step(to: stage == .speaking ? loudness : 0, Horizon.Fold.beat, h)
        if stage.isRing { turn(h) } else { open(h) }
    }

    private mutating func follow(_ stage: HorizonView.Stage, _ h: Double) {
        // Thinking keeps the colours of whoever spoke last.
        guard stage != .thinking else { return }
        let ease = 1 - exp(-h / Horizon.Fold.voiceEase)
        voice.user += ((stage == .speaking || stage == .muted ? 0 : 1) - voice.user) * ease
        voice.roci += ((stage == .speaking ? 1 : 0) - voice.roci) * ease
        voice.nobody = max(1 - voice.user - voice.roci, 0)
    }

    private mutating func turn(_ h: Double) {
        landing = nil
        rolled.step(to: 1, Horizon.Fold.roll, h)
        let speed = rolled.value > Horizon.Fold.turnsFrom ? Horizon.Fold.turn : 0
        spinSpeed += (speed - spinSpeed) * (1 - exp(-h / Horizon.Fold.turnEase))
        spin += spinSpeed * h
    }

    /// Its join comes round to the bottom first, and it opens there.
    private mutating func open(_ h: Double) {
        let goal = landing ?? (spin < 0.02 ? 0 : .tau * ((spin + spinSpeed * 0.12) / .tau).rounded(.up))
        landing = goal
        let left = goal - spin
        let rate = Horizon.Fold.land
        spinSpeed += (rate * rate * left - 2 * rate * spinSpeed) * h
        spin += spinSpeed * h
        if abs(left) < 0.002, abs(spinSpeed) < 0.02 { (spin, spinSpeed, landing) = (0, 0, 0) }
        rolled.step(to: left > Horizon.Fold.opensWithin ? 1 : 0, Horizon.Fold.roll, h)
        if rolled.value < 0 { rolled.jump(0) }
    }

    /// How the flat line, `half` pt each side, is bent now. It is never taller than its band, so it draws in as it bends.
    func bend(half: Double, free: Double) -> Bend {
        let sweep = .pi * fold
        let radius = free * Horizon.Fold.radius
        let flat = half / sweep
        let ring = sweep >= .pi ? radius : 2 * radius / (1 - cos(sweep))
        let bent = pow(pow(flat, -3) + pow(ring, -3), -1.0 / 3)
        let rest = spin.truncatingRemainder(dividingBy: .tau)
        let turned = rest > .pi ? rest - .tau : rest
        return Bend(
            sweep: sweep, turn: turned * smoothstep(0.3, 0.97, fold), radius: bent,
            drop: bent - bent * (1 - cos(sweep)) / 2, half: min(bent * sweep, half))
    }

    /// The line as an arc about a centre `drop` under the band's middle.
    struct Bend {
        /// The arc's half angle: π is the closed ring.
        let sweep: Double
        let turn: Double
        let radius: Double
        let drop: Double
        /// The arc's half length.
        let half: Double

        /// Where the point `share` (-1…1) along the line, `y` off it, goes.
        func place(_ share: Double, _ y: Double) -> CGPoint {
            let angle = share * sweep
            let reach = radius - y
            let (x, up) = (reach * sin(angle), -reach * cos(angle))
            return CGPoint(x: x * cos(turn) - up * sin(turn), y: drop + x * sin(turn) + up * cos(turn))
        }
    }
}
