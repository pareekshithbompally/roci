import SwiftUI

/// Horizon, the dictation voice indicator: a full-width line that opens into ribbons as you speak.
enum Horizon {
    // MARK: Tuning

    /// Height of the line's row, pt; ribbons stay `rimClearance` inside it.
    static let height: CGFloat = 44
    static let rimClearance = 5.0
    /// Space kept clear at each end of the line, pt.
    static let endInset = 6.0
    /// Line length the ribbon shapes are tuned for, pt.
    static let referenceSpan = 600.0
    /// Voice history travel speed from the centre, pt/s.
    static let historySpeed = 320.0
    static let gain = 1.0
    /// Amplitude spring frequency, Hz.
    static let response = 6.5
    static let release = 0.15
    /// Enter, exit and morph duration, s, and the enter's bounce: the HUD's spring.
    static let transition = Motion.Voice.morphDuration
    static let bounce = Motion.Voice.morphBounce
    static let autoRelease = 3.0
    /// dBFS below which input never lifts the line.
    static let noiseFloor = -60.0
    /// Teal spreading out from the centre as transcribing starts, s.
    static let handover = 0.55
    static let glow = 1.0

    /// One ribbon: how it moves while you speak, and its calm wave while transcribing.
    struct Ribbon {
        /// Half-waves across a line of `referenceSpan` while speaking.
        let cycles: Double
        /// Sideways drift while speaking, rad/s at rest.
        let drift: Double
        /// Share of the free height it may swing, and its thickness as a share of the free height.
        let height: Double
        let thickness: Double
        /// Transcribing: waves from one end to the centre (per `referenceSpan`), waves per second, share of the height.
        let gather: (waves: Double, rate: Double, height: Double)
    }

    static let ribbons = [
        Ribbon(cycles: 2.2, drift: 0.9, height: 1, thickness: 1, gather: (waves: 3, rate: 0.42, height: 0.42)),
        Ribbon(cycles: 3.4, drift: 1.6, height: 0.8, thickness: 0.7, gather: (waves: 4.4, rate: 0.55, height: 0.3)),
        Ribbon(cycles: 5.6, drift: 2.7, height: 0.6, thickness: 0.38, gather: (waves: 6.2, rate: 0.7, height: 0.2)),
    ]

    /// Transcription failed: the line shakes "no" while it twangs once.
    enum Failed {
        static let kick = 190.0
        static let shake = Spring(duration: 1.0 / 7, bounce: 0.78)
        static let pluck = 7.0
        static let pluckDecay = 0.28
        static let pluckHz = 8.0
        static let pluckLoops = 2.0
    }

    /// Short opacity-only fade under Reduce Motion: the app's one reduced fade.
    static let reducedFade = Spring(duration: Motion.Voice.reducedDuration, bounce: 0)
    /// The waves gathering into the core while the app works.
    static let gather = Spring(duration: 0.625, bounce: 0.1)
    /// Held motion (snapshots, `motionHeld`) draws the line as it stands this long after its stage began, s.
    static let stillFrame = 2.0

    // MARK: Fold (a voice conversation's thinking)

    /// The line rolls over from the top until its ends meet at the bottom, then turns: a ring of silk in the same band.
    enum Fold {
        /// The ring's radius, a share of the free height.
        static let radius = 0.77
        static let roll = Spring(duration: 1.15, bounce: 0)
        /// Teal runs down with the roll.
        static let cool = Spring(duration: 1.035, bounce: 0)
        /// Closed this far it turns, rad/s; it eases into the speed over `turnEase` seconds.
        static let turnsFrom = 0.93
        static let turn = 1.5
        static let turnEase = 0.35
        /// Opening, its join first comes round to the bottom: this spring's rate, and how near it lets go, rad.
        static let land = 7.5
        static let opensWithin = 1.1
        /// Whose colours it wears changes over this, s.
        static let voiceEase = 0.16
        /// Muted, the ribbons drift at this share of their speed.
        static let mutedDrift = 0.2
        /// The threads: how many, and how far they wave and spread, shares of the free height.
        static let threads = 18
        static let wave = 0.105
        static let spread = 0.048
        /// The weave's pace, rad/s, and what the roll adds to it.
        static let weave = 1.0
        static let weaveFolded = 1.4
        /// Points along a bent line, and along each thread.
        static let bentSamples = 100
        static let threadSamples = 72
        static let threadWidth = 0.34
        /// The soft light round each thread: its width in threads, and its strength in light and dark.
        static let haloWidth = 6.0
        static let haloAlpha = (light: 0.055, dark: 0.065)
        static let threadAlpha = (light: 0.60, dark: 0.74)
        /// The light hugging the ring: how far it reaches, in radii, and its strength in light and dark.
        static let lightReach = 2.9
        static let lightAlpha = (light: 1.0, dark: 1.25)
        /// A voice conversation is drawn this many times a second: it stays open for long.
        static let framesPerSecond = 30.0
        /// The full view's form, over the row's.
        static let fullScale: CGFloat = 2.5
    }

