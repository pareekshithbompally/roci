import Client
import SwiftUI
import UI

/// Under a finished reply: its sources, then its web sources' globe, Copy, Read aloud and details; its suggestions below.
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
            // Sources and actions on one line where they fit; else the sources above, the actions under them.
            ViewThatFits(in: .horizontal) {
                HStack(spacing: Spacing.small) {
                    sources
                    Spacer(minLength: 0)
                    actions
                }
                VStack(alignment: .trailing, spacing: Spacing.small) {
                    sources.frame(maxWidth: .infinity, alignment: .leading)
                    actions
                }
            }
            if !suggestions.isEmpty {
                Text("Suggestions").font(Typography.label).foregroundStyle(Palette.tertiaryText)
                    .padding(.top, Spacing.xSmall)
                WrittenOn(suggestions, since: turn.suggestedAt) { suggestion in
                    Button {
                        onSuggestion(suggestion)
                    } label: {
                        Row(
                            suggestion, systemImage: "arrow.right", tint: Palette.tertiaryText, size: .compact,
                            lines: 2)
                    }
                    .buttonStyle(.plain)
                }
                // The rows' text sits on the column's edge; their hover ground hangs outside it.
                .padding(.horizontal, -Spacing.snug)
            }
        }
    }

    /// What it drew on from your own things; the web is the actions' globe.
    @ViewBuilder private var sources: some View {
        if turn.sources.contains(where: { $0.kind != .web }) { SourcesBar(sources: turn.sources) }
    }

    /// Its web sources (when it has any), Save to Knowledge, Copy, Read aloud, Save audio and Details.
    private var actions: some View {
        HStack(spacing: Spacing.xSmall) {
            let web = turn.sources.filter { $0.kind == .web }
            if !web.isEmpty { SourceButton(.web, sources: web, asIcon: true) }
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

    /// Who wrote it and when and how fast; then the tokens it read and wrote, and what they cost, when it recorded them.
    private var details: [FactSection] {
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
