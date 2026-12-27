import SwiftUI

/// A suggestion, worded: what it is about, why now, and the one thing to do about it.
public struct Offer: Hashable, Sendable {
    /// What stands at the end of the drawing's line.
    public enum Mark: Hashable, Sendable {
        /// Who it is with, and how many more there are.
        case people([String], more: Int)
        /// A word in the kind's colour, after a dot.
        case news(String)
    }

    let art: OfferArt
    let lead: String
    let isPressing: Bool
    let title: String
    let detail: String?
    let mark: Mark?
    let action: String

    /// `lead`: when or where it is from, over the title; in the kind's colour when it `isPressing`.
    public init(
        art: OfferArt, lead: String, isPressing: Bool = false, title: String, detail: String? = nil,
        mark: Mark? = nil, action: String
    ) {
        self.art = art
        self.lead = lead
        self.isPressing = isPressing
        self.title = title
        self.detail = detail
        self.mark = mark
        self.action = action
    }
}

/// One suggestion as a card with its button: upright beside others, or a row where the page is narrow.
public struct OfferCard: View {
    private let offer: Offer
    private let perform: () -> Void
    @Environment(\.widthClass) private var widthClass

    public init(_ offer: Offer, perform: @escaping () -> Void) {
        self.offer = offer
        self.perform = perform
    }

    public var body: some View {
        ContentCard {
            if widthClass == .compact { row } else { upright }
        }
        .accessibilityElement(children: .contain)
    }

    private var upright: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            HStack(spacing: Spacing.small) {
                offer.art.view()
                Spacer(minLength: .zero)
                mark
            }
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                lead
                title.lineLimit(Layout.cardLines)
                if let detail = offer.detail {
                    Text(detail).font(Typography.callout).foregroundStyle(Palette.secondaryText).lineLimit(1)
                }
            }
            Spacer(minLength: .zero)
            button
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private var row: some View {
        HStack(spacing: Spacing.medium) {
            offer.art.view()
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                title.lineLimit(1)
                lead
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            button
        }
    }

    private var title: some View {
        Text(offer.title).font(Typography.section).foregroundStyle(Palette.primaryText)
    }

    private var lead: some View {
        Text(offer.lead)
            .font(offer.isPressing ? Typography.label : Typography.callout)
            .foregroundStyle(offer.isPressing ? offer.art.tint : Palette.secondaryText)
            .lineLimit(1)
    }

    private var button: some View { Button(offer.action, action: perform).action(.secondary) }

    @ViewBuilder private var mark: some View {
        switch offer.mark {
        case .people(let names, let more):
            NameBadges(names, limit: Layout.offerFaces, more: more, tint: offer.art.tint)
        case .news(let word):
            HStack(spacing: Spacing.xSmall) {
                StateDot(offer.art.tint, label: word).imageScale(.small)
                Text(word).font(Typography.badge).foregroundStyle(offer.art.tint).accessibilityHidden(true)
            }
        case nil: EmptyView()
        }
    }
}

/// A few suggestions together: side by side at one height, or one under the other where the page is narrow.
public struct OfferGroup<Content: View>: View {
    private let content: Content
    @Environment(\.widthClass) private var widthClass

    public init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    public var body: some View {
        let arrange =
            widthClass == .compact
            ? AnyLayout(VStackLayout(spacing: Spacing.small))
            : AnyLayout(HStackLayout(alignment: .top, spacing: Spacing.medium))
        arrange { content }.fixedSize(horizontal: false, vertical: true)
    }
}

#Preview("Offers", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    let offers = [
        Offer(
            art: .meeting(day: 28), lead: "In 12 min", isPressing: true, title: "Design review",
            detail: "Asha, Sam +2", mark: .people(["Asha Rao", "Sam Rivera"], more: 2), action: "Record"),
        Offer(
            art: .routine, lead: "Morning Plan", title: "Three meetings today, and two people are waiting on you",
            detail: "Today, 8:30 AM", mark: .news("New"), action: "Read"),
        Offer(
            art: .approval, lead: "Needs you", isPressing: true, title: "2 to approve", detail: "Follow-up emails",
            action: "Review"),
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
