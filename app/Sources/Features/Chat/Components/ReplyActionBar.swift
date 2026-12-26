import Client
import SwiftUI
import UI

/// Under a finished reply, past a line: "Ask next" and the bar (Sources, Copy, ⋯) on one row, then its suggestions.
struct ReplyActionBar: View {
    let turn: ChatTurn
    let modelTitle: String
    let suggestions: [String]
    let readAloud: ReadAloudState
    let onReadAloud: () -> Void
    let onSuggestion: (String) -> Void
    /// How saving the answer to Knowledge went, this time the bar is shown.
    @State private var save = SaveState.idle
    /// How saving the answer's audio went, this time the bar is shown.
    @State private var audio = SaveState.idle
    @Environment(\.saveToKnowledge) private var saveToKnowledge
    @Environment(\.saveSpeech) private var saveSpeech

    enum ReadAloudState {
        case idle, preparing, speaking
        /// A Mac voice took over from the chosen one, which failed.
        case speakingInBackup
    }

    enum SaveState {
        case idle, saving, saved, failed
    }

    var body: some View {
        #if os(iOS)
            PhoneReplyBar(turn: turn, usage: usage, suggestions: suggestions, onSuggestion: onSuggestion)
        #else
            bar
        #endif
    }

    private var bar: some View {
        VStack(alignment: .leading, spacing: .zero) {
            Divider().padding(.top, Spacing.small)
            HStack(spacing: Spacing.xSmall) {
                if !suggestions.isEmpty {
                    Text(ReplyWords.askNext).font(Typography.label).foregroundStyle(Palette.tertiaryText)
                }
                Spacer(minLength: .zero)
                if !turn.sources.isEmpty { SourcesButton(sources: turn.sources) }
                CopyButton(turn.plainText, help: ReplyWords.copy)
                more
            }
            .padding(.vertical, Spacing.xSmall)
            if readAloud == .speakingInBackup {
                Text(VoiceCopy.voiceChanged).font(Typography.callout).foregroundStyle(Palette.secondaryText)
            }
            if !suggestions.isEmpty { suggestionList }
        }
    }

    /// The next questions, each sent by its row: a hairline between them, the send arrow at the trailing edge.
    private var suggestionList: some View {
        WrittenOn(suggestions, since: turn.suggestedAt) { suggestion in
            Button {
                onSuggestion(suggestion)
            } label: {
                Row(suggestion, glyph: nil, size: .compact, lines: Layout.suggestionLines) {
                    Glyph.symbol("arrow.up").view(style: .line, tint: Palette.tertiaryText)
                }
            }
            .buttonStyle(.plain)
            .overlay(alignment: .top) {
                if suggestion != suggestions.first { Divider().padding(.horizontal, Spacing.snug) }
            }
        }
        // The rows' text sits on the column's edge; their hover ground hangs outside it.
        .padding(.horizontal, -Spacing.snug)
    }

    /// ⋯: the Mac's own menu, with Read Aloud, the two saves, and the turn's usage beside it, read-only.
    private var more: some View {
        MenuButton {
            [
                readAloudEntry,
                .action(
                    save == .saved ? ReplyWords.savedToKnowledge : ReplyWords.saveToKnowledge,
                    detail: detail(of: save, failure: ReplyWords.saveFailed), icon: .symbol("square.and.arrow.down"),
                    run: saveAnswer),
                .action(
                    audio == .saved ? ReplyWords.savedAudio : ReplyWords.saveAudio,
                    detail: detail(of: audio, failure: ReplyWords.saveAudioFailed),
                    icon: .symbol("waveform.badge.plus"), run: saveAudio),
                .divider,
                .submenu(
                    ReplyWords.turnUsage, icon: .symbol("gauge.with.dots.needle.33percent"), entries: [.facts(usage)]),
            ]
        } label: {
            // Busy while something it started is under way: the voice getting ready, or a save.
            if isBusy {
                ProgressView().controlSize(.small)
            } else {
                BoxedSymbol("ellipsis")
            }
        }
        .buttonStyle(.icon)
        .help(ReplyWords.more)
        .accessibilityLabel(ReplyWords.more)
    }

    private var isBusy: Bool { readAloud == .preparing || save == .saving || audio == .saving }

    private var readAloudEntry: MenuEntry {
        switch readAloud {
        case .idle: .action(ReplyWords.readAloud, icon: .symbol("speaker.wave.2"), run: toggleReadAloud)
        case .preparing:
            .action(
                ReplyWords.stopReading, detail: ReplyWords.preparingVoice, icon: .symbol("stop"), run: toggleReadAloud)
        case .speaking, .speakingInBackup:
            .action(ReplyWords.stopReading, icon: .symbol("stop"), run: toggleReadAloud)
        }
    }

    /// A save's line under its row: under way, or why it failed; nothing before it runs or once it is done.
    private func detail(of state: SaveState, failure: String) -> String? {
        switch state {
        case .saving: ReplyWords.saving
        case .failed: failure
        case .idle, .saved: nil
        }
    }

    private func toggleReadAloud() { onReadAloud() }

    private func saveAnswer() {
        guard save == .idle || save == .failed else { return }
        save = .saving
        Task { save = await saveToKnowledge(noteTitle, turn.plainText) ? .saved : .failed }
    }

    private func saveAudio() {
        guard audio == .idle || audio == .failed else { return }
        audio = .saving
        Task { audio = await saveSpeech(turn.plainText) ? .saved : .failed }
    }

    /// A saved answer's title: its first line, without Markdown's marks, cut to a title's length.
    private var noteTitle: String {
        let firstLine = turn.plainText.split(whereSeparator: \.isNewline).first.map(String.init) ?? ""
        let words = firstLine.trimmingCharacters(in: CharacterSet(charactersIn: "#*_>`- ").union(.whitespaces))
        return words.isEmpty ? ReplyWords.savedAnswer : String(words.prefix(Self.noteTitleLength))
    }

    private static let noteTitleLength = 60

    /// Who wrote it and when and how fast; then the tokens it read and wrote, and what they cost, when it recorded them.
    private var usage: [FactSection] {
        var reply = [Fact(String(localized: "Sent"), turn.createdAt.formatted(date: .abbreviated, time: .shortened))]
        if !modelTitle.isEmpty { reply.insert(Fact(String(localized: "Model"), modelTitle), at: 0) }
        if let ms = turn.durationMs {
            reply.append(Fact(String(localized: "Took"), ElapsedText.format(milliseconds: Double(ms))))
        }
        if let speed = turn.tokensPerSecond { reply.append(Fact(String(localized: "Speed"), ReplyWords.speed(speed))) }
        return [FactSection(facts: reply), FactSection(facts: spending)].filter { !$0.facts.isEmpty }
    }

    /// Cached and thinking tokens are part of the tokens in and out above them, so they show only when there are some.
    private var spending: [Fact] {
        let counts: [(String, Int?)] = [
            (String(localized: "Tokens in"), turn.usage?.inputTokens),
            (String(localized: "From cache"), turn.usage?.cacheReadTokens.flatMap { $0 > 0 ? $0 : nil }),
            (String(localized: "Tokens out"), turn.usage?.outputTokens),
            (String(localized: "Thinking"), turn.usage?.reasoningTokens.flatMap { $0 > 0 ? $0 : nil }),
        ]
        var facts = counts.compactMap { label, count in count.map { Fact(label, $0.formatted()) } }
        if let cost = turn.cost { facts.append(Fact(String(localized: "Cost"), CostWords.cost(cost))) }
        return facts
    }
}
