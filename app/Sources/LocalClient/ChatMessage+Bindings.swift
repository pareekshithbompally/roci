import Bindings
import Client
import Foundation

extension ChatMessage {
    init(_ value: Bindings.ChatMessageView) {
        self.init(
            id: value.id,
            role: value.role,
            text: value.text,
            isRunTask: value.isRunTask,
            voice: value.voice,
            parts: value.parts.map(ChatPart.init),
            provider: value.provider,
            model: value.model,
            createdAt: Date(unixMs: value.createdAt),
            error: value.error.map(ClientError.init),
            suggestions: value.suggestions,
            usage: value.usage.map(TokenUsage.init),
            cost: value.cost,
            tokensPerSecond: value.tokensPerSecond,
            durationMs: value.durationMs.map { Int($0) },
            callLimitReached: value.callLimitReached,
            lengthLimitReached: value.lengthLimitReached,
            sources: value.sources.map(ReplySource.init)
        )
    }
}

extension ReplySource {
    init(_ value: Bindings.ReplySource) {
        switch value {
        case .meeting(let id, let title, let at, let excerpt):
            self = .meeting(id: id, title: title, at: Date(unixMs: at), excerpt: excerpt)
        case .entity(let entity):
            self = .entity(Entity(entity))
        case .document(let path, let name, let passages):
            self = .document(
                path: path, name: name,
                passages: passages.map {
                    SourcePassage(page: $0.page.map(Int.init), quote: $0.quote, excerpt: $0.excerpt)
                })
        case .chat(let id, let title, let excerpt):
            self = .chat(id: id, title: title, excerpt: excerpt)
        case .note(let id, let title, let excerpt):
            self = .note(id: id, title: title, excerpt: excerpt)
        case .web(let url, let title):
            self = .web(url: url, title: title)
        }
    }
}

extension ChatPart {
    init(_ value: Bindings.MessagePart) {
        switch value {
        case .text(let text): self = .text(text)
        case .reasoning(let text): self = .reasoning(text)
        case .tool(let call): self = .tool(ToolCall(call))
        case .source(let source): self = .source(WebSource(source))
        case .file(let path, let filename, let mediaType):
            self = .file(AttachedFile(path: path, filename: filename, mediaType: mediaType))
        case .references(let references): self = .references(references.map(ShownReference.init))
        }
    }
}

extension ToolCall {
    init(_ value: Bindings.ToolCallPart) {
        self.init(
            id: value.id, name: value.name,
            activity: Activity(value.activity),
            arguments: value.arguments.map { Argument(name: $0.name, value: $0.value) }, state: State(value.state),
            output: value.output.map { Output(content: $0.content, meta: $0.meta.map(ToolResultMeta.init)) })
    }
}

extension ToolCall.State {
    init(_ value: Bindings.ToolState) {
        switch value {
        case .running: self = .running
        case .done: self = .done
        case .failed: self = .failed
        case .stopped: self = .stopped
        }
    }
}

extension ToolResultMeta {
    init(_ value: Bindings.ToolResultMeta) {
        self.init(
            toolName: value.toolName,
            executionMs: Int(value.executionMs),
            resultCount: value.resultCount.map { Int($0) },
            citations: value.citations.map {
                MeetingCitation(
                    meetingId: $0.meetingId, meetingTitle: $0.meetingTitle, meetingAt: Date(unixMs: $0.meetingAt),
                    excerpt: $0.excerpt, score: $0.score)
            },
            documentCitations: value.documentCitations.map {
                DocumentCitation(
                    path: $0.path, name: $0.name, page: $0.page.map { Int($0) }, excerpt: $0.excerpt, score: $0.score)
            },
            media: value.media.map {
                Media(
                    kind: MediaKind($0.kind), path: $0.path, mediaType: $0.mediaType, alt: $0.alt,
                    durationSeconds: $0.durationSeconds, removed: $0.removed)
            },
            view: value.view.map(ResultView.init),
            apple: value.apple.map(AppleResult.init),
            proposal: value.proposed.map(Proposal.init),
            meetings: value.meetings.map {
                FoundMeeting(id: $0.id, title: $0.title, date: $0.date, snippet: $0.snippet)
            },
            revealedTools: value.revealedTools,
            skipped: value.skipped
        )
    }
}

extension AppleResult {
    init(_ value: Bindings.AppleResult) {
        switch value {
        case .noteSaved(let id, let title): self = .noteSaved(id: id, title: title)
        case .noteEdited(let id, let title): self = .noteEdited(id: id, title: title)
        case .events(let startAt, let endAt, let events):
            self = .events(start: Date(unixMs: startAt), end: Date(unixMs: endAt), events.map(CalendarEvent.init))
        case .accessOff(let app): self = .accessOff(app == .notes ? .notes : .calendar)
        }
    }
}

extension ResultView {
    init(_ value: Bindings.ResultView) {
        let source = { (source: Bindings.ViewSource) in Source(name: source.name, url: source.url) }
        switch value {
        case .chart(let title, let from, let chartType, let labels, let series, let unit):
            self = .chart(
                title: title, source: source(from), chartType: chartType, labels: labels,
                series: series.map { Series(name: $0.name, values: $0.values) }, unit: unit)
        case .stats(let title, let from, let stats, let asOf):
            self = .stats(
                title: title, source: source(from),
                stats: stats.map { Stat(label: $0.label, value: $0.value, change: $0.change) }, asOf: asOf)
        case .table(let title, let from, let columns, let rows):
            self = .table(title: title, source: source(from), columns: columns, rows: rows)
        }
    }
}

extension ChatEvent {
    init(_ value: Bindings.ChatEvent) {
        switch value {
        case .textDelta(let text): self = .textDelta(text)
        case .reasoningDelta(let text): self = .reasoningDelta(text)
        case .toolCall(let call): self = .toolCall(ToolCall(call))
        case .sourcesFound(let sources): self = .sourcesFound(sources.map(WebSource.init))
        case .modelLoad(let load): self = .modelLoad(ModelLoad(load))
        case .toolCallPreparing(let key, let name, let activity):
            self = .toolCallPreparing(key: key, name: name, activity: ToolCall.Activity(activity))
        case .toolCallPrepared(let key): self = .toolCallPrepared(key: key)
        case .approvalNeeded(let request): self = .approvalNeeded(McpApprovalRequest(request))
        case .approvalWithdrawn(let callId): self = .approvalWithdrawn(callId: callId)
        case .finished(let message): self = .finished(ChatMessage(message))
        case .stopped(let message): self = .stopped(ChatMessage(message))
        case .failed(let error, let message): self = .failed(ClientError(error), message: message.map(ChatMessage.init))
        }
    }
}

extension ModelLoad {
    init(_ value: Bindings.ModelLoad) {
        let stage: Stage =
            switch value.stage {
            case .weights: .weights
            case .draft: .draft
            case .projector: .projector
            case .loaded: .loaded
            }
        self.init(stage: stage, percent: value.percent.map(Int.init))
    }
}

extension ToolCall.Activity {
    init(_ value: Bindings.ToolActivity) {
        self.init(key: value.key, subject: value.subject)
    }
}

extension ToolResultMeta.MediaKind {
    init(_ value: Bindings.MediaKind) {
        switch value {
        case .image: self = .image
        case .audio: self = .audio
        case .artifact: self = .artifact
        }
    }
}
