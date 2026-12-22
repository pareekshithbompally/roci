import Foundation
import Testing

@testable import UI

@MainActor
struct SidePaneTests {
    /// A dragged width is every pane's from then on, after a relaunch too, and never wider than the screen has room for.
    @Test func aDraggedWidthIsRemembered() throws {
        let suite = "SidePaneTests.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let pane = SidePane(defaults: defaults, screenWidth: { 3000 })
        #expect(pane.width == Layout.paneWidth)
        pane.offer([.ask, .artifacts])
        pane.show(.ask)
        pane.resized(to: 480)
        pane.show(nil)
        pane.show(.artifacts)
        #expect(pane.width == 480)
        #expect(SidePane(defaults: defaults, screenWidth: { 3000 }).width == 480)
        pane.resized(to: 600)
        pane.pageChanged()
        pane.offer([.artifacts])
        #expect(pane.width == 600)
        pane.resized(to: 900)
        #expect(SidePane(defaults: defaults, screenWidth: { 3000 }).width == 900)
        let small = SidePane(defaults: defaults, screenWidth: { 1440 })
        #expect(small.width == 1440 - Layout.sidebarMax - Layout.pageMinWidth)
    }

    /// Dragged open from the window's edge, the page's pane shows; a page with none refuses, so no empty pane stays.
    @Test func aDragFromTheEdgeOpensOnlyWhatThePageOffers() {
        let pane = SidePane(defaults: UserDefaults())
        pane.systemSet(isOpen: true)
        #expect(!pane.isShowing && pane.refusals == 1)
        pane.offer([.ask, .form])
        pane.show(.form)
        pane.systemSet(isOpen: true)
        #expect(pane.shown == .form)
        pane.systemSet(isOpen: false)
        pane.systemSet(isOpen: true)
        #expect(pane.shown == .ask)
    }

    /// The pane keeps what it held until it has slid shut, then lets it go.
    @Test func itsContentStaysUntilItIsShut() {
        let pane = SidePane(defaults: UserDefaults())
        pane.offer([.artifacts])
        pane.show(.artifacts)
        pane.show(nil)
        #expect(pane.drawn == .artifacts)
        pane.slidShut()
        #expect(pane.drawn == nil)
    }
}
