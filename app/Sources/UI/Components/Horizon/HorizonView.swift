import SwiftUI

/// The voice's form: a glowing line that opens into ribbons with a voice, and in a conversation rolls up to think.
public struct HorizonView: View {
    public enum Stage: Sendable {
        case recording, processing, failed
        /// A voice conversation's own: Roci's voice, its thinking (the turning ring), and the microphone off.
        case speaking, thinking, muted

        /// Its ribbons follow somebody's voice.
        var isVoice: Bool { self == .recording || self == .speaking }
    }

    private let stage: Stage
    private let levels: HorizonLevels
    private let label: String
    private let folds: Bool
    private let scale: CGFloat
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.motionHeld) private var motionHeld
    @Environment(\.horizonPresent) private var present
    /// Stepped inside the canvas each frame; a reference, so a frame sets no SwiftUI state.
    @State private var model = Model()

    /// `levels`: the newest loudness of each voice band; `label`: what it shows, for VoiceOver; `folds`: a voice
    /// conversation's, whose thinking is the ring; `scale`: over the row's own size.
    public init(stage: Stage, levels: HorizonLevels, label: String, folds: Bool = false, scale: CGFloat = 1) {
        self.folds = folds
        self.scale = scale
        self.stage = stage
        self.levels = levels
        self.label = label
    }

    public var body: some View {
        TimelineView(.animation(minimumInterval: folds ? 1 / Horizon.Fold.framesPerSecond : nil, paused: motionHeld)) {
            timeline in
            Canvas { context, size in
                let input = HorizonField.Input(
                    stage: stage, visible: present, bands: levels.bands, reduceMotion: reduceMotion,
                    folds: folds)
                var context = context
                context.scaleBy(x: scale, y: scale)
                let width = size.width / scale
                if motionHeld {
                    let still = HorizonField()
                    still.advance(by: Horizon.stillFrame, input)
                    HorizonPainter(field: still, context: context, width: width).draw()
                } else {
                    model.field.advance(to: timeline.date, input)
                    HorizonPainter(field: model.field, context: context, width: width).draw()
                }
            }
        }
        .frame(height: Horizon.height * scale)
        // Its own layer, so the ribbons' blend mixes them with each other, not with what lies behind.
        .compositingGroup()
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityAddTraits(.isImage)
    }
}

extension HorizonView {
    /// Holds the view's one `HorizonField`, made lazily as `@State` builds its value on every init.
    fileprivate final class Model {
        lazy var field = HorizonField()
    }
}

extension EnvironmentValues {
    /// False while a `VoicePill.transition` removes the pill, so its line draws back into its centre.
    @Entry var horizonPresent = true
}

/// One frame of the line, painted across a row `width` wide (the old app's `draw`).
struct HorizonPainter {
    let field: HorizonField
    var context: GraphicsContext
    let pose: HorizonField.Pose
    let look: Horizon.Look
    let colors: Colors
    /// Half the line, pt.
    let half: Double

    /// The `Palette.horizon*` roles, resolved once per frame for mixing along the line.
    struct Colors {
        let low, mid, high, line, work, workCore, fail: Color.Resolved

        /// `voice`: whose they are, the user's, Roci's or nobody's (muted).
        init(_ environment: EnvironmentValues, voice: HorizonRoll.Voice) {
            func blend(_ user: Color, _ roci: Color) -> Color.Resolved {
                let own = user.resolve(in: environment)
                guard voice.user < 1 else { return own }
                let spoken = mix(
                    own, roci.resolve(in: environment), voice.roci / max(voice.user + voice.roci, .ulpOfOne))
                return mix(spoken, Palette.tertiaryText.resolve(in: environment), voice.nobody)
            }
            low = blend(Palette.horizonLow, Palette.horizonSpeakLow)
            mid = blend(Palette.horizonMid, Palette.horizonSpeakMid)
            high = blend(Palette.horizonHigh, Palette.horizonSpeakHigh)
            line = blend(Palette.horizonLine, Palette.horizonSpeakLine)
            work = Palette.horizonWork.resolve(in: environment)
            workCore = Palette.horizonWorkCore.resolve(in: environment)
            fail = Palette.horizonFail.resolve(in: environment)
        }
    }

