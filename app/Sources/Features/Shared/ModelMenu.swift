import Client
import SwiftUI
import UI

/// One model in a `ModelMenu`: its value, name, icon and grey line, or the step it needs first.
struct ModelMenuItem<Value: Hashable & Sendable>: Identifiable {
    let value: Value
    let label: String
    /// Its provider's logo tile, from Rust; nil: the neutral server glyph.
    let logo: String?
    /// The Hugging Face org that made it, while Model Icons is on (Rust leaves it out otherwise).
    let maker: String?
    /// What it takes in and can do (Vision · Tools), for a ready model.
    let facts: [String]
    /// What it needs first, for one under Needs Setup.
    let step: SetupStep?

    var id: Value { value }

    init(
        value: Value, label: String, logo: String?, maker: String? = nil, facts: [String] = [],
        step: SetupStep? = nil
    ) {
        self.value = value
        self.label = label
        self.logo = logo
        self.maker = maker
        self.facts = facts
        self.step = step
    }
}

extension ModelMenuItem {
    /// A chat, image or voice model from Rust's choices, saved as `value`.
    init(_ choice: ModelChoice, value: Value) {
        self.init(
            value: value, label: choice.label, logo: choice.logo, maker: choice.maker,
            facts: ModelWords.facts(choice.profile), step: choice.step)
    }

    /// A speech model, saved as `value`.
    init(_ option: SpeechModelOption, value: Value) {
        self.init(
            value: value, label: option.label, logo: option.logo, maker: option.maker,
            facts: option.live ? [String(localized: "Live")] : [], step: option.step)
    }
}

extension ModelChoices {
    /// Each provider's models, ready and needing setup, each saved as `value(choice)`.
    func menuGroups<V>(_ value: (ModelChoice) -> V) -> [ModelMenuGroup<V>] {
        groups.map { group in
            ModelMenuGroup(
                id: group.provider, title: group.title,
                items: group.choices.map { ModelMenuItem($0, value: value($0)) },
                needsSetup: group.needsSetup.map { ModelMenuItem($0, value: value($0)) })
        }
    }

    /// The choice saved as `value`, ready or not.
    func choice(_ value: String) -> ModelChoice? {
        all.first { $0.value == value }
    }

    /// The choice of a provider's model, ready or not.
    func choice(_ ref: ModelRef) -> ModelChoice? {
        all.first { $0.provider == ref.provider && $0.modelId == ref.model }
    }

    private var all: [ModelChoice] { groups.flatMap { $0.choices + $0.needsSetup } }
}

extension [SpeechModelOption] {
    /// Each provider's speech models, ready and needing setup, in Rust's order.
    func menuGroups<V>(_ value: (SpeechModelOption) -> V) -> [ModelMenuGroup<V>] {
        var groups: [ModelMenuGroup<V>] = []
        for option in self {
            let item = ModelMenuItem(option, value: value(option))
            let index =
                groups.firstIndex { $0.id == option.provider }
                ?? {
                    groups.append(ModelMenuGroup(id: option.provider, title: option.providerTitle))
                    return groups.count - 1
                }()
            if option.ready { groups[index].items.append(item) } else { groups[index].needsSetup.append(item) }
        }
        return groups
    }
}

/// A provider in a `ModelMenu`: its ready models and those that need setup; keyed by the provider.
struct ModelMenuGroup<Value: Hashable & Sendable>: Identifiable {
    let id: String
    let title: String
    var items: [ModelMenuItem<Value>] = []
    var needsSetup: [ModelMenuItem<Value>] = []
}

/// The one model menu (composer, Default Models): the chosen model on top, a submenu per provider, an optional footer.
struct ModelMenu<Value: Hashable & Sendable, Label: View, Footer: View>: View {
    /// The setting it chooses, and the chosen model's name, for VoiceOver.
    let title: String
    let value: String
    let selection: Value
    var leading: [(value: Value, label: String)] = []
    let groups: [ModelMenuGroup<Value>]
    /// Downloads in progress by model id: the fraction done, nil while preparing.
    var progress: [String: Double?] = [:]
    /// The models can't be changed (a chat that has answered); the footer still can.
    var isLocked = false
    let choose: @MainActor (Value) async -> Void
    /// Runs a model's step (a download, Speech Recognition access); nil where the menu offers no setup.
    var setUp: (@MainActor (SetupStep, Value) async -> Void)?
    @ViewBuilder let label: () -> Label
    /// Rows after the providers (the composer's Thinking Level and context); empty in Settings.
    @ViewBuilder let footer: () -> Footer

