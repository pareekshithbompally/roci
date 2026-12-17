import Client
import SwiftUI
import UI

/// The words and symbols of a model's capabilities (Rust decides which it has): takes → gives · can, everywhere.
enum CapabilityWords {
    /// The capabilities on one grey line ("Text, Image → Text · Tools, Thinking"); nil when there are none.
    static func line(_ shown: ShownCapabilities) -> String? {
        let takes = shown.takes.map { name($0.modality, guessed: $0.guessed) }.joined(separator: ", ")
        let gives = shown.gives.map { name($0.modality, guessed: $0.guessed) }.joined(separator: ", ")
        let can = shown.can.map { shortName($0.ability, guessed: $0.guessed) }.joined(separator: ", ")
        let flow = [takes, gives].filter { !$0.isEmpty }.joined(separator: " → ")
        let line = [flow, can].filter { !$0.isEmpty }.joined(separator: MenuOption.factSeparator)
        return line.isEmpty ? nil : line
    }

    /// What a model menu's row says on hover: what it takes, gives and can do, a line each, then its marks (Live).
    static func tip(_ shown: ShownCapabilities, marks: [String] = []) -> String {
        let lines: [(String, [String])] = [
            (section(.takes(.text)), shown.takes.map { name($0.modality, guessed: $0.guessed) }),
            (section(.gives(.text)), shown.gives.map { name($0.modality, guessed: $0.guessed) }),
            (section(.can(.tools)), shown.can.map { shortName($0.ability, guessed: $0.guessed) }),
        ]
        let said = lines.filter { !$0.1.isEmpty }.map { "\($0.0): \($0.1.joined(separator: ", "))" }
        return (said + marks).joined(separator: "\n")
    }

    /// The capabilities as the kit's icons, each named as VoiceOver and hover say it.
    @MainActor static func icons(_ shown: ShownCapabilities) -> CapabilityIcons {
        CapabilityIcons(
            takes: shown.takes.map {
                glyph(symbol($0.modality), String(localized: "Takes \(name($0.modality))"), $0.guessed)
            },
            gives: shown.gives.map {
                glyph(symbol($0.modality), String(localized: "Gives \(name($0.modality))"), $0.guessed)
            },
            can: shown.can.map { glyph(symbol($0.ability), longName($0.ability), $0.guessed) })
    }

    /// The ⋯ menu's section a correction sits in.
    static func section(_ capability: Capability) -> String {
        switch capability {
        case .takes: String(localized: "Takes")
        case .gives: String(localized: "Gives")
        case .can: String(localized: "Can")
        }
    }

    /// A correction's name in the ⋯ menu.
    static func title(_ capability: Capability) -> String {
        switch capability {
        case .takes(let modality), .gives(let modality): name(modality)
        case .can(let ability): longName(ability)
        }
    }

    private static func glyph(_ systemImage: String, _ title: String, _ guessed: Bool) -> CapabilityIcons.Glyph {
        .init(systemImage: systemImage, title: guessed ? title + estimated : title, isGuessed: guessed)
    }

    private static var estimated: String { String(localized: " (estimated)") }

    private static func name(_ modality: Modality, guessed: Bool) -> String {
        guessed ? name(modality) + estimated : name(modality)
    }

    private static func shortName(_ ability: Ability, guessed: Bool) -> String {
        let short = ability == .tools ? String(localized: "Tools") : longName(ability)
        return guessed ? short + estimated : short
    }

    private static func name(_ modality: Modality) -> String {
        switch modality {
        case .text: String(localized: "Text")
        case .image: String(localized: "Image")
        case .audio: String(localized: "Audio")
        case .video: String(localized: "Video")
        case .pdf: String(localized: "PDF")
        case .vector: String(localized: "Vector")
        }
    }

    private static func longName(_ ability: Ability) -> String {
        switch ability {
        case .tools: String(localized: "Tool calling")
        case .thinking: String(localized: "Thinking")
        }
    }

    private static func symbol(_ modality: Modality) -> String {
        switch modality {
        case .text: "text.alignleft"
        case .image: "photo"
        case .audio: "waveform"
        case .video: "film"
        case .pdf: "doc"
        case .vector: "point.3.connected.trianglepath.dotted"
        }
    }

    private static func symbol(_ ability: Ability) -> String {
        switch ability {
        case .tools: "wrench.and.screwdriver"
        case .thinking: "brain"
        }
    }
}