    // MARK: Look

    /// The line's look per appearance.
    struct Look {
        let blend: GraphicsContext.BlendMode
        let ribbonFloor: Double
        let ribbonGain: Double
        let lineAlpha: Double
        let glowStrength: Double
    }

    static let dark = Look(blend: .plusLighter, ribbonFloor: 0.18, ribbonGain: 0.55, lineAlpha: 0.45, glowStrength: 0.6)
    static let light = Look(blend: .multiply, ribbonFloor: 0.22, ribbonGain: 0.6, lineAlpha: 0.55, glowStrength: 0.35)

    // MARK: Field (the old field.ts)

    enum Field {
        /// Fixed step, s, and the voice history it keeps, steps.
        static let step = 1.0 / 240
        static let history = 512
        /// A first frame or a long gap steps at most this far, s.
        static let maxGap = 0.25
        static let breathPeriod = 5.5
        static let hiddenScale = 0.9
        static let minScale = 0.01
        /// How far reach and the gather may overshoot.
        static let maxReach = 1.05
        static let maxGather = 1.2
        static let liveFollow = 0.55
        static let envelopeRise = 0.022
        /// The amplitude spring's damping ratio (its frequency is `response`).
        static let amplitudeDamping = 0.52
        static let glowRise = 0.25
        static let glowFall = 1.2
        /// How much of the dawn glow the calm transcribing waves keep lit.
        static let workingGlow = 0.3
        /// Width over which teal blends into copper at its front, pt.
        static let coolFront = 24.0
        /// Ribbon window: ends pinned, middle free.
        static let windowPower = 1.6
        /// Starting phase between neighbouring ribbons, rad.
        static let phaseSpacing = 2.1
        /// Drift speed: a base share, plus the envelope's.
        static let driftBase = 0.5
        static let driftGain = 1.4
        /// Ribbon thickness: at rest, with voice, and while gathering.
        static let thicknessBase = 0.25
        static let thicknessLevel = 1.6
        static let thicknessGather = 0.5
        /// The gathering waves fade in between these shares of the half line from the centre.
        static let gatherInner = 0.04
        static let gatherOuter = 0.4
        /// A band with nothing measured, dBFS.
        static let silence = -120.0
    }

    /// The slow auto level: the speaker's recent peak reads as full and the room as silent (dB, s).
    enum AutoLevel {
        static let startPeak = -30.0
        static let startRoom = -55.0
        static let minSpan = 16.0
        static let range = 24.0
        static let roomMargin = 5.0
        static let attack = 0.04
        static let roomFall = 0.3
        static let roomRise = 6.0
    }

    // MARK: Paint (the old Horizon.tsx)

    enum Paint {
        static let samples = 140
        static let lineSamples = 80
        static let gradientStops = 16
        /// The line's ends fade to nothing: this power of a sine.
        static let edgePower = 0.9
        /// Nothing is drawn along a line shorter than this half, pt.
        static let minHalf = 0.5
        /// The thread along each ribbon's centre leans this far toward the line colour.
        static let sheen = 0.5
        static let threadWidth = 0.6
        static let lineWidth = 0.9
        /// Ribbon body alpha: the loudest point's gain, and what the gather adds.
        static let bodyPeakGain = 1.4
        static let bodyGather = 0.15
        /// Thread alpha: at rest, with voice, while gathering.
        static let threadBase = 0.25
        static let threadPeak = 0.6
        static let threadGather = 0.2
        /// The line brightens with the breath while there's no voice.
        static let lineBreath = 0.2
        /// Dawn glow: a wide, low band under the line (its unit circle, stretched to the line and flattened), pt.
        static let glowRadius = 46.0
        static let glowUnit = 40.0
        static let glowFlatten = 0.32
        static let glowDrop = 8.0
        /// Glow alpha: at rest, with the breath, with voice.
        static let glowBase = 0.08
        static let glowBreath = 0.05
        static let glowVoice = 0.5
        /// The teal core the transcribing waves gather into: radius, stretch, swell per crest, alphas, mid stop.
        static let coreRadius = 8.0
        static let coreStretch = CGSize(width: 2.2, height: 1)
        static let coreSwell = 3.0
        static let coreAlpha = 0.55
        static let coreArrival = 0.3
        static let coreMidStop = 0.4
        static let coreMidAlpha = 0.45
        static let coreThreshold = 0.01
    }
}
