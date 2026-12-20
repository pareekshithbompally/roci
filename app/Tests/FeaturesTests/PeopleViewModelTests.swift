import Client
import Foundation
import Testing

@testable import Features

@MainActor @Suite struct PeopleViewModelTests {
    /// A person opens over the page they were clicked on, read before it shows, and Back returns there.
    @Test func aPersonOpensOverThePageAndBackReturns() async {
        let model = ShellViewModel(client: MockClient.demo(), appName: "App")
        model.open(.agenda(.people))
        let sam = Destination.entity(id: "entity-sam")
        model.open(sam)
        for _ in 0..<200 where model.page != sam { try? await Task.sleep(for: .milliseconds(5)) }
        #expect(model.shownEntity?.title == "Sam Rivera")
        #expect(model.destination?.section == .agenda(.people))
        // One person opened from another: Back goes through each.
        model.open(.entity(id: "entity-launch"))
        for _ in 0..<200 where model.page == sam { try? await Task.sleep(for: .milliseconds(5)) }
        #expect(model.pagePath == [.agenda(.people), sam, .entity(id: "entity-launch")])
        model.closePage()
        #expect(model.pagePath == [.agenda(.people), sam])
        model.closePage()
        #expect(model.pagePath == [.agenda(.people)])
    }

    /// A kind keeps the meetings linked to it and drops the rest, with no link left hanging.
    @Test func theGraphShowsOneKindWithItsMeetings() async {
        let model = PeopleViewModel(client: MockClient.demo())
        model.display = .graph
        await model.reload()
        model.show = .organization
        let drawn = Set(model.nodes.map(\.id))
        #expect(drawn == ["entity-crestline", "meeting-standup"])
        #expect(model.links.allSatisfy { drawn.contains($0.source) && drawn.contains($0.target) })
    }
}
