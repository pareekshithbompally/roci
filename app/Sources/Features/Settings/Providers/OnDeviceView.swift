import Client
import SwiftUI
import UI

/// Settings › Providers › On this device: Apple Intelligence and the system voices, the models to download by job,
/// where they are kept, and the engine's memory.
struct OnDeviceView: View {
    @Bindable var model: OnDeviceViewModel
    @State private var deleting: LocalModel?

    var body: some View {
        SettingsPage(
            String(localized: "On this device"), failure: model.saving.failure, isLoading: !model.saving.isLoaded
        ) {
            SettingsSection(String(localized: "Built in"), footer: appleFooter) {
                SettingsRow(String(localized: "Use Apple Intelligence"), glyph: .symbol("apple.intelligence")) {
                    Toggle(
                        String(localized: "Use Apple Intelligence"),
                        isOn: .saving(model.appleIntelligence.enabled, model.setAppleIntelligence)
                    )
                    .settingsSwitch()
                    .disabled(model.appleAvailability == .deviceNotEligible)
                }
            }
            SettingsSection(
                footer: String(localized: "Read aloud can speak with the voices the system ships.")
            ) {
                SettingsRow(String(localized: "macOS voices"), glyph: .symbol("waveform")) {
                    SettingsValue(String(localized: "Built in"))
                }
            }
            if model.hasEngine {
                modelSection(String(localized: "Chat"), kind: "chat")
                modelSection(String(localized: "Transcription"), kind: "speech")
                modelSection(String(localized: "Speech"), kind: "voice")
                modelSection(String(localized: "Search"), kind: "embedding")
                directorySection
                memorySection
            }
        }
        .confirmationDialog(
            String(localized: "Delete \(deleting?.name ?? "")?"),
            isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
            titleVisibility: .visible, presenting: deleting
        ) { local in
            Button(String(localized: "Delete"), role: .destructive) { Task { await model.delete(local.id) } }
        } message: { local in
            Text("Frees \(size(local.bytes)). You can download it again anytime.")
        }
        .task { await model.load() }
    }

    private var appleFooter: String {
        let base = String(localized: "Uses Apple’s on-device Foundation Models. Nothing leaves this device.")
        let note: String? =
            switch model.appleAvailability {
            case .available: nil
            case .appleIntelligenceOff:
                String(localized: "Apple Intelligence is off in System Settings › Apple Intelligence & Siri.")
            case .deviceNotEligible: String(localized: "This Mac doesn’t support Apple Intelligence.")
            case .modelNotReady:
                String(localized: "The Apple Intelligence model is still downloading. Try again soon.")
            case .unsupportedSystem, .unknown: String(localized: "Apple Intelligence is unavailable right now.")
            }
        return [base, note].compactMap(\.self).joined(separator: " ")
    }

    @ViewBuilder private func modelSection(_ title: String, kind: String) -> some View {
        let models = model.models(kind)
        if !models.isEmpty {
            SettingsSection(title) {
                ForEach(models) { local in
                    SettingsRow(
                        local.name,
                        detail: model.downloadFailures[local.id].map { failure in
                            String(localized: "\(local.name) didn’t download: \(failure)")
                        } ?? size(local.bytes),
                        glyph: .logo(BrandLogo.maker(local.maker))
                    ) {
                        ModelInfoButton(model: model, local: local) { deleting = local }
                        action(local)
                    }
                }
            }
        }
    }

    /// Download (accent), its progress with a stop, or Delete (red), as icons.
    @ViewBuilder private func action(_ local: LocalModel) -> some View {
        if let progress = model.progress[local.id] {
            HStack(spacing: Spacing.xSmall) {
                Text(progress.map { "\(Int($0 * 100))%" } ?? String(localized: "Preparing…"))
                    .font(Typography.monospacedDigits)
                    .foregroundStyle(Palette.secondaryText)
                IconButton("stop.circle", help: String(localized: "Cancel download")) {
                    Task { await model.cancel(local.id) }
                }
            }
        } else if local.installed {
            IconButton("trash", help: String(localized: "Delete \(local.name)"), tone: .destructive) {
                deleting = local
            }
        } else {
            IconButton("arrow.down.circle", help: String(localized: "Download \(local.name)"), tone: .accent) {
                Task { await model.download(local.id) }
            }
        }
    }

    private var directorySection: some View {
        SettingsSection(
            footer: [
                String(
                    localized:
                        "Where downloaded models are stored. Choose a Hugging Face cache (~/.cache/huggingface/hub) to share models with other apps; Roci uses only the model files it lists there."
                ),
                model.directoryRefused
                    ? String(
                        localized:
                            "Roci can’t use that folder. Check that it exists and that Roci may read and write it.")
                    : nil,
            ].compactMap(\.self).joined(separator: " ")
        ) {
            SettingsRow(
                String(localized: "Model directory"),
                detail: model.modelDirectory ?? String(localized: "Roci’s folder")
            ) {
                if model.modelDirectory != nil {
                    Button(String(localized: "Use Roci’s Folder")) { Task { await model.useAppFolder() } }
                }
                Button(String(localized: "Choose…")) { Task { await model.chooseDirectory() } }
            }
        }
    }

