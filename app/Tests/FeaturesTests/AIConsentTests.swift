import Client
import Foundation
import Testing

@testable import Features

@MainActor struct AIConsentTests {
    private let store = UserDefaults(suiteName: "AIConsentTests.\(UUID().uuidString)") ?? .standard

    private func client(_ groups: [ModelChoiceGroup]) -> MockClient {
        let client = MockClient()
        client.update { $0.modelChoices[.chat] = ModelChoices(groups: groups) }
        return client
    }

    private func group(_ id: String, kind: ProviderKind?) -> ModelChoiceGroup {
        ModelChoiceGroup(
            provider: id, title: id.capitalized, kind: kind,
            choices: [ModelChoice(value: id, provider: id, modelId: id, label: id, ready: true)])
    }

    /// Asked once: a yes holds after a restart, and only a company new since is asked about, by itself.
    @Test func onlyANewCompanyIsAskedAbout() async {
        let first = AIConsent(computer: "mac", store: store)
        await first.refresh(from: client([group("openai", kind: .cloud), group("on-device", kind: .onDevice)]))
        #expect(first.isAsking && first.names == ["Openai"] && !first.maySend())
        first.answer(true)
        #expect(first.maySend() && !first.isAsking)

        let later = AIConsent(computer: "mac", store: store)
        #expect(later.maySend())
        await later.refresh(from: client([group("openai", kind: .cloud), group("groq", kind: .cloud)]))
        #expect(later.isAsking && later.names == ["Groq"] && !later.maySend())
        #expect(!AIConsent(computer: "other", store: store).isGiven)
    }

    /// Not answered is no, after a restart too: it isn't asked again by itself, but sending asks.
    @Test func noHoldsUntilSomethingIsSent() async {
        let consent = AIConsent(computer: "mac", store: store)
        let mac = client([group("openai", kind: .cloud)])
        await consent.refresh(from: mac)
        #expect(!AIConsent(computer: "mac", store: store).isGiven)
        consent.isAsking = false
        await consent.refresh(from: mac)
        #expect(!consent.isAsking)
        #expect(!consent.maySend() && consent.isAsking)
        AIConsent.forget(computer: "mac", in: store)
        #expect(!AIConsent(computer: "mac", store: store).isGiven)
    }

    /// Asked before the Mac has said which it uses, no stays no, and a yes still names a company once it is known.
    @Test func anEarlyAnswerAllowsNothingUnnamed() async {
        let consent = AIConsent(computer: "mac", store: store)
        #expect(!consent.maySend() && consent.names == nil)
        consent.answer(false)
        #expect(!consent.isGiven)
        consent.answer(true)
        await consent.refresh(from: client([group("openai", kind: .cloud)]))
        #expect(consent.isAsking && consent.names == ["Openai"] && !consent.isGiven)
    }

    /// A Mac with only its own models never asks; an older one, which can't say, asks without names.
    @Test func ownModelsAreNotAskedAbout() async {
        let own = AIConsent(computer: "own", store: store)
        await own.refresh(from: client([group("on-device", kind: .onDevice), group("local:1", kind: .server)]))
        #expect(!own.isAsking && own.maySend())
        let old = AIConsent(computer: "old", store: store)
        await old.refresh(from: client([group("openai", kind: nil)]))
        #expect(old.isAsking && old.names == nil)
    }
}
