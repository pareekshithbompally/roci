import SwiftUI

/// What an item page is headed by: its badge, name and one line, on colours that run to the window's edges.
public struct PageBanner: Equatable {
    public var title: String
    public var line: String?
    public var badge: NameBadge.Mark
    /// Who it is with, by name, at its end where there is room.
    public var faces: [String]

    public init(title: String, line: String? = nil, badge: NameBadge.Mark, faces: [String] = []) {
        self.title = title
        self.line = line
        self.badge = badge
        self.faces = faces
    }
}

/// How far a page has scrolled its banner away; what reads it draws alone, not the page.
@Observable @MainActor
final class BannerScroll {
    /// 0 with the page at its top, 1 once the banner is gone.
    private(set) var progress: CGFloat = 0
    /// The page's name is in the toolbar.
    private(set) var isTitleInToolbar = false

    /// The page now stands `offset` points down.
    func moved(to offset: CGFloat) {
        let now = min(max(offset / Layout.bannerTravel, 0), 1)
        if now != progress { progress = now }
        let isInToolbar = now > Banner.titleMoves
        if isInToolbar != isTitleInToolbar { isTitleInToolbar = isInToolbar }
    }
}

extension EnvironmentValues {
    /// The banner of the page around a column, which draws it at its top.
    @Entry var pageBanner: PageBanner?
    @Entry var bannerScroll: BannerScroll?
    /// What stands under the banner on every tab of a page (`pageNotices`).
    @Entry fileprivate var pageNotices: AnyView?
}

extension View {
    /// Notices of a whole page, whichever tab shows: under its banner; a live page keeps them in view.
    public func pageNotices(isShown: Bool, @ViewBuilder _ notices: () -> some View) -> some View {
        environment(\.pageNotices, isShown ? AnyView(notices()) : nil)
    }
}

/// The banner's colours, behind the page and its toolbar.
struct BannerGround: View {
    let scroll: BannerScroll

    var body: some View {
        MeshGradient(
            width: Banner.columns, height: Banner.rows, points: Banner.points, colors: Banner.colors,
            colorSpace: .perceptual
        )
        .mask { Banner.fade }
        .frame(height: Layout.bannerHeight)
        .opacity(1 - scroll.progress)
        .ignoresSafeArea(edges: [.top, .horizontal])
        .accessibilityHidden(true)
        .allowsHitTesting(false)
    }
}

/// The page's name in the toolbar, once its banner has scrolled away.
struct BannerToolbarTitle: View {
    let title: String
    let isShown: Bool
    /// The page is narrow: the actions beside it need the room.
    let isShort: Bool

    var body: some View {
        Text(title)
            .font(Typography.section)
            .foregroundStyle(Palette.primaryText)
            .lineLimit(1)
            .frame(maxWidth: isShort ? Layout.bannerToolbarTitleShort : Layout.bannerToolbarTitle)
            .padding(.trailing, Spacing.small)
            .opacity(isShown ? 1 : 0)
            .motion(Motion.quick, value: isShown)
            .accessibilityHidden(!isShown)
    }
}

/// The top of every page's column: its banner's words, then its notices; nothing on a page with neither.
struct PageHead: View {
    /// Its notices stay in view as the page scrolls: a live page, read from its end.
    var holdsNotices = false
    @Environment(\.pageBanner) private var banner
    @Environment(\.bannerScroll) private var scroll
    @Environment(\.pageNotices) private var notices

    var body: some View {
        VStack(alignment: .leading, spacing: .zero) {
            if let banner, let scroll {
                BannerHeader(banner: banner, scroll: scroll)
                    .padding(.top, Spacing.small)
                    .padding(.bottom, Layout.sectionGap)
            }
            if let notices {
                notices
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Palette.page, in: .rect(cornerRadius: Radius.card))
                    .visualEffect { [holdsNotices] content, proxy in
                        guard holdsNotices else { return content.offset(y: .zero) }
                        let top = proxy.frame(in: .scrollView(axis: .vertical)).minY
                        return content.offset(y: max(Layout.scrollFade - top, .zero))
                    }
                    .padding(.bottom, Layout.sectionGap)
                    .transition(.opacity)
            }
        }
        .motion(Motion.standard, value: notices == nil)
    }
}

private struct BannerHeader: View {
    let banner: PageBanner
    let scroll: BannerScroll
    @Environment(\.widthClass) private var widthClass
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        HStack(spacing: Spacing.large) {
            NameBadge(banner.badge, size: .banner, isOnBanner: true)
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                Text(banner.title)
                    .font(Typography.title1)
                    .foregroundStyle(Palette.primaryText)
                    .lineLimit(Layout.cardLines)
                    .accessibilityAddTraits(.isHeader)
                if let line = banner.line {
                    Text(line).font(Typography.body).foregroundStyle(Palette.bannerText).lineLimit(Layout.cardLines)
                }
            }
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
            if widthClass == .regular, !banner.faces.isEmpty { faces }
        }
        .opacity(max(1 - scroll.progress * Banner.headerPace, 0))
        .offset(y: reduceMotion ? .zero : scroll.progress * Spacing.large)
    }

    private var faces: some View {
        HStack(spacing: Spacing.xSmall) {
            ForEach(Array(banner.faces.prefix(Layout.bannerFaces).enumerated()), id: \.offset) { _, name in
                NameBadge(.person(name), size: .row, isOnBanner: true).help(name)
            }
            if banner.faces.count > Layout.bannerFaces {
                Text(verbatim: "+\(banner.faces.count - Layout.bannerFaces)")
                    .font(Typography.figure)
                    .foregroundStyle(Palette.bannerText)
            }
        }
        .accessibilityElement()
        .accessibilityLabel(banner.faces.formatted(.list(type: .and)))
    }
}

/// A page with nothing to scroll: its banner and notices at the top, its note centred in the rest.
public struct StillPage<Content: View>: View {
    private let width: CGFloat
    private let content: Content
    @Environment(\.bannerScroll) private var scroll

    public init(width: PageWidth = .reading, @ViewBuilder content: () -> Content) {
        self.width = width.column
        self.content = content()
    }

    public var body: some View {
        VStack(spacing: .zero) {
            PageHead().pageColumn(width, alignment: .leading)
            content.frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .onAppear { scroll?.moved(to: .zero) }
    }
}

#Preview("Page banner", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let banner = PageBanner(
        title: "Ade Okafor", line: "Works at Northbank · last met 21 Dec · 5 meetings", badge: .person("Ade Okafor"),
        faces: ["Sam Rivera", "Asha Rao"])
    NavigationStack {
        Page(title: "Ade Okafor") {
            DestinationPage(width: .wide) {
                PageSection("Meetings", count: Layout.placeholderTiles) {
                    ForEach(0..<Layout.placeholderTiles, id: \.self) {
                        ItemRow("Weekly standup \($0)", systemImage: "waveform", when: "21 Dec")
                    }
                }
            }
            .pageSurface(PageSurface(banner: banner)) { _ in }
        }
    }
}
