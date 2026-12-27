import SwiftUI

/// A suggestion, worded: what it is about, the one thing to do about it, and why now.
public struct Offer: Hashable, Sendable {
    let art: OfferArt
    let title: String
    let action: String
    let fact: String

    /// `fact`: when it is, or where it is from.
    public init(art: OfferArt, title: String, action: String, fact: String) {
        self.art = art
        self.title = title
        self.action = action
        self.fact = fact
    }
}

/// One suggestion as a slim card, all of it a button: its drawing, its title, and under it what a click does.
public struct OfferCard: View {
    private let offer: Offer
    private let perform: () -> Void

    public init(_ offer: Offer, perform: @escaping () -> Void) {
        self.offer = offer
        self.perform = perform
    }

    public var body: some View {
        ContentCard(onOpen: perform) {
            HStack(spacing: Spacing.snug) {
                offer.art.view()
                VStack(alignment: .leading, spacing: Spacing.hairline) {
                    Text(offer.title).font(Typography.section).foregroundStyle(Palette.primaryText)
                    HStack(spacing: Spacing.compact) {
                        Text(offer.action)
                            .font(Typography.label)
                            .foregroundStyle(offer.art.tint)
                            .layoutPriority(1)
                        Text(offer.fact).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                    }
                }
                .lineLimit(1)
            }
        }
        .help(offer.title)
    }
}

/// A few suggestions together: side by side, or one under the other where the page is narrow.
public struct OfferGroup<Content: View>: View {
    private let content: Content
    @Environment(\.widthClass) private var widthClass

    public init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    public var body: some View {
        let arrange =
            widthClass == .compact
            ? AnyLayout(VStackLayout(spacing: Spacing.small)) : AnyLayout(HStackLayout(spacing: Spacing.small))
        arrange { content }
    }
}

#Preview("Offers", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    let offers = [
        Offer(art: .meeting(day: 28), title: "Design review", action: "Record", fact: "In 12 min"),
        Offer(
            art: .routine, title: "Three meetings today, and two people are waiting on you", action: "Read",
            fact: "Morning Plan"),
        Offer(art: .approval, title: "2 to approve", action: "Review", fact: "Follow-up emails"),
    ]
    VStack(spacing: Layout.sectionGap) {
        ForEach([WidthClass.regular, .compact], id: \.self) { width in
            OfferGroup {
                ForEach(offers, id: \.self) { OfferCard($0) {} }
            }
            .environment(\.widthClass, width)
        }
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