    private var memorySection: some View {
        let engine = model.engine
        return SettingsSection(
            String(localized: "Memory"),
            footer: String(
                localized:
                    "Models load when first used. Keeping them longer avoids the wait to load again; freeing them sooner returns memory. Roci keeps this much memory free for other apps, unloading the model used longest ago when a new one needs room. The prompt cache keeps recent chats ready, so going back to one doesn’t mean reading it again."
            )
        ) {
            menuRow(
                String(localized: "Free unused models after"), engine.idleMinutes, engine.idleMinutesOptions,
                label: { $0 == 0 ? String(localized: "Never") : String(localized: "\($0) minutes") }
            ) { await model.update(.setIdleMinutes($0)) }
            menuRow(
                String(localized: "Memory to Keep Free"), engine.memoryMarginMib, engine.memoryMarginMibOptions,
                label: mib
            ) { await model.update(.setMemoryMarginMib($0)) }
            menuRow(
                String(localized: "Prompt Cache"), engine.cacheRamMib, engine.cacheRamMibOptions,
                label: { $0 == 0 ? String(localized: "Off") : mib($0) }
            ) { await model.update(.setCacheRamMib($0)) }
            menuRow(
                String(localized: "Models at Once"), engine.modelsMax, engine.modelsMaxOptions,
                label: modelsAtOnce
            ) { await model.update(.setModelsMax($0)) }
            if engine.restartPending {
                SettingsRow(String(localized: "On-Device Engine"), detail: String(localized: "Restart to apply")) {
                    Button(String(localized: "Restart")) { Task { await model.restartEngine() } }
                }
            }
        }
    }

    private func menuRow(
        _ title: String, _ value: Int, _ options: [Int], label: @escaping (Int) -> String,
        save: @escaping @MainActor (Int) async -> Void
    ) -> some View {
        SettingsRow(title) {
            Picker(title, selection: .saving(value, save)) {
                ForEach(options, id: \.self) { Text(label($0)).tag($0) }
            }
            .settingsMenu()
        }
    }

    private func size(_ bytes: Int) -> String {
        bytes.formatted(.byteCount(style: .file))
    }

    private func mib(_ mib: Int) -> String {
        (Int64(mib) * 1_048_576).formatted(.byteCount(style: .memory))
    }

    private func modelsAtOnce(_ count: Int) -> String {
        switch count {
        case 0: String(localized: "As Many as Fit")
        case 1: String(localized: "One")
        case 2: String(localized: "Two")
        case 3: String(localized: "Three")
        default: count.formatted()
        }
    }
}

/// A model's info button: its card in a popover (logo, name, repository, facts, Hugging Face link, Delete).
struct ModelInfoButton: View {
    let model: OnDeviceViewModel
    let local: LocalModel
    let onDelete: () -> Void
    @State private var showing = false

    var body: some View {
        IconButton("info.circle", help: String(localized: "About \(local.name)")) { showing = true }
            .modelCard(isPresented: $showing) {
                ModelCard(
                    glyph: .logo(BrandLogo.maker(local.maker)), name: local.name, repository: local.repository,
                    facts: facts, link: local.pageUrl.map { (String(localized: "View on Hugging Face"), $0) }
                ) {
                    if local.installed {
                        Button(String(localized: "Delete"), role: .destructive) {
                            showing = false
                            onDelete()
                        }
                        .tint(Palette.failure)
                    }
                }
            }
    }

    private var facts: [(label: String, value: String)] {
        var facts: [(String, String)] = [
            (String(localized: "Job"), Self.job(local.kind)),
            (String(localized: "Size"), local.bytes.formatted(.byteCount(style: .file))),
            (
                String(localized: "Status"),
                local.installed
                    ? String(localized: "Downloaded")
                    : local.partial ? String(localized: "Partly downloaded") : String(localized: "Not downloaded")
            ),
        ]
        if let context = local.contextTokens {
            facts.append((String(localized: "Context"), String(localized: "\(context.formatted()) tokens")))
        }
        if let quant = local.quant { facts.append((String(localized: "Quantization"), quant)) }
        if !local.languages.isEmpty {
            facts.append((String(localized: "Languages"), local.languages.joined(separator: ", ")))
        } else if local.detectsLanguage {
            facts.append((String(localized: "Languages"), String(localized: "Detects the language")))
        }
        if local.kind == "speech" {
            facts.append(
                (String(localized: "Live"), local.streams ? String(localized: "Yes") : String(localized: "No")))
        }
        return facts
    }

    static func job(_ kind: String) -> String {
        switch kind {
        case "chat": String(localized: "Chat")
        case "speech": String(localized: "Transcription")
        case "voice": String(localized: "Speech")
        case "embedding": String(localized: "Search")
        default: kind
        }
    }
}
