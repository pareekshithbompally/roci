import Client
import Foundation
import Testing

@testable import Features
@testable import UI

@MainActor @Suite struct ReferencePickerTests {
    private let picker = ReferencePickerViewModel(client: MockClient.demo())

    private func type(_ text: String) async {
        picker.word = TypedWord.find(in: text, caret: (text as NSString).length)
        await settle()
    }

    private func settle() async {
        while picker.isReading { await Task.yield() }
    }

    @Test func browsingOpensAGroupAndGoesBack() async {
        await type("Look at @")
        #expect(picker.isShown)
        let browse = picker.groups.last
        #expect(browse?.items.count == 6)
        picker.selection = ReferenceOption.open(.meetings).id
        #expect(picker.take(.right))
        await settle()
        #expect(picker.shownGroup == .meetings && picker.canGoBack)
        #expect(picker.take(.left))
        await settle()
        #expect(picker.shownGroup == nil)
    }

    /// The word typed is replaced where it stands, by the best match.
    @Test func returnTakesTheBestMatchOfWhatIsTyped() async {
        var taken: ReferencePickerViewModel.Outcome?
        picker.onOutcome = { taken = $0 }
        // Return before the rows are in waits for them.
        picker.word = TypedWord.find(in: "Read @weekly st", caret: 15)
        picker.accept { Issue.record("sent instead") }
        await settle()
        guard case .insert(let token, let range)? = taken else {
            Issue.record("nothing taken")
            return
        }
        #expect(token.title == "Weekly standup" && range == NSRange(location: 5, length: 10))
    }

    /// Words after an "@" that name nothing are only words: it closes at the space, and Return sends.
    @Test func wordsThatNameNothingAreJustWords() async {
        await type("mail @zzz")
        #expect(picker.isShown && picker.phase == .noMatch)
        await type("mail @zzz about it")
        #expect(!picker.isShown)
        var sent = false
        picker.accept { sent = true }
        #expect(sent)
        await type("mail @")
        #expect(picker.isShown)
    }

    @Test func escapeClosesItForThatWordOnly() async {
        await type("Read @week")
        #expect(picker.take(.cancel))
        await type("Read @weekl")
        #expect(!picker.isShown)
        await type("Read @week and @week")
        #expect(picker.isShown)
    }

    /// Esc undoes one step at a time, and a click back in the word starts it again.
    @Test func escapeLeavesAGroupBeforeItCloses() async {
        await type("Look at @")
        picker.choose(.open(.meetings))
        await settle()
        #expect(picker.take(.cancel))
        await settle()
        #expect(picker.isShown && picker.shownGroup == nil)
        #expect(picker.take(.cancel) && !picker.isShown)
        #expect(!picker.take(.cancel))
        picker.reopen()
        await settle()
        #expect(picker.isShown)
    }

    @Test func aSlashOffersSkillsAlone() async {
        await type("/")
        #expect(picker.shownGroup == .skills && !picker.canGoBack)
    }

    /// A failed read says so: it never reads as nothing found.
    @Test func aFailureIsNotAnEmptyAnswer() async {
        let client = MockClient.demo()
        let picker = ReferencePickerViewModel(client: client)
        client.update { $0.failures["findReferences"] = ClientError(code: .internal, detail: "Disk") }
        picker.word = TypedWord.find(in: "@atl", caret: 4)
        while picker.isReading { await Task.yield() }
        #expect(picker.phase.stage == .content && picker.groups.flatMap(\.items).isEmpty)
        #expect(picker.isShown)
        picker.retry()
        while picker.isReading { await Task.yield() }
        #expect(picker.phase != .firstLoad)
    }
}
