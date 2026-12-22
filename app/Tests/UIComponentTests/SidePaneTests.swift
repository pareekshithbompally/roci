import Foundation
import Testing

@testable import UI

@MainActor
struct SidePaneTests {
    /// Every pane is one width for its window; only an artifact has a range, up to three quarters less the sidebar.
    @Test(
        arguments: [(900, 320, 675), (1200, 400, 900), (1440, 480, 1080), (2560, 480, 1920)]
            as [(CGFloat, CGFloat, CGFloat)])
    func aWindowGivesThePaneItsWidth(window: CGFloat, fixed: CGFloat, widest: CGFloat) {
        let pane = PaneWidth(window: window)
        #expect(pane.min == fixed && pane.ideal == fixed && pane.max == fixed)
        let artifact = PaneWidth(window: window, sidebar: 0, dragged: nil)
        #expect(artifact.ideal == fixed && artifact.max == widest)
        #expect(PaneWidth(window: window, sidebar: 260, dragged: 5000).ideal == widest - 260)
    }

    /// Where an artifact was dragged is kept after a relaunch; a smaller window only holds it, and no other pane sets it.
    @Test func anArtifactsDraggedWidthIsRemembered() throws {
        let suite = "SidePaneTests.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let pane = SidePane(defaults: defaults)
        pane.windowResized(to: 1440)
        pane.offer([.ask, .artifacts])
        pane.show(.artifacts)
        pane.resized(to: 900)
        pane.show(.ask)
        pane.resized(to: 400)
        #expect(pane.width.max == 480)
        let relaunched = SidePane(defaults: defaults)
        relaunched.windowResized(to: 1000)
        relaunched.offer([.artifacts])
        relaunched.show(.artifacts)
        #expect(relaunched.width.ideal == 750)
        relaunched.resized(to: 750)
        relaunched.windowResized(to: 1440)
        #expect(relaunched.width.ideal == 900)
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
