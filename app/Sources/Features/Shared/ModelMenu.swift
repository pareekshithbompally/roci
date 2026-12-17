import Client
import SwiftUI
import UI

/// One model in a `ModelMenu`: its value, name and icon, what hovering it says, or the step it needs first.
struct ModelMenuItem<Value: Hashable & Sendable>: Identifiable {
    let value: Value
    let label: String
    /// Its provider's logo tile, from Rust; nil: the neutral server glyph.
    let logo: String?
    /// The Hugging Face org that made it, while Model Icons is on (Rust leaves it out otherwise).
    let maker: String?
    /// What it takes, gives and can do, said on hover: the row itself is its name alone.
    let tip: String
    /// What it needs first, for one under Needs Setup.
    let step: SetupStep?

    var id: Value { value }

    init(
        value: Value, label: String, logo: String?, maker: String? = nil, tip: String = "",
        step: SetupStep? = nil
    ) {
        self.value = value
        self.label = label
        self.logo = logo
        self.maker = maker
        self.tip = tip
        self.step = step
    }
}

extension ModelMenuItem {
    /// A chat, image or voice model from Rust's choices, saved as `value`.
    init(_ choice: ModelChoice, value: Value) {
        self.init(
            value: value, label: choice.label, logo: choice.logo, maker: choice.maker,
            tip: CapabilityWords.tip(choice.capabilities), step: choice.step)
    }

    /// A speech model, saved as `value`.
    init(_ option: SpeechModelOption, value: Value) {
        self.init(
            value: value, label: option.label, logo: option.logo, maker: option.maker,
            tip: CapabilityWords.tip(option.capabilities, marks: option.live ? [String(localized: "Live")] : []),
            step: option.step)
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

/// The one list of models, in any native menu (a button's, the mic's right click): the chosen one on top, a submenu per
/// provider, an optional footer. A row is its model's name; hovering it says what the model can do.
struct ModelMenuItems<Value: Hashable & Sendable, Footer: View>: View {
    let selection: Value
    var leading: [(value: Value, label: String)] = []
    let groups: [ModelMenuGroup<Value>]
    /// Downloads in progress by the step's `downloadKey`: the fraction done, nil while preparing.
    var progress: [String: Double?] = [:]
    /// The one provider offered, and why, when the others can't be (a chat that has answered); nil offers all.
    var only: (provider: String, reason: String)?
    let choose: @MainActor (Value) async -> Void
    /// Runs a model's step (a download, Speech Recognition access); nil where the menu offers no setup.
    var setUp: (@MainActor (SetupStep, Value) async -> Void)?
    /// Rows after the providers (the composer's Thinking Level and context).
    @ViewBuilder let footer: () -> Footer

    var body: some View {
        let option = MenuChoice(selection: Binding(get: { selection }, set: pick))
        ForEach(Array(leading.enumerated()), id: \.offset) { _, row in
            option(row.value) { MenuOption(row.label) }
        }
        if let chosen {
            option(chosen.value) { MenuOption(chosen.label, image: icon(chosen)) }.help(chosen.tip)
        }
        if !leading.isEmpty || chosen != nil { Divider() }
        if let only, !only.reason.isEmpty { Text(only.reason) }
        ForEach(groups) { group in
            Menu {
                ForEach(group.items) { item in
                    option(item.value) { MenuOption(item.label, image: icon(item)) }.help(item.tip)
                }
                if !group.needsSetup.isEmpty {
                    Section(String(localized: "Needs Setup")) {
                        ForEach(group.needsSetup) { item in
                            option(item.value) {
                                MenuOption(item.label, detail: item.step.map(detail), image: icon(item))
                            }
                            .help(item.tip)
                            .disabled(!canRun(item.step))
                        }
                    }
                }
            } label: {
                MenuOption(group.title, detail: summary(group), image: providerIcon(group))
            }
            .disabled(only.map { $0.provider != group.id } ?? false)
        }
        if Footer.self != EmptyView.self {
            Divider()
            footer()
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
        case .allowSpeechRecognition: return true
        default: return step.downloadKey.map { progress[$0] == nil } ?? false
        }
    }

    private func detail(_ step: SetupStep) -> String {
        if let key = step.downloadKey, let fraction = progress[key] {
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

extension ModelMenuItems where Footer == EmptyView {
    init(
        selection: Value, leading: [(value: Value, label: String)] = [], groups: [ModelMenuGroup<Value>],
        choose: @escaping @MainActor (Value) async -> Void
    ) {
        self.init(selection: selection, leading: leading, groups: groups, choose: choose, footer: { EmptyView() })
    }
}

/// A button that opens `ModelMenuItems` (the composer, Default Models).
struct ModelMenu<Items: View, Label: View>: View {
    /// The setting it chooses, and the chosen model's name, for VoiceOver.
    let title: String
    let value: String
    @ViewBuilder let items: () -> Items
    @ViewBuilder let label: () -> Label

    var body: some View {
        Menu(content: items, label: label)
            .menuStyle(.button)
            .accessibilityLabel(title)
            .accessibilityValue(value)
    }
}

extension SetupStep {
    /// What the download it runs is followed by in `progress`; nil when it downloads nothing here.
    var downloadKey: String? {
        switch self {
        case .download(let model, _): model
        case .downloadSpeechLanguage: "speech-language"
        default: nil
        }
    }
}

/// The words of model menus (Rust sends the facts and steps).
enum ModelWords {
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
