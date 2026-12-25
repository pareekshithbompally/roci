import SwiftUI

/// The line while it rolls up, and the ring of silk it becomes: the ribbons open into threads on the way.
extension HorizonPainter {
    func drawRolled() {
        let fold = field.roll.fold
        let silk = smoothstep(0.10, 0.62, fold)
        let bend = field.roll.bend(half: max(half, 1), free: field.free)
        drawGlow(strength: 1 - silk)
        if silk < 1 { drawBentLine(bend, fold: fold, strength: 1 - silk) }
        if silk > 0 { drawSilk(bend, fold: fold, strength: silk) }
    }

    /// The bent line's points, as shares (-1…1) of the way along it.
    private func shares(_ count: Int) -> [Double] { (0...count).map { -1 + 2 * Double($0) / Double(count) } }

    /// Ribbon `i`'s samples along the bent line: its swing settles as the threads take over.
    private func samples(_ i: Int, at shares: [Double], half: Double, fold: Double) -> [HorizonField.Sample] {
        let settled = smoothstep(0.1, 0.8, fold)
        let thin = field.free * 0.10 * Horizon.ribbons[i].thickness
        return shares.map { share in
            var sample = HorizonField.Sample()
            field.ribbon(i, at: (share + 1) / 2, half: half, into: &sample)
            let thickness = (sample.bottom - sample.top) * (1 - settled) + thin * settled
            sample.center *= 1 - settled
            sample.top = sample.center - thickness / 2
            sample.bottom = sample.center + thickness / 2
            return sample
        }
    }

    /// The colour at `share` along the bent line.
    private func tint(_ warm: Color.Resolved, _ cool: Color.Resolved, share: Double, opacity: Double) -> Color {
        var color = tint(warm, cool, at: share * half)
        color.opacity = Float(clamp(opacity, 0, 1))
        return Color(color)
    }

    private func drawBentLine(_ bend: HorizonRoll.Bend, fold: Double, strength: Double) {
        var context = context
        context.blendMode = look.blend
        let shares = shares(Horizon.Fold.bentSamples)
        let length = half + (bend.half - half) * smoothstep(0, 0.3, fold)
        for (i, warm) in [colors.low, colors.mid, colors.high].enumerated() {
            let samples = samples(i, at: shares, half: length, fold: fold)
            let peak = samples.map(\.level).max() ?? 0
            let body = look.ribbonFloor + look.ribbonGain * min(peak * Horizon.Paint.bodyPeakGain, 1)
            for (at, next) in zip(shares.indices, shares.indices.dropFirst()) {
                let share = (shares[at] + shares[next]) / 2
                var piece = Path()
                piece.addLines([
                    bend.place(shares[at], samples[at].top), bend.place(shares[next], samples[next].top),
                    bend.place(shares[next], samples[next].bottom), bend.place(shares[at], samples[at].bottom),
                ])
                let alpha = edge((share + 1) / 2) * body * strength
                context.fill(piece, with: .color(tint(warm, colors.work, share: share, opacity: alpha)))
            }
        }
        for (at, next) in zip(shares.indices, shares.indices.dropFirst()) {
            let share = (shares[at] + shares[next]) / 2
            var piece = Path()
            piece.addLines([bend.place(shares[at], 0), bend.place(shares[next], 0)])
            let alpha = edge((share + 1) / 2) * look.lineAlpha * strength
            context.stroke(
                piece, with: .color(tint(colors.line, colors.workCore, share: share, opacity: alpha)),
                lineWidth: Horizon.Paint.lineWidth)
        }
    }

    private func drawSilk(_ bend: HorizonRoll.Bend, fold: Double, strength: Double) {
        let isDark = context.environment.colorScheme == .dark
        drawRingLight(bend, strength: smoothstep(0.62, 1, fold), isDark: isDark)
        let silk = Silk(
            deep: Palette.horizonSilkDeep.resolve(in: context.environment),
            mid: Palette.horizonSilk.resolve(in: context.environment),
            sheen: Palette.horizonSilkSheen.resolve(in: context.environment), isDark: isDark)
        let shares = shares(Horizon.Fold.threadSamples)
        let ribbons = Horizon.ribbons.indices.map { samples($0, at: shares, half: bend.half, fold: fold) }
        var woven = context
        woven.blendMode = isDark ? .plusLighter : .normal
        // Threads light each other up in their own layer, then the ring joins what is under it.
        woven.drawLayer { layer in
            layer.blendMode = isDark ? .screen : .normal
            for thread in 0..<Horizon.Fold.threads {
                draw(thread, of: silk, along: shares, ribbons: ribbons, bend, fold: fold, strength: strength, in: layer)
            }
        }
    }