    init(field: HorizonField, context: GraphicsContext, width: Double) {
        self.field = field
        self.context = context
        pose = field.pose
        look = context.environment.colorScheme == .dark ? Horizon.dark : Horizon.light
        colors = Colors(context.environment, voice: field.roll.voice)
        half = max(width / 2 - Horizon.endInset, 0) * pose.reach
        self.context.translateBy(x: width / 2 + pose.shake, y: Horizon.height / 2)
        self.context.scaleBy(x: pose.scale, y: pose.scale)
        self.context.opacity = pose.opacity
    }

    func draw() {
        if field.roll.fold > Horizon.Paint.coreThreshold { return drawRolled() }
        drawGlow(strength: 1)
        var blended = context
        blended.blendMode = look.blend
        if half > Horizon.Paint.minHalf {
            for i in Horizon.ribbons.indices { drawRibbon(i, in: blended) }
            drawLine(in: blended)
        }
        drawCore(in: blended)
    }

    /// A colour at `x` pt along the line: warm while you speak, cool where the teal has reached, red on failure.
    func tint(_ warm: Color.Resolved, _ cool: Color.Resolved, at x: Double) -> Color.Resolved {
        mix(mix(warm, cool, field.cool(at: x, half: half)), colors.fail, pose.fail)
    }

    /// The point `u` (0–1) of the way along the line, pt from its centre.
    private func x(_ u: Double) -> Double { -half + u * half * 2 }

    /// The line's ends fade to nothing, so it has no hard tips.
    func edge(_ u: Double) -> Double { pow(max(sin(.pi * u), 0), Horizon.Paint.edgePower) }

    /// A left-to-right gradient across the line, its colour and alpha sampled along it.
    private func along(_ color: (Double) -> Color.Resolved, alpha: (Double) -> Double) -> GraphicsContext.Shading {
        let stops = (0...Horizon.Paint.gradientStops).map { k in
            let u = Double(k) / Double(Horizon.Paint.gradientStops)
            var resolved = color(u)
            resolved.opacity = Float(min(max(alpha(u), 0), 1))
            return Gradient.Stop(color: Color(resolved), location: u)
        }
        return .linearGradient(
            Gradient(stops: stops), startPoint: CGPoint(x: -half, y: .zero), endPoint: CGPoint(x: half, y: .zero))
    }

    /// A soft dawn under the line that brightens with how much you've been speaking.
    func drawGlow(strength share: Double) {
        var glow = context
        var color = tint(colors.low, colors.work, at: 0)
        let strength =
            share * look.glowStrength
            * (Horizon.Paint.glowBase + Horizon.Paint.glowBreath * pose.breath + Horizon.Paint.glowVoice
                * min(pose.glow, 1))
        glow.scaleBy(x: max(half, 1) / Horizon.Paint.glowUnit, y: Horizon.Paint.glowFlatten)
        let radius = Horizon.Paint.glowRadius
        let drop = Horizon.Paint.glowDrop
        color.opacity = Float(min(strength, 1))
        var clear = color
        clear.opacity = 0
        glow.fill(
            Path(CGRect(x: -radius, y: drop - radius, width: radius * 2, height: radius * 2)),
            with: .radialGradient(
                Gradient(colors: [Color(color), Color(clear)]), center: CGPoint(x: .zero, y: drop), startRadius: 0,
                endRadius: radius))
    }

    /// One silk ribbon: a filled band with a bright thread along its centre.
    private func drawRibbon(_ i: Int, in context: GraphicsContext) {
        let samples = Horizon.Paint.samples
        var top = [CGPoint](), center = [CGPoint](), bottom = [CGPoint]()
        top.reserveCapacity(samples + 1)
        center.reserveCapacity(samples + 1)
        bottom.reserveCapacity(samples + 1)
        var sample = HorizonField.Sample()
        var peak = 0.0
        for s in 0...samples {
            let u = Double(s) / Double(samples)
            field.ribbon(i, at: u, half: half, into: &sample)
            top.append(CGPoint(x: x(u), y: sample.top))
            center.append(CGPoint(x: x(u), y: sample.center))
            bottom.append(CGPoint(x: x(u), y: sample.bottom))
            peak = max(peak, sample.level)
        }
        let warm = [colors.low, colors.mid, colors.high][i]
        let cool = mix(colors.work, colors.workCore, Double(i) / Double(max(Horizon.ribbons.count - 1, 1)))
        let colorAt = { (u: Double) in tint(warm, cool, at: x(u)) }

        var body = Path()
        body.addLines(top + bottom.reversed())
        body.closeSubpath()
        let bodyAlpha =
            look.ribbonFloor + look.ribbonGain * min(peak * Horizon.Paint.bodyPeakGain, 1) + Horizon.Paint.bodyGather
            * pose.gather
        context.fill(body, with: along(colorAt) { edge($0) * bodyAlpha })

        var thread = Path()
        thread.addLines(center)
        let threadAlpha =
            Horizon.Paint.threadBase + Horizon.Paint.threadPeak * peak + Horizon.Paint.threadGather * pose.gather
        context.stroke(
            thread, with: along({ mix(colorAt($0), colors.line, Horizon.Paint.sheen) }) { edge($0) * threadAlpha },
            lineWidth: Horizon.Paint.threadWidth)
    }

