import Foundation
import Testing

@testable import UI

@MainActor
struct SidePaneTests {
    /// Every pane opens at one width for its window and drags; the page beside it keeps its room.
    @Test(
        arguments: [(900, 320, 332, 675), (1200, 400, 632, 900), (1440, 480, 872, 1080), (2560, 480, 1992, 1920)]
            as [(CGFloat, CGFloat, CGFloat, CGFloat)])
    func aWindowGivesThePaneItsRange(window: CGFloat, first: CGFloat, widest: CGFloat, artifact: CGFloat) {
        for (pane, most) in [(SurfacePane.ask, widest), (.form, widest), (.artifacts, artifact)] {
            let width = PaneWidth(pane, window: window, sidebar: 0, dragged: nil)
            #expect(width.min == 320 && width.ideal == first && width.max == most)
        }
        #expect(PaneWidth(.artifacts, window: window, sidebar: 260, dragged: 5000).ideal == max(artifact - 260, first))
    }

    /// Where a pane was dragged is kept after a relaunch, Ask's and a form's as one; a smaller window only holds it.
    @Test func theDraggedWidthIsRemembered() throws {
        let suite = "SidePaneTests.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let pane = SidePane(defaults: defaults)
        pane.windowResized(to: 1440)
        pane.offer([.artifacts])
        pane.show(.artifacts)
        pane.resized(to: 900)
        pane.offer([.ask, .form])
        pane.show(.ask)
        pane.resized(to: 700)
        // Dragged back to the width it opened at.
        pane.resized(to: 480)
        pane.windowResized(to: 1440)
        #expect(pane.width.ideal == 480)
        pane.resized(to: 700)
        let relaunched = SidePane(defaults: defaults)
        relaunched.windowResized(to: 1200)
        relaunched.offer([.form])
        relaunched.show(.form)
        #expect(relaunched.width.ideal == 632)
        relaunched.resized(to: 632)
        relaunched.windowResized(to: 1440)
        #expect(relaunched.width.ideal == 700)
        relaunched.offer([.artifacts])
        relaunched.show(.artifacts)
        #expect(relaunched.width.ideal == 900)
    }

    /// A pane never dragged and squeezed by a smaller window opens at its usual width again.
    @Test func aSmallerWindowIsNotADrag() throws {
        let suite = "SidePaneTests.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let pane = SidePane(defaults: defaults)
        pane.windowResized(to: 1440)
        pane.offer([.ask])
        pane.show(.ask)
        pane.resized(to: 480)
        pane.windowResized(to: 900)
        pane.resized(to: 332)
        pane.windowResized(to: 1440)
        #expect(pane.width.ideal == 480)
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