    private struct Silk {
        let deep, mid, sheen: Color.Resolved
        let isDark: Bool
    }

    /// One thread: it starts inside its ribbon and spreads into the weave, in whole waves so its ends always meet.
    private func draw(
        _ thread: Int, of silk: Silk, along shares: [Double], ribbons: [[HorizonField.Sample]],
        _ bend: HorizonRoll.Bend, fold: Double, strength: Double, in context: GraphicsContext
    ) {
        let count = Horizon.Fold.threads
        let ribbon = thread % ribbons.count
        let side = Double(thread) / Double(count - 1) * 2 - 1
        let within = (Double(thread / ribbons.count) + 0.5) / Double(count / ribbons.count)
        let (closed, woven) = (smoothstep(0.975, 1, fold), smoothstep(0.15, 0.85, fold))
        let weave = field.roll.weave
        var path = Path()
        path.addLines(
            shares.enumerated().map { at, share in
                let sample = ribbons[ribbon][at]
                let flat = sample.top + (sample.bottom - sample.top) * within
                let angle = Double.pi * share
                let wave =
                    0.12 * sin(angle - weave * 0.8 + side * 0.95) + 0.56 * sin(2 * angle - weave * 1.25 + side * 1.35)
                    + 0.38 * sin(3 * angle - weave * 1.7 + side * 1.75)
                let pinned = pow(max(1 - pow(abs(share), 5), 0), 0.8)
                let spread = Horizon.Fold.wave * wave + Horizon.Fold.spread * side
                let silky = -field.free * spread * (pinned + (1 - pinned) * closed)
                return bend.place(share, flat + (silky - flat) * woven)
            })
        if closed > 0.4 { path.closeSubpath() }

        let warm = [colors.low, colors.mid, colors.high][ribbon]
        let middle = 1 - abs(side)
        func shading(_ alpha: Double, isLit: Bool) -> GraphicsContext.Shading {
            let stops = (0...32).map { step in
                let share = -1 + Double(step) / 16
                let angle = Double.pi * share
                let teal = mix(silk.deep, silk.mid, 0.5 + 0.5 * sin(side * 2.1 + angle - weave * 0.35))
                let cool = silk.isDark ? mix(teal, silk.sheen, 0.55 * middle) : teal
                let light = isLit ? 0.72 + 0.5 * cos(2 * angle - weave * 1.25 + side * 1.35 + 0.8) : 1
                let taper = pow(max(1 - share * share, 0), 1.1 - 0.5 * fold)
                let opacity = (taper + (1 - taper) * closed) * strength * light * alpha
                return Gradient.Stop(
                    color: tint(mix(warm, colors.line, 0.4 * middle), cool, share: share, opacity: opacity),
                    location: clamp((share * bend.sweep + .pi) / .tau, 0, 1))
            }
            return .conicGradient(
                Gradient(stops: stops), center: CGPoint(x: .zero, y: bend.drop),
                angle: .radians(bend.turn - 1.5 * .pi))
        }
        let (halo, line) = (Horizon.Fold.haloAlpha, Horizon.Fold.threadAlpha)
        let width = Horizon.Fold.threadWidth
        context.stroke(
            path, with: shading(silk.isDark ? halo.dark : halo.light, isLit: false),
            style: StrokeStyle(lineWidth: width * Horizon.Fold.haloWidth, lineJoin: .round))
        context.stroke(
            path, with: shading(silk.isDark ? line.dark : line.light, isLit: true),
            style: StrokeStyle(lineWidth: width, lineJoin: .round))
    }

    /// Light hugging the ring, not a disc behind it.
    private func drawRingLight(_ bend: HorizonRoll.Bend, strength: Double, isDark: Bool) {
        guard strength > 0 else { return }
        let reach = bend.radius * Horizon.Fold.lightReach
        let level = strength * (isDark ? Horizon.Fold.lightAlpha.dark : Horizon.Fold.lightAlpha.light)
        let color = tint(colors.low, colors.work, at: 0)
        let stops = (0...20).map { step in
            let at = Double(step) / 20
            let off = abs(at * reach - bend.radius) / bend.radius * 0.52
            var glow = color
            let alpha = (0.17 * exp(-off * 4.6) + 0.13 * exp(-off * 13)) * (1 - smoothstep(0.7, 1, at)) * level
            glow.opacity = Float(clamp(alpha, 0, 1))
            return Gradient.Stop(color: Color(glow), location: at)
        }
        context.fill(
            Path(CGRect(x: -reach, y: -reach, width: reach * 2, height: reach * 2)),
            with: .radialGradient(Gradient(stops: stops), center: .zero, startRadius: 0, endRadius: reach))
    }
}
