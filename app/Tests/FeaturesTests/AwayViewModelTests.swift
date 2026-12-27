import Client
import Synchronization
import Testing

@testable import Features

@MainActor struct AwayViewModelTests {
    /// Answers each try with the next of `answers`, and counts them.
    private final class Link: ComputerLink {
        private let answers: Mutex<[Bool]>
        init(_ answers: [Bool]) { self.answers = Mutex(answers) }
        var left: Int { answers.withLock { $0.count } }
        func connectionStates() -> AsyncStream<ConnectionState> { AsyncStream { $0.finish() } }
        func wake() {}
        func isConnectedAway() -> Bool { false }
        func checkAway() async -> Bool { answers.withLock { $0.removeFirst() } }
    }

    private let ready = AwayViewModel.Facts(isOnComputer: true, isOnPhone: true, isConnected: true)

    private func settle(_ model: AwayViewModel) async {
        while model.standing == .checking { await Task.yield() }
    }

    /// It never says it works before the Mac was really reached, tries again what failed when asked, and leaves alone what works.
    @Test func itWorksOnlyOnceReached() async {
        let link = Link([false, true])
        let model = AwayViewModel(link: link)
        model.follow(.init(isOnComputer: true, isConnected: true))
        #expect(model.standing == .notSetUp)
        model.follow(ready)
        #expect(model.standing == .checking)
        await settle(model)
        #expect(model.standing == .failed)
        model.follow(ready)
        #expect(model.standing == .failed, "the Mac's own events don't start another try")
        model.retry()
        await settle(model)
        #expect(model.standing == .works)
        model.retry()
        model.follow(ready)
        #expect(model.standing == .works)
        #expect(link.left == 0)
    }

    /// What was found is forgotten with what it was found on; being connected that way needs no try.
    @Test func itFollowsWhatChanges() async {
        let model = AwayViewModel(link: Link([true]))
        model.follow(ready)
        await settle(model)
        var facts = ready
        facts.isConnected = false
        model.follow(facts)
        #expect(model.standing == .unknown)
        facts.isOnPhone = false
        model.follow(facts)
        #expect(model.standing == .notSetUp)
        #expect(model.mayWork == false)
        model.follow(.init(isOnComputer: true, isOnPhone: true, isConnected: true, isInUse: true))
        #expect(model.standing == .inUse)
    }
}
