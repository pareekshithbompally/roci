import SwiftUI

/// The line while it rolls up, and the plain ring it becomes.
extension HorizonPainter {
    func drawRolled() {
        let fold = field.roll.fold
        let bend = field.roll.bend(half: max(half, 1), free: field.free)
        let closed = smoothstep(0.10, 0.62, fold)
        if closed < 1 { drawBentLine(bend, fold: fold, strength: 1 - closed) }
        if closed > 0 { drawRing(bend, strength: closed) }
    }

    /// The bent line's points, as shares (-1…1) of the way along it.
    private var shares: [Double] {
        let count = Horizon.Fold.samples
        return (0...count).map { -1 + 2 * Double($0) / Double(count) }
    }

    /// The bend itself, as one path.
    private func arc(_ bend: HorizonRoll.Bend) -> Path {
        var path = Path()
        path.addLines(shares.map { bend.place($0, 0) })
        return path
    }

    /// The ribbons and the line, bent: one shape each, settling flat as the ring takes over.
    private func drawBentLine(_ bend: HorizonRoll.Bend, fold: Double, strength: Double) {
        var context = context
        context.blendMode = look.blend
        let swing = 1 - smoothstep(0.1, 0.8, fold)
        for (i, warm) in [colors.low, colors.mid, colors.high].enumerated() {
            var top = [CGPoint](), bottom = [CGPoint]()
            var sample = HorizonField.Sample()
            var peak = 0.0
            for share in shares {
                field.ribbon(i, at: (share + 1) / 2, half: half, into: &sample)
                top.append(bend.place(share, sample.top * swing))
                bottom.append(bend.place(share, sample.bottom * swing))
                peak = max(peak, sample.level)
            }
            var body = Path()
            body.addLines(top + bottom.reversed())
            body.closeSubpath()
            let alpha = (look.ribbonFloor + look.ribbonGain * min(peak * Horizon.Paint.bodyPeakGain, 1)) * strength
            context.fill(body, with: along({ tint(warm, colors.work, at: x($0)) }) { edge($0) * alpha })
        }
        context.stroke(
            arc(bend),
            with: along({ tint(colors.line, colors.workCore, at: x($0)) }) { edge($0) * look.lineAlpha * strength },
            lineWidth: Horizon.Paint.lineWidth)
    }

    /// One plain line round the ring, a little lighter on one side so its turning shows.
    private func drawRing(_ bend: HorizonRoll.Bend, strength: Double) {
        let count = Horizon.Paint.gradientStops
        let stops = (0...count).map { step in
            let share = -1 + 2 * Double(step) / Double(count)
            let lit = 0.5 + 0.5 * cos(.pi * share)
            var color = tint(colors.line, colors.work, at: share * half)
            color.opacity = Float((Horizon.Fold.ringRest + (1 - Horizon.Fold.ringRest) * lit) * strength)
            return Gradient.Stop(color: Color(color), location: clamp((share * bend.sweep + .pi) / .tau, 0, 1))
        }
        context.stroke(
            arc(bend),
            with: .conicGradient(
                Gradient(stops: stops), center: CGPoint(x: .zero, y: bend.drop),
                angle: .radians(bend.turn - 1.5 * .pi)),
            style: StrokeStyle(lineWidth: Horizon.Fold.ringWidth, lineCap: .round, lineJoin: .round))
    }
}
