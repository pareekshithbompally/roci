import SwiftUI

/// The line while it rolls up, and the ring of silk it becomes: the ribbons open into threads on the way.
extension HorizonPainter {
    func drawRolled() {
        let fold = field.roll.fold
        let silk = smoothstep(0.10, 0.62, fold)
        let bend = field.roll.bend(half: max(half, 1), free: field.free)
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
        let silk = HorizonSilk(
            deep: Palette.horizonSilkDeep.resolve(in: context.environment),
            mid: Palette.horizonSilk.resolve(in: context.environment),
            sheen: Palette.horizonSilkSheen.resolve(in: context.environment), isDark: isDark)
        let isClosed = fold > Horizon.Fold.closed && pose.fail == 0
        let paints = paints(of: silk, bend, fold: fold, strength: strength, isClosed: isClosed)
        let paths = isClosed ? closedPaths(bend) : openPaths(bend, fold: fold)
        let angle = Angle.radians(
            bend.turn - 1.5 * .pi + (field.roll.weave - paints.weave) * Horizon.Fold.lightPace / 2)
        let center = CGPoint(x: .zero, y: bend.drop)
        let width = Horizon.Fold.threadWidth
        var woven = context
        woven.blendMode = isDark ? .plusLighter : .normal
        // Threads light each other up in their own layer, then the ring joins what is under it.
        woven.drawLayer { layer in
            layer.blendMode = isDark ? .screen : .normal
            for (path, paint) in zip(paths, paints.threads) {
                layer.stroke(
                    path, with: .conicGradient(paint.halo, center: center, angle: angle),
                    style: StrokeStyle(lineWidth: width * Horizon.Fold.haloWidth, lineJoin: .round))
                layer.stroke(
                    path, with: .conicGradient(paint.line, center: center, angle: angle),
                    style: StrokeStyle(lineWidth: width, lineJoin: .round))
            }
        }
    }

    // MARK: Colours

    /// Every thread's colours: worked out each frame while it rolls, and once for a closed ring, which only turns them.
    private func paints(
        of silk: HorizonSilk, _ bend: HorizonRoll.Bend, fold: Double, strength: Double, isClosed: Bool
    ) -> HorizonSilk.Paints {
        if isClosed, let kept = field.paints, kept.silk == silk { return kept }
        let (halo, line) = (Horizon.Fold.haloAlpha, Horizon.Fold.threadAlpha)
        let threads = (0..<Horizon.Fold.threads).map { thread in
            HorizonSilk.Paint(
                halo: gradient(
                    thread, of: silk, bend, fold: fold, alpha: strength * (silk.isDark ? halo.dark : halo.light),
                    isLit: false),
                line: gradient(
                    thread, of: silk, bend, fold: fold, alpha: strength * (silk.isDark ? line.dark : line.light),
                    isLit: true))
        }
        let paints = HorizonSilk.Paints(silk: silk, weave: field.roll.weave, threads: threads)
        field.paints = isClosed ? paints : nil
        return paints
    }

    /// One thread's colours round the ring.
    private func gradient(
        _ thread: Int, of silk: HorizonSilk, _ bend: HorizonRoll.Bend, fold: Double, alpha: Double, isLit: Bool
    ) -> Gradient {
        let side = HorizonSilk.side(thread)
        let weave = field.roll.weave
        let closed = smoothstep(0.975, 1, fold)
        let warm = [colors.low, colors.mid, colors.high][thread % Horizon.ribbons.count]
        let middle = 1 - abs(side)
        let count = Horizon.Paint.gradientStops
        let stops = (0...count).map { step in
            let share = -1 + 2 * Double(step) / Double(count)
            let angle = Double.pi * share
            let teal = mix(silk.deep, silk.mid, 0.5 + 0.5 * sin(side * 2.1 + angle - weave * 0.35))
            let cool = silk.isDark ? mix(teal, silk.sheen, 0.55 * middle) : teal
            let light =
                isLit ? 0.72 + 0.5 * cos(2 * angle - weave * Horizon.Fold.lightPace + side * 1.35 + 0.8) : 1
            let taper = pow(max(1 - share * share, 0), 1.1 - 0.5 * fold)
            let opacity = (taper + (1 - taper) * closed) * light * alpha
            return Gradient.Stop(
                color: tint(mix(warm, colors.line, 0.4 * middle), cool, share: share, opacity: opacity),
                location: clamp((share * bend.sweep + .pi) / .tau, 0, 1))
        }
        return Gradient(stops: stops)
    }

    // MARK: Shapes

    /// The threads while the line rolls: each starts inside its ribbon and spreads into the weave.
    private func openPaths(_ bend: HorizonRoll.Bend, fold: Double) -> [Path] {
        let shares = shares(Horizon.Fold.threadSamples)
        let ribbons = Horizon.ribbons.indices.map { samples($0, at: shares, half: bend.half, fold: fold) }
        let (closed, woven) = (smoothstep(0.975, 1, fold), smoothstep(0.15, 0.85, fold))
        let count = Horizon.Fold.threads
        return (0..<count).map { thread in
            let ribbon = thread % ribbons.count
            let within = (Double(thread / ribbons.count) + 0.5) / Double(count / ribbons.count)
            let weave = HorizonSilk.Weave(thread, at: field.roll.weave)
            var path = Path()
            path.addLines(
                shares.indices.map { at in
                    let sample = ribbons[ribbon][at]
                    let flat = sample.top + (sample.bottom - sample.top) * within
                    let pinned = pow(max(1 - pow(abs(shares[at]), 5), 0), 0.8)
                    let silky = -field.free * weave.spread(at) * (pinned + (1 - pinned) * closed)
                    return bend.place(shares[at], flat + (silky - flat) * woven)
                })
            if closed > 0.4 { path.closeSubpath() }
            return path
        }
    }

    /// The closed ring's threads: the weave alone, on angles worked out once.
    private func closedPaths(_ bend: HorizonRoll.Bend) -> [Path] {
        let (turnSin, turnCos) = (sin(bend.turn), cos(bend.turn))
        return (0..<Horizon.Fold.threads).map { thread in
            let weave = HorizonSilk.Weave(thread, at: field.roll.weave)
            var path = Path()
            path.addLines(
                HorizonSilk.angles.indices.map { at in
                    let reach = bend.radius + field.free * weave.spread(at)
                    let round = HorizonSilk.angles[at]
                    let (x, up) = (reach * round.sin1, -reach * round.cos1)
                    return CGPoint(x: x * turnCos - up * turnSin, y: bend.drop + x * turnSin + up * turnCos)
                })
            path.closeSubpath()
            return path
        }
    }
}
