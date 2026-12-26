import CoreImage.CIFilterBuiltins
import SwiftUI

/// A link as a QR code: black on white in light and dark, as cameras read it best.
public struct QRCode: View {
    private let label: String
    private let image: CGImage?

    public init(_ link: String, label: String) {
        self.label = label
        image = Self.draw(link)
    }

    public var body: some View {
        if let image {
            Image(decorative: image, scale: 1)
                .interpolation(.none)
                .resizable()
                .scaledToFit()
                .padding(Spacing.medium)
                .frame(width: Layout.qrCodeSide, height: Layout.qrCodeSide)
                .background(.white, in: .rect(cornerRadius: Radius.card))
                .accessibilityElement()
                .accessibilityLabel(label)
                .accessibilityAddTraits(.isImage)
        }
    }

    private static func draw(_ link: String) -> CGImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(link.utf8)
        guard let output = filter.outputImage else { return nil }
        return CIContext().createCGImage(output, from: output.extent)
    }
}

#Preview("QR code") {
    QRCode("app://pair?invite=sample", label: "Pairing code")
        .padding(Spacing.large)
        .background(Palette.page)
}
