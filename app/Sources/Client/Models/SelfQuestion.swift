import Foundation

/// What to ask while no one has said which person the user is.
public struct SelfQuestion: Sendable, Hashable {
    /// Who it looks like; nil when nothing points to one person.
    public var guess: Entity?

    public init(guess: Entity? = nil) {
        self.guess = guess
    }
}
