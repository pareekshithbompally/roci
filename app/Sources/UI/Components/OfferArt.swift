import SwiftUI

/// What a suggestion is about: its drawing (copper, one part in the kind's own colour) and that colour.
public enum OfferArt: Hashable, Sendable {
    /// A calendar page with the day of the month on it; blank with none.
    case meeting(day: Int?)
    case routine, approval, todo, recording

    var tint: Color {
        switch self {
        case .meeting: Palette.offerMeeting
        case .routine: Palette.offerRoutine
        case .approval: Palette.offerApproval
        case .todo: Palette.offerTodo
        case .recording: Palette.offerRecording
        }
    }

    private var image: Image {
        switch self {
        case .meeting: Art.start("meeting")
        case .routine: Art.start("routine")
        case .approval: Art.start("approval")
        case .todo: Art.start("todo")
        case .recording: Art.start("recording")
        }
    }

    @MainActor func view(size: CGFloat = IconSize.offer) -> some View {
        Glyph.art(image).view(style: .tile, tint: .clear, size: size)
            .overlay {
                if case .meeting(let day?) = self {
                    Text(day, format: .number)
                        .font(.system(size: size * Self.dayShare, weight: Typography.strongWeight))
                        .foregroundStyle(Palette.onAccent)
                        .offset(y: size * Self.dayDrop)
                }
            }
            .accessibilityHidden(true)
    }

    /// The day's size, and how far under the drawing's middle its calendar page is centred.
    private static let dayShare: CGFloat = 0.25
    private static let dayDrop: CGFloat = 0.093
}

#Preview("Offer art", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    HStack(spacing: Spacing.large) {
        ForEach([OfferArt.meeting(day: 28), .routine, .approval, .todo, .recording], id: \.self) { $0.view() }
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
