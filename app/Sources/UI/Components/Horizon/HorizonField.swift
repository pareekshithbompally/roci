import SwiftUI

/// The Horizon's simulation at a fixed 240 Hz: three voice bands whose recent past travels out from the centre.
final class HorizonField {
    /// What the field follows each frame.
    struct Input {
        var stage: HorizonView.Stage
        /// The view is on screen; false while its parent leaves, so the line draws back into its centre.
        var visible: Bool
        /// Loudness per ribbon band, dBFS.
        var bands: [Float]
        var reduceMotion: Bool
        /// A voice conversation: on Roci's turn the line is rolled into the ring.
        var folds = false
    }

    /// The line's pose and the field's global terms, for the painter.
    struct Pose {
        var opacity: Double
        var scale: Double
        /// Red (failed) mix, 0–1; the teal of transcribing spreads by `cool(at:half:)`.
        var fail: Double
        var glow: Double
        /// Slow rest breath, 0–1.
        var breath: Double
        /// How far the line reaches across its row, 0–1: it draws out from the centre on enter and back on exit.
        var reach: Double
        /// Calm transcribing waves, 0–1.
        var gather: Double
        /// Sideways shake, pt.
        var shake: Double
    }

    /// One ribbon sample: its top, centre and bottom (pt from the line) and the voice level there.
    struct Sample {
        var top = 0.0
        var center = 0.0
        var bottom = 0.0
        var level = 0.0
    }

    private var stage = HorizonView.Stage.recording
    private(set) var roll = HorizonRoll()
    /// The closed ring's colours, kept while it turns.
    var paints: HorizonSilk.Paints?
    private var folds = false
    private var elapsed = 0.0
    private var time = 0.0
    /// Clock of the transcribing waves; frozen under Reduce Motion.
    private var flow = 0.0
    private var pending = 0.0
    private var lastDate: Date?
    private var reduceMotion = false
    private var live = 0.0
    private var glow = 0.0
    private var bands = Horizon.ribbons.indices.map { Band(phase: Double($0) * Horizon.Field.phaseSpacing) }
    private var reach = SpringState(0)
    private var opacity = SpringState(0)
    private var scale = SpringState(Horizon.Field.hiddenScale)
    private var cool = SpringState(0)
    private var fail = SpringState(0)
    private var gather = SpringState(0)
    private var shake = SpringState(0)

    var pose: Pose {
        Pose(
            opacity: clamp(opacity.value, 0, 1),
            scale: max(scale.value, Horizon.Field.minScale),
            fail: clamp(fail.value, 0, 1),
            glow: glow * Horizon.glow,
            breath: reduceMotion ? 0.5 : 0.5 + 0.5 * sin(time * .tau / Horizon.Field.breathPeriod),
            reach: clamp(reach.value, 0, Horizon.Field.maxReach),
            gather: clamp(gather.value, 0, Horizon.Field.maxGather),
            shake: shake.value)
    }

    /// The ring is closed and in its own colours (under Reduce Motion it closes before it has them).
    var isRingSettled: Bool {
        let settled = Horizon.Fold.closed
        let ownColours = cool.value > settled || (cool.value < 1 - settled && roll.voice.isOne)
        return roll.fold > settled && ownColours && fail.value < 1 - settled
    }

    /// Half the height a ribbon may use: the row's half height less the rim clearance, pt.
    var free: Double { Horizon.height / 2 - Horizon.rimClearance }

    /// Soft ceiling: loud speech rounds off at the free height instead of reaching the rim.
    func limit(_ y: Double) -> Double { free * tanh(y / free) }

    /// How teal the line is `x` pt from its centre: teal spreads out from the centre as transcribing starts.
    func cool(at x: Double, half: Double) -> Double {
        let cool = clamp(cool.value, 0, 1)
        if folds { return cool >= 1 ? 1 : HorizonRoll.cool(cool, along: half > 0 ? abs(x) / half : 0) }
        guard stage == .processing, !reduceMotion else { return cool }
        let front = Horizon.Field.coolFront
        let reach = (half + front) * smoothstep(0, Horizon.handover, elapsed)
        return cool * (1 - smoothstep(reach - front, reach, abs(x)))
    }

    /// Where the gathering waves meet, 0–1: high as each crest arrives at the centre.
    var arrival: Double { 0.5 + 0.5 * sin(.tau * Horizon.ribbons[0].gather.rate * flow - .pi / 2) }

