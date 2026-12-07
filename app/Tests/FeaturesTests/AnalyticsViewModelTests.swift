import Client
import Foundation
import Testing

@testable import Features

@MainActor @Suite struct AnalyticsViewModelTests {
    /// Stepping never goes past the current period, and a new period starts at its current one.
    @Test func steppingStaysWithinThePeriods() async {
        let model = AnalyticsViewModel(client: MockClient.demo())
        await model.load()
        await model.step(back: false)
        #expect(model.offset == 0 && !model.canStepForward)
        await model.step(back: true)
        await model.step(back: true)
        #expect(model.offset == 2 && model.canStepForward)
        await model.setPeriod(.month)
        #expect(model.offset == 0)
    }
}
