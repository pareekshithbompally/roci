import SwiftUI

/// Dictation's voice indicator (the old app's Horizon): a full-width glowing line that opens into copper ribbons with
/// your voice, gathers into a teal core while the words are transcribed, and shakes red when that fails. It draws back
/// into its centre while a `VoicePill.transition` takes it away. Under Reduce Motion it only fades; while motion is
/// held it draws one still frame (`Horizon.stillFrame`). It reads `levels` on each frame it draws, so a new reading
/// never re-renders the view.
public struct HorizonView: View {
    public enum Stage: Sendable {
        case recording, processing, failed
    }

    private let stage: Stage
    private let levels: HorizonLevels
    private let label: String
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.motionHeld) private var motionHeld
    @Environment(\.horizonPresent) private var present
    /// Stepped inside the canvas each frame; a reference, so a frame sets no SwiftUI state. Its field is made once, on
    /// the first frame drawn, not each time the view is initialised.
    @State private var model = Model()

    /// `levels`: the newest loudness of each voice band; `label`: what it shows, for VoiceOver.
    public init(stage: Stage, levels: HorizonLevels, label: String) {
        self.stage = stage
        self.levels = levels
        self.label = label
    }

    public var body: some View {
        TimelineView(.animation(paused: motionHeld)) { timeline in
            Canvas { context, size in
                let input = HorizonField.Input(
                    stage: stage, visible: present, bands: levels.bands, reduceMotion: reduceMotion)
                if motionHeld {
                    let still = HorizonField()
                    still.advance(by: Horizon.stillFrame, input)
                    HorizonPainter(field: still, context: context, width: size.width).draw()
                } else {
                    model.field.advance(to: timeline.date, input)
                    HorizonPainter(field: model.field, context: context, width: size.width).draw()
                }
            }
        }
        .frame(height: Horizon.height)
        // Its own layer, so the ribbons' blend mixes them with each other, not with what lies behind.
        .compositingGroup()
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityAddTraits(.isImage)
    }
}

extension HorizonView {
    /// Holds the view's one `HorizonField`. `@State` builds its initial value on every init of the view and keeps only
    /// the first, so the field itself is made lazily here, once.
    fileprivate final class Model {
        lazy var field = HorizonField()
    }
}

extension EnvironmentValues {
    /// False while a `VoicePill.transition` removes the pill, so its line draws back into its centre.
    @Entry var horizonPresent = true
}

/// One frame of the line, painted across a row `width` wide (the old app's `draw`).
private struct HorizonPainter {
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

        init(_ environment: EnvironmentValues) {
            low = Palette.horizonLow.resolve(in: environment)
            mid = Palette.horizonMid.resolve(in: environment)
            high = Palette.horizonHigh.resolve(in: environment)
            line = Palette.horizonLine.resolve(in: environment)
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
        colors = Colors(context.environment)
        half = max(width / 2 - Horizon.endInset, 0) * pose.reach
        self.context.translateBy(x: width / 2 + pose.shake, y: Horizon.height / 2)
        self.context.scaleBy(x: pose.scale, y: pose.scale)
        self.context.opacity = pose.opacity
    }

    func draw() {
        drawGlow()
        var blended = context
        blended.blendMode = look.blend
        if half > Horizon.Paint.minHalf {
            for i in Horizon.ribbons.indices { drawRibbon(i, in: blended) }
            drawLine(in: blended)
        }
        drawCore(in: blended)
    }

    /// A colour at `x` pt along the line: warm while you speak, cool where the teal has reached, red on failure.
    private func tint(_ warm: Color.Resolved, _ cool: Color.Resolved, at x: Double) -> Color.Resolved {
        mix(mix(warm, cool, field.cool(at: x, half: half)), colors.fail, pose.fail)
    }

    /// The point `u` (0–1) of the way along the line, pt from its centre.
    private func x(_ u: Double) -> Double { -half + u * half * 2 }

    /// The line's ends fade to nothing, so it has no hard tips.
    private func edge(_ u: Double) -> Double { pow(max(sin(.pi * u), 0), Horizon.Paint.edgePower) }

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
    private func drawGlow() {
        var glow = context
        var color = tint(colors.low, colors.work, at: 0)
        let strength =
            look.glowStrength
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
private func mix(_ a: Color.Resolved, _ b: Color.Resolved, _ t: Double) -> Color.Resolved {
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
            }
            .padding(Spacing.medium)
            .background(Palette.page)
            .environment(\.colorScheme, scheme)
        }
    }
    .frame(width: Layout.chatColumn)
    .motionStill(true)
}
