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
    /// The ready models under their provider's name, each saved as `value(choice)`.
    func menuGroups<V>(_ value: (ModelChoice) -> V) -> [ModelMenuGroup<V>] {
        groups.map { group in
            ModelMenuGroup(
                id: group.provider, title: group.title, items: group.choices.map { ModelMenuItem($0, value: value($0)) }
            )
        }
    }

    func menuNeedsSetup<V>(_ value: (ModelChoice) -> V) -> [ModelMenuItem<V>] {
        needsSetup.map { ModelMenuItem($0, value: value($0)) }
    }

    /// The choice saved as `value`, ready or not.
    func choice(_ value: String) -> ModelChoice? {
        (groups.flatMap(\.choices) + needsSetup).first { $0.value == value }
    }

    /// The choice of a provider's model, ready or not.
    func choice(_ ref: ModelRef) -> ModelChoice? {
        (groups.flatMap(\.choices) + needsSetup).first { $0.provider == ref.provider && $0.modelId == ref.model }
    }
}

extension [SpeechModelOption] {
    /// The ready speech models under their provider's name, in Rust's order.
    func menuGroups<V>(_ value: (SpeechModelOption) -> V) -> [ModelMenuGroup<V>] {
        var groups: [ModelMenuGroup<V>] = []
        for option in self where option.ready {
            let item = ModelMenuItem(option, value: value(option))
            if let last = groups.last, last.id == option.provider {
                groups[groups.count - 1] = ModelMenuGroup(id: last.id, title: last.title, items: last.items + [item])
            } else {
                groups.append(ModelMenuGroup(id: option.provider, title: option.providerTitle, items: [item]))
            }
        }
        return groups
    }

    func menuNeedsSetup<V>(_ value: (SpeechModelOption) -> V) -> [ModelMenuItem<V>] {
        filter { !$0.ready }.map { ModelMenuItem($0, value: value($0)) }
    }
}

/// A group of a `ModelMenu`, under its provider's name; keyed by the provider (two servers of one app share a name).
struct ModelMenuGroup<Value: Hashable & Sendable>: Identifiable {
    let id: String
    let title: String
    let items: [ModelMenuItem<Value>]
}

/// The one model menu (composer and Default Models): models by provider, Needs Setup with its steps, an optional footer.
struct ModelMenu<Value: Hashable & Sendable, Label: View, Footer: View>: View {
    /// The setting it chooses, and the chosen model's name, for VoiceOver.
    let title: String
    let value: String
    let selection: Value
    var leading: [(value: Value, label: String)] = []
    let groups: [ModelMenuGroup<Value>]
    var needsSetup: [ModelMenuItem<Value>] = []
    /// Downloads in progress by model id: the fraction done, nil while preparing.
    var progress: [String: Double?] = [:]
    /// The models can't be changed (a chat that has answered); the footer still can.
    var isLocked = false
    let choose: @MainActor (Value) async -> Void
    /// Runs a model's step (and remembers it was chosen); nil where the menu offers no setup (needs-setup rows stay
    /// greyed).
    var setUp: (@MainActor (SetupStep, Value) async -> Void)?
    @ViewBuilder let label: () -> Label
    /// Rows after the models (the composer's Thinking Level and context); empty in Settings.
    @ViewBuilder let footer: () -> Footer

    var body: some View {
        SelectionMenu(title, value: value, selection: Binding(get: { selection }, set: pick)) { option in
            ForEach(Array(leading.enumerated()), id: \.offset) { _, row in
                option(row.value) { MenuOption(row.label) }
            }
            ForEach(groups) { group in
                Section(group.title) {
                    ForEach(group.items) { item in
                        option(item.value) { MenuOption(item.label, facts: item.facts, image: icon(item)) }
                            .disabled(isLocked)
                    }
                }
            }
            if !needsSetup.isEmpty {
                Section(String(localized: "Needs Setup")) {
                    ForEach(needsSetup) { item in
                        option(item.value) {
                            MenuOption(item.label, detail: item.step.map(detail), image: icon(item))
                        }
                        .disabled(isLocked || !canRun(item.step))
                    }
                }
            }
            if Footer.self != EmptyView.self {
                Divider()
                footer()
            }
        } label: {
            label()
        }
    }

    private func pick(_ value: Value) {
        if let step = needsSetup.first(where: { $0.value == value })?.step {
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
}

extension ModelMenu where Footer == EmptyView {
    init(
        title: String, value: String, selection: Value, leading: [(value: Value, label: String)] = [],
        groups: [ModelMenuGroup<Value>], needsSetup: [ModelMenuItem<Value>] = [], progress: [String: Double?] = [:],
        choose: @escaping @MainActor (Value) async -> Void,
        setUp: (@MainActor (SetupStep, Value) async -> Void)? = nil, @ViewBuilder label: @escaping () -> Label
    ) {
        self.init(
            title: title, value: value, selection: selection, leading: leading, groups: groups,
            needsSetup: needsSetup, progress: progress, choose: choose, setUp: setUp, label: label,
            footer: { EmptyView() })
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
