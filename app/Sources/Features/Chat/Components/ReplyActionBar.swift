import Client
import SwiftUI
import UI

/// Under a finished reply: its sources and suggestions' label, then Copy, Read aloud and details; suggestions below.
struct ReplyActionBar: View {
    let turn: ChatTurn
    let modelTitle: String
    let suggestions: [String]
    let readAloud: ReadAloudState
    let onReadAloud: () -> Void
    let onSuggestion: (String) -> Void
    @State private var showsDetails = false
    /// How saving the answer to Knowledge went, this time the bar is shown.
    @State private var save = SaveState.idle
    /// How saving the answer's audio went, this time the bar is shown.
    @State private var audio = SaveState.idle
    @Environment(\.saveToKnowledge) private var saveToKnowledge
    @Environment(\.saveSpeech) private var saveSpeech

    enum ReadAloudState {
        case idle, preparing, speaking
    }

    enum SaveState {
        case idle, saving, saved, failed
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            Divider().padding(.top, Spacing.small).padding(.bottom, Spacing.xSmall)
            HStack(spacing: Spacing.small) {
                if !suggestions.isEmpty {
                    Text("Suggestions").font(Typography.label).foregroundStyle(Palette.tertiaryText)
                        .transition(.opacity)
                }
                if !turn.sources.isEmpty { SourcesBar(sources: turn.sources) }
                Spacer(minLength: 0)
                HStack(spacing: Spacing.xSmall) {
                    IconButton(save == .saved ? "checkmark" : "square.and.arrow.down", help: saveHelp) {
                        guard save == .idle || save == .failed else { return }
                        save = .saving
                        Task { save = await saveToKnowledge(noteTitle, turn.text) ? .saved : .failed }
                    }
                    CopyButton(turn.text, help: String(localized: "Copy message"))
                    readAloudButton
                    saveAudioButton
                    IconButton("ellipsis", help: String(localized: "Details")) { showsDetails.toggle() }
                        .factsPopover(isPresented: $showsDetails, sections: details)
                }
            }
            if !suggestions.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(suggestions, id: \.self) { suggestion in
                        Button {
                            onSuggestion(suggestion)
                        } label: {
                            Row(
                                suggestion, systemImage: "arrow.right", tint: Palette.tertiaryText, size: .compact,
                                lines: 2)
                        }
                        .buttonStyle(.plain)
                    }
                }
                // The rows' text sits on the column's edge; their hover ground hangs outside it.
                .padding(.horizontal, -Spacing.snug)
                .transition(.opacity)
            }
        }
        // Suggestions arrive after the reply: they open like any section, not in one frame.
        .motion(Motion.disclosure, value: suggestions)
    }

    /// A saved answer's title: its first line, without Markdown's marks, cut to a title's length.
    private var noteTitle: String {
        let firstLine = turn.text.split(whereSeparator: \.isNewline).first.map(String.init) ?? ""
        let words = firstLine.trimmingCharacters(in: CharacterSet(charactersIn: "#*_>`- ").union(.whitespaces))
        return words.isEmpty ? ReplyWords.savedAnswer : String(words.prefix(Self.noteTitleLength))
    }

    private var saveHelp: String {
        switch save {
        case .idle, .saving: ReplyWords.saveToKnowledge
        case .saved: ReplyWords.savedToKnowledge
        case .failed: ReplyWords.saveFailed
        }
    }

    private static let noteTitleLength = 60

    @ViewBuilder private var readAloudButton: some View {
        switch readAloud {
        case .idle:
            IconButton("speaker.wave.2", help: String(localized: "Read aloud"), action: onReadAloud)
        case .preparing:
            ProgressView()
                .controlSize(.small)
                .frame(width: Control.small, height: Control.small)
                .help(String(localized: "Getting the voice ready"))
        case .speaking:
            IconButton("stop.fill", help: String(localized: "Stop reading"), action: onReadAloud)
        }
    }

    /// Save audio: the answer spoken in the read-aloud voice, kept in Gallery › Audio.
    @ViewBuilder private var saveAudioButton: some View {
        if audio == .saving {
            ProgressView()
                .controlSize(.small)
                .frame(width: Control.small, height: Control.small)
                .help(ReplyWords.savingAudio)
        } else {
            IconButton(audio == .saved ? "checkmark" : "waveform.badge.plus", help: saveAudioHelp) {
                guard audio == .idle || audio == .failed else { return }
                audio = .saving
                Task { audio = await saveSpeech(turn.text) ? .saved : .failed }
            }
        }
    }

    private var saveAudioHelp: String {
        switch audio {
        case .idle, .saving: ReplyWords.saveAudio
        case .saved: ReplyWords.savedAudio
        case .failed: ReplyWords.saveAudioFailed
        }
    }

    /// Who wrote it and when, the tokens it read and wrote, how fast and how long it took, when it recorded them.
    private var details: [FactSection] {
        var facts = [Fact(String(localized: "Sent"), turn.createdAt.formatted(date: .abbreviated, time: .shortened))]
        if !modelTitle.isEmpty { facts.insert(Fact(String(localized: "Model"), modelTitle), at: 0) }
        if let input = turn.usage?.inputTokens { facts.append(Fact(String(localized: "Tokens in"), input.formatted())) }
        if let output = turn.usage?.outputTokens {
            facts.append(Fact(String(localized: "Tokens out"), output.formatted()))
        }
        if let speed = turn.tokensPerSecond { facts.append(Fact(String(localized: "Speed"), ReplyWords.speed(speed))) }
        if let ms = turn.durationMs {
            facts.append(Fact(String(localized: "Took"), ElapsedText.format(milliseconds: Double(ms))))
        }
        return [FactSection(facts: facts)]
    }
}