    var body: some View {
        SelectionMenu(title, value: value, selection: Binding(get: { selection }, set: pick)) { option in
            ForEach(Array(leading.enumerated()), id: \.offset) { _, row in
                option(row.value) { MenuOption(row.label) }
            }
            if let chosen {
                option(chosen.value) { MenuOption(chosen.label, facts: chosen.facts, image: icon(chosen)) }
            }
            if !leading.isEmpty || chosen != nil { Divider() }
            ForEach(groups) { group in
                Menu {
                    ForEach(group.items) { item in
                        option(item.value) { MenuOption(item.label, facts: item.facts, image: icon(item)) }
                    }
                    if !group.needsSetup.isEmpty {
                        Section(String(localized: "Needs Setup")) {
                            ForEach(group.needsSetup) { item in
                                option(item.value) {
                                    MenuOption(item.label, detail: item.step.map(detail), image: icon(item))
                                }
                                .disabled(!canRun(item.step))
                            }
                        }
                    }
                } label: {
                    MenuOption(group.title, detail: summary(group), image: providerIcon(group))
                }
                .disabled(isLocked)
            }
            if Footer.self != EmptyView.self {
                Divider()
                footer()
            }
        } label: {
            label()
        }
    }

    /// The chosen model, shown on top; nil when a leading row (None, Off) is chosen.
    private var chosen: ModelMenuItem<Value>? {
        groups.lazy.flatMap(\.items).first { $0.value == selection }
    }

    /// "N models", or the step a provider needs when none is ready.
    private func summary(_ group: ModelMenuGroup<Value>) -> String? {
        if group.items.isEmpty { return group.needsSetup.first?.step.map(detail) }
        return group.items.count == 1
            ? String(localized: "1 model") : String(localized: "\(group.items.count) models")
    }

    private func pick(_ value: Value) {
        if let step = groups.lazy.flatMap(\.needsSetup).first(where: { $0.value == value })?.step {
            guard canRun(step), let setUp else { return }
            Task { await setUp(step, value) }
        } else {
            Task { await choose(value) }
        }
    }

    /// The steps the app runs itself; the others are done elsewhere (a key in Providers, Hex).
    private func canRun(_ step: SetupStep?) -> Bool {
        guard setUp != nil, let step else { return false }
        switch step {
        case .download(let model, _): return progress[model] == nil
        case .allowSpeechRecognition: return true
        default: return false
        }
    }

    private func detail(_ step: SetupStep) -> String {
        if case .download(let model, _) = step, let fraction = progress[model] {
            return ModelWords.downloading(fraction)
        }
        return ModelWords.step(step)
    }

    private func icon(_ item: ModelMenuItem<Value>) -> Image {
        LogoTile.menuImage(BrandLogo.model(logo: item.logo, maker: item.maker))
    }

    /// The provider's logo, as Rust keys it on each of its models.
    private func providerIcon(_ group: ModelMenuGroup<Value>) -> Image {
        LogoTile.menuImage(BrandLogo.model(logo: (group.items + group.needsSetup).first?.logo, maker: nil))
    }
}

extension ModelMenu where Footer == EmptyView {
    init(
        title: String, value: String, selection: Value, leading: [(value: Value, label: String)] = [],
        groups: [ModelMenuGroup<Value>], progress: [String: Double?] = [:],
        choose: @escaping @MainActor (Value) async -> Void,
        setUp: (@MainActor (SetupStep, Value) async -> Void)? = nil, @ViewBuilder label: @escaping () -> Label
    ) {
        self.init(
            title: title, value: value, selection: selection, leading: leading, groups: groups, progress: progress,
            choose: choose, setUp: setUp, label: label, footer: { EmptyView() })
    }
}

/// The words of model menus (Rust sends the facts and steps).
enum ModelWords {
    /// What a model takes in and can do, in the old app's order.
    static func facts(_ profile: ModelProfile?) -> [String] {
        guard let profile else { return [] }
        var facts: [String] = []
        if profile.input.contains(.image) { facts.append(String(localized: "Vision")) }
        if profile.input.contains(.audio) { facts.append(String(localized: "Audio")) }
        if profile.input.contains(.pdf) { facts.append(String(localized: "PDF")) }
        if profile.tools { facts.append(String(localized: "Tools")) }
        if profile.reasoning { facts.append(String(localized: "Thinking")) }
        return facts
    }

    @MainActor static func step(_ step: SetupStep) -> String {
        switch step {
        case .addApiKey(_, let title): String(localized: "Add \(title) API key")
        case .download(_, let bytes):
            String(localized: "Download") + MenuOption.factSeparator + bytes.formatted(.byteCount(style: .file))
        case .allowSpeechRecognition: String(localized: "Allow Speech Recognition")
        case .downloadSpeechLanguage: String(localized: "Download the speech model for your spoken language")
        case .openHex: String(localized: "Open Hex")
        case .downloadInHex: String(localized: "Download a model in Hex")
        case .unavailable: String(localized: "Not available on this Mac")
        }
    }

    /// A download's progress in a menu row.
    static func downloading(_ fraction: Double?) -> String {
        fraction.map { String(localized: "Downloading \(percent($0))") } ?? String(localized: "Preparing…")
    }

    /// A download's progress beside its stop button.
    static func progress(_ fraction: Double?) -> String {
        fraction.map(percent) ?? String(localized: "Preparing…")
    }

    private static func percent(_ fraction: Double) -> String {
        fraction.formatted(.percent.precision(.fractionLength(0)))
    }
}
