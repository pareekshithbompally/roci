import SwiftUI

/// A file by its type, as the old app drew it: a page with a folded corner and a coloured band naming the type (PDF,
/// MD, CSV…), from `FileType` and the `file*` Palette roles. Rows use `small`, a document's header `medium`.
public struct FileTypeIcon: View {
    private let name: String
    private let size: FileType.Size

    /// `name`: the file's name; its extension picks the band.
    public init(name: String, size: FileType.Size = .small) {
        self.name = name
        self.size = size
    }

    public var body: some View {
        let type = FileType.of(name: name)
        Canvas { context, area in
            let space = FileType.canvas
            let scale = min(area.width / space.width, area.height / space.height)
            context.translateBy(x: (area.width - space.width * scale) / 2, y: (area.height - space.height * scale) / 2)
            context.scaleBy(x: scale, y: scale)
            let stroke = StrokeStyle(lineWidth: FileType.line)
            context.fill(Self.page, with: .color(Palette.fileSheet))
            context.stroke(Self.page, with: .color(Palette.fileEdge), style: stroke)
            context.fill(Self.fold, with: .color(Palette.fileFold))
            context.stroke(Self.fold, with: .color(Palette.fileEdge), style: stroke)
            let band = CGRect(
                origin: CGPoint(x: .zero, y: FileType.bandTop),
                size: CGSize(width: space.width, height: FileType.bandHeight))
            context.fill(Path(roundedRect: band, cornerRadius: FileType.pageCorner), with: .color(type.tone.color))
            if !type.label.isEmpty {
                let label = Text(type.label).font(FileType.labelFont(type.label)).foregroundStyle(Palette.fileSheet)
                context.draw(label, at: FileType.labelCentre, anchor: .center)
            }
        }
        .frame(width: size.frame.width, height: size.frame.height)
        .accessibilityHidden(true)
    }

    /// The page: square corners but for the folded top right, rounded at the bottom.
    private static let page: Path = {
        let edge = FileType.edgeInset
        let corner = FileType.pageCorner
        let right = FileType.canvas.width - edge
        let bottom = FileType.canvas.height - edge
        let left = FileType.inset
        var path = Path()
        path.move(to: point(left + corner, edge))
        path.addLine(to: point(FileType.foldStart, edge))
        path.addLine(to: point(right, FileType.foldDepth))
        path.addLine(to: point(right, bottom - corner))
        path.addQuadCurve(to: point(right - corner, bottom), control: point(right, bottom))
        path.addLine(to: point(left + corner, bottom))
        path.addQuadCurve(to: point(left, bottom - corner), control: point(left, bottom))
        path.addLine(to: point(left, edge + corner))
        path.addQuadCurve(to: point(left + corner, edge), control: point(left, edge))
        path.closeSubpath()
        return path
    }()

    /// The folded corner.
    private static let fold: Path = {
        let edge = FileType.edgeInset
        let corner = FileType.pageCorner
        let right = FileType.canvas.width - edge
        var path = Path()
        path.move(to: point(FileType.foldStart, edge))
        path.addLine(to: point(FileType.foldStart, FileType.foldDepth - corner))
        path.addQuadCurve(
            to: point(FileType.foldStart + corner, FileType.foldDepth),
            control: point(FileType.foldStart, FileType.foldDepth))
        path.addLine(to: point(right, FileType.foldDepth))
        path.closeSubpath()
        return path
    }()

    private static func point(_ across: CGFloat, _ down: CGFloat) -> CGPoint { CGPoint(x: across, y: down) }
}

#Preview("File type icons") {
    VStack(alignment: .leading, spacing: Spacing.medium) {
        HStack(spacing: Spacing.medium) {
            ForEach(
                ["Q3 plan.pdf", "notes.md", "readme.txt", "pricing.csv", "data.json", "deck.pptx", "README"], id: \.self
            ) {
                FileTypeIcon(name: $0)
            }
        }
        HStack(spacing: Spacing.medium) {
            FileTypeIcon(name: "Q3 plan.pdf", size: .medium)
            FileTypeIcon(name: "pricing.csv", size: .large)
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