    /// Failed: the line's one plucked twang, pt, at `u` (0–1 along it).
    func pluck(_ u: Double) -> Double {
        guard stage == .failed, !reduceMotion else { return 0 }
        let t = elapsed
        return Horizon.Failed.pluck * exp(-t / Horizon.Failed.pluckDecay) * sin(.tau * Horizon.Failed.pluckLoops * u)
            * sin(.tau * Horizon.Failed.pluckHz * t)
    }

    /// Ribbon `i` at `u` (0–1 along a line `half` pt each side): its voice now, delayed by distance, plus the calm waves.
    func ribbon(_ i: Int, at u: Double, half: Double, into out: inout Sample) {
        let ribbon = Horizon.ribbons[i]
        let band = bands[i]
        let xn = 2 * u - 1
        let d = abs(xn)
        let window = pow(max(1 - xn * xn, 0), Horizon.Field.windowPower)
        let level = band.past(d * half / Horizon.historySpeed)
        // Waves keep their size on any line: a longer line holds more of them.
        let span = 2 * half / Horizon.referenceSpan
        let direction: Double = i % 2 == 1 ? -1 : 1
        let voice = level * ribbon.height * sin(ribbon.cycles * span * .pi * xn + band.phase * direction)
        let waves =
            gather.value * ribbon.gather.height * smoothstep(Horizon.Field.gatherInner, Horizon.Field.gatherOuter, d)
            * sin(.tau * (ribbon.gather.waves * span * d + ribbon.gather.rate * flow))
        let center = free * (voice + waves) * window + pluck(u)
        let thickness =
            (Horizon.Field.thicknessBase + Horizon.Field.thicknessLevel * level + Horizon.Field.thicknessGather
                * gather.value) * ribbon.thickness * free * 0.5 * window
        out.top = limit(center - thickness / 2)
        out.center = limit(center)
        out.bottom = limit(center + thickness / 2)
        out.level = level
    }

    /// Advances to `date` in fixed 240 Hz steps (a first frame, or a long gap, steps at most a quarter second).
    func advance(to date: Date, _ input: Input) {
        let dt = lastDate.map { date.timeIntervalSince($0) } ?? 0
        lastDate = date
        advance(by: clamp(dt, 0, Horizon.Field.maxGap), input)
    }

    /// Advances by `dt` seconds in fixed 240 Hz steps (a held still frame steps its whole span at once).
    func advance(by dt: Double, _ input: Input) {
        reduceMotion = input.reduceMotion
        folds = input.folds
        if input.stage != stage { enter(input.stage) }
        pending += max(dt, 0)
        while pending >= Horizon.Field.step {
            pending -= Horizon.Field.step
            step(input)
        }
    }

    private func enter(_ stage: HorizonView.Stage) {
        if stage == .processing { flow = 0 }
        if stage == .failed, !reduceMotion { shake.velocity = Horizon.Failed.kick }
        self.stage = stage
        elapsed = 0
    }

    private func step(_ input: Input) {
        let h = Horizon.Field.step
        let recording = stage.isVoice && input.visible
        live += ((recording ? 1 : 0) - live) * (1 - exp(-h / Horizon.Field.liveFollow))
        let drift: Double = input.reduceMotion ? 0 : stage == .muted ? Horizon.Fold.mutedDrift : 1
        var energy = 0.0
        for i in bands.indices {
            let db = i < input.bands.count ? Double(input.bands[i]) : Horizon.Field.silence
            let raw = recording ? bands[i].auto.step(db, h) : 0
            bands[i].tick(clamp(raw * Horizon.gain, 0, 1), live: live, drift: Horizon.ribbons[i].drift * drift, h)
            energy = max(energy, bands[i].envelope)
        }
        if stage == .processing, !input.reduceMotion { flow += h }
        glow = follow(
            glow, energy * live + Horizon.Field.workingGlow * gather.value, rise: Horizon.Field.glowRise,
            fall: Horizon.Field.glowFall, h)
        if folds { roll.step(stage, loudness: energy, reduceMotion: input.reduceMotion, h) }
        stepSprings(input, h)
        elapsed += h
        time += h
    }

