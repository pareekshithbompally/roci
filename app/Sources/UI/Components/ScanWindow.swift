#if os(iOS)
    import SwiftUI

    /// The camera in a sheet: a rounded window, with corners where the code goes while it is `isReading`.
    public struct ScanWindow<Content: View>: View {
        private let isReading: Bool
        private let content: Content

        /// `content`: the camera while it reads, then what came of it.
        public init(isReading: Bool, @ViewBuilder content: () -> Content) {
            self.isReading = isReading
            self.content = content()
        }

        public var body: some View {
            content
                .frame(maxWidth: .infinity, minHeight: Layout.scanWindow)
                .background(Palette.raised)
                .overlay {
                    if isReading {
                        ViewfinderCorners()
                            .stroke(
                                Palette.onAccent, style: StrokeStyle(lineWidth: Layout.viewfinderLine, lineCap: .round)
                            )
                            .frame(width: Layout.qrCodeSide, height: Layout.qrCodeSide)
                            .allowsHitTesting(false)
                            .accessibilityHidden(true)
                    }
                }
                .clipShape(.rect(cornerRadius: Radius.composer))
                .haptic(Haptic.caught, trigger: isReading) { was, now in was && !now }
        }
    }

    /// The four corners of a square, open between them.
    private struct ViewfinderCorners: Shape {
        func path(in rect: CGRect) -> Path {
            Path { path in
                for x in [rect.minX, rect.maxX] {
                    for y in [rect.minY, rect.maxY] {
                        let across = x + (x == rect.minX ? Control.touch : -Control.touch)
                        let down = y + (y == rect.minY ? Control.touch : -Control.touch)
                        path.move(to: CGPoint(x: x, y: down))
                        path.addArc(
                            tangent1End: CGPoint(x: x, y: y), tangent2End: CGPoint(x: across, y: y),
                            radius: Radius.composer)
                        path.addLine(to: CGPoint(x: across, y: y))
                    }
                }
            }
        }
    }

    #Preview("Scan window") {
        VStack(spacing: Spacing.large) {
            ScanWindow(isReading: true) { Rectangle() }
            ScanWindow(isReading: false) { ProgressView("Pairing…") }
        }
        .padding(Spacing.large)
    }
#endif
