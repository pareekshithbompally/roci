import Client
import Foundation
import Observation
import SwiftUI
import UI

/// Asks which person the user is, with Rust's guess; answered here, on their page or in Settings, or put off, it is gone.
@Observable @MainActor
public final class SelfQuestionModel {
    let client: any BackendClient
    /// Nil once they said, or while there is no one to choose from.
    private(set) var question: SelfQuestion?
    private(set) var failure: String?
    /// They said it isn't the one guessed: asked without a guess.
    private var isGuessWrong = false
    private let defaults: UserDefaults
    private static let putOffKey = "people.selfQuestionPutOff"

    public init(client: any BackendClient, defaults: UserDefaults = .standard) {
        self.client = client
        self.defaults = defaults
    }

    /// Kept current from launch.
    func follow() async {
        let changes = client.changes(\.changesEntities)
        await reload()
        for await _ in changes {
            await reload()
            try? await Task.sleep(for: Motion.saveDebounce)
        }
    }

    private func reload() async {
        guard !defaults.bool(forKey: Self.putOffKey) else { return }
        question = (try? await client.getSelfQuestion()) ?? nil
        if isGuessWrong { question?.guess = nil }
    }

    func refuseGuess() {
        isGuessWrong = true
        question?.guess = nil
    }

    /// Not asked again: they may not be in the list, and Settings can still say.
    func putOff() {
        defaults.set(true, forKey: Self.putOffKey)
        question = nil
    }

    func answer(_ person: Entity) async {
        do {
            try await client.setSelf(person: person.id)
            (question, failure) = (nil, nil)
        } catch {
            failure = PeopleCopy.actionFailed
        }
    }
}

extension EnvironmentValues {
    /// The window's one question; nil in a preview without a shell.
    @Entry var selfQuestion: SelfQuestionModel?
}