    /// The horizon line itself: breathing at rest, twanging once on failure.
    private func drawLine(in context: GraphicsContext) {
        let samples = Horizon.Paint.lineSamples
        var line = Path()
        line.addLines(
            (0...samples).map { s in
                let u = Double(s) / Double(samples)
                return CGPoint(x: x(u), y: field.limit(field.pluck(u)))
            })
        let alpha = look.lineAlpha + Horizon.Paint.lineBreath * pose.breath * (1 - min(pose.glow, 1))
        context.stroke(
            line, with: along({ tint(colors.line, colors.workCore, at: x($0)) }) { edge($0) * alpha },
            style: StrokeStyle(lineWidth: Horizon.Paint.lineWidth, lineCap: .round))
    }

    /// The teal core the transcribing waves gather into; it swells gently as each crest arrives.
    private func drawCore(in context: GraphicsContext) {
        let strength = min(pose.gather, 1)
        guard strength >= Horizon.Paint.coreThreshold else { return }
        let arrival = field.arrival
        let alpha = strength * (Horizon.Paint.coreAlpha + Horizon.Paint.coreArrival * arrival)
        let radius = Horizon.Paint.coreRadius + Horizon.Paint.coreSwell * arrival
        var core = context
        core.scaleBy(x: Horizon.Paint.coreStretch.width, y: Horizon.Paint.coreStretch.height)
        func color(_ color: Color.Resolved, _ opacity: Double) -> Color {
            var color = color
            color.opacity = Float(min(max(opacity, 0), 1))
            return Color(color)
        }
        let gradient = Gradient(stops: [
            .init(color: color(colors.workCore, alpha), location: 0),
            .init(color: color(colors.work, Horizon.Paint.coreMidAlpha * alpha), location: Horizon.Paint.coreMidStop),
            .init(color: color(colors.work, 0), location: 1),
        ])
        core.fill(
            Path(CGRect(x: -radius, y: -radius, width: radius * 2, height: radius * 2)),
            with: .radialGradient(gradient, center: .zero, startRadius: 0, endRadius: radius))
    }
}

/// `a` mixed toward `b` by `t`, per sRGB component (as the old canvas mixed them).
func mix(_ a: Color.Resolved, _ b: Color.Resolved, _ t: Double) -> Color.Resolved {
    let t = Float(t)
    var out = a
    out.red += (b.red - a.red) * t
    out.green += (b.green - a.green) * t
    out.blue += (b.blue - a.blue) * t
    return out
}

#Preview("Horizon") {
    let speech = HorizonLevels([-18, -24, -32])
    let silence = HorizonLevels()
    VStack(spacing: 0) {
        ForEach([ColorScheme.light, .dark], id: \.self) { scheme in
            VStack(spacing: 0) {
                HorizonView(stage: .recording, levels: speech, label: "Recording")
                HorizonView(stage: .recording, levels: silence, label: "Starting")
                HorizonView(stage: .processing, levels: silence, label: "Transcribing")
                HorizonView(stage: .failed, levels: silence, label: "Transcription failed")
                HorizonView(stage: .speaking, levels: speech, label: "Speaking", folds: true)
                HorizonView(stage: .thinking, levels: silence, label: "Thinking", folds: true)
                HorizonView(stage: .muted, levels: silence, label: "Muted", folds: true)
            }
            .padding(Spacing.medium)
            .background(Palette.page)
            .environment(\.colorScheme, scheme)
        }
    }
    .frame(width: Layout.chatColumn)
    .motionStill(true)
}