    private func stepSprings(_ input: Input, _ h: Double) {
        let gatherTarget: Double = stage == .processing ? 1 : 0
        let coolTarget: Double = stage == .thinking ? 1 : gatherTarget
        let failTarget: Double = stage == .failed ? 1 : 0
        let shown: Double = input.visible ? 1 : 0
        if input.reduceMotion {
            reach.jump(1)
            scale.jump(1)
            gather.jump(gatherTarget)
            shake.jump(0)
            opacity.step(to: shown, Horizon.reducedFade, h)
            cool.step(to: coolTarget, Horizon.reducedFade, h)
            fail.step(to: failTarget, Horizon.reducedFade, h)
            return
        }
        let fade = Spring(duration: Horizon.transition, bounce: 0)
        let bouncy = Spring(duration: Horizon.transition, bounce: Horizon.bounce)
        // Draws out from the centre on enter, back into it on exit: the same gesture both ways.
        reach.step(to: shown, input.visible ? bouncy : fade, h)
        opacity.step(to: shown, fade, h)
        scale.step(to: input.visible ? 1 : Horizon.Field.hiddenScale, bouncy, h)
        cool.step(to: coolTarget, folds ? Horizon.Fold.cool : fade, h)
        fail.step(to: failTarget, fade, h)
        gather.step(to: gatherTarget, Horizon.gather, h)
        shake.step(to: 0, Horizon.Failed.shake, h)
    }
}

/// A value and its velocity, moved by SwiftUI's `Spring`.
struct SpringState {
    var value: Double
    var velocity = 0.0

    init(_ value: Double) { self.value = value }

    /// Snaps to `value` and clears velocity (Reduce Motion).
    mutating func jump(_ value: Double) {
        self.value = value
        velocity = 0
    }

    mutating func step(to target: Double, _ spring: Spring, _ dt: Double) {
        spring.update(value: &value, velocity: &velocity, target: target, deltaTime: dt)
    }
}

/// The slow auto level: the speaker's recent peak reads as full and the room as silent.
private struct AutoLevel {
    var peak = Horizon.AutoLevel.startPeak
    var room = Horizon.AutoLevel.startRoom

    mutating func step(_ loudness: Double, _ h: Double) -> Double {
        let db = max(loudness, Horizon.Field.silence)
        func ease(_ value: Double, _ target: Double, _ time: Double) -> Double {
            value + (target - value) * (1 - exp(-h / time))
        }
        room = ease(room, db, db < room ? Horizon.AutoLevel.roomFall : Horizon.AutoLevel.roomRise)
        let floor = max(room, Horizon.noiseFloor)
        let lowest = floor + Horizon.AutoLevel.minSpan
        peak =
            db > peak ? ease(peak, db, Horizon.AutoLevel.attack) : ease(peak, lowest, Horizon.autoRelease)
        peak = max(peak, lowest)
        let low = max(floor + Horizon.AutoLevel.roomMargin, peak - Horizon.AutoLevel.range)
        return clamp((db - low) / max(peak - low, 1), 0, 1)
    }
}

/// One voice band: a fast envelope, an amplitude spring on it, a drifting phase, and its recent past.
private struct Band {
    var auto = AutoLevel()
    var envelope = 0.0
    var amplitude = SpringState(0)
    var phase: Double
    private var history = [Double](repeating: 0, count: Horizon.Field.history)
    private var head = 0

    init(phase: Double) { self.phase = phase }

    /// The amplitude spring: `response` Hz at the damping ratio `amplitudeDamping` (bounce is 1 − damping ratio).
    private static let spring = Spring(
        duration: 1 / Horizon.response, bounce: 1 - Horizon.Field.amplitudeDamping)

    mutating func tick(_ level: Double, live: Double, drift: Double, _ h: Double) {
        envelope = follow(envelope, level, rise: Horizon.Field.envelopeRise, fall: Horizon.release, h)
        amplitude.step(to: envelope, Self.spring, h)
        phase = (phase + h * drift * (Horizon.Field.driftBase + Horizon.Field.driftGain * envelope))
            .truncatingRemainder(dividingBy: .tau)
        history[head] = max(amplitude.value, 0) * live
        head = (head + 1) % history.count
    }

    /// The level `delay` seconds ago, interpolated.
    func past(_ delay: Double) -> Double {
        let count = history.count
        let d = min(delay / Horizon.Field.step, Double(count - 2))
        let i = Int(d)
        let k = d - Double(i)
        let a = (head + 2 * count - 1 - i) % count
        let b = (a + count - 1) % count
        return history[a] * (1 - k) + history[b] * k
    }
}

func clamp(_ x: Double, _ low: Double, _ high: Double) -> Double { min(max(x, low), high) }

func smoothstep(_ a: Double, _ b: Double, _ x: Double) -> Double {
    let t = clamp((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)
}

/// Eases `value` toward `target`, over `rise` seconds going up and `fall` coming down.
private func follow(_ value: Double, _ target: Double, rise: Double, fall: Double, _ h: Double) -> Double {
    value + (target - value) * (1 - exp(-h / (target > value ? rise : fall)))
}

extension Double {
    static let tau = 2 * Double.pi
}
