//! From the backend's reply types to the wire's, and back.

use roci_ai::tools as ai_tools;
use roci_ai::tools::chart as ai_chart;

use super::*;
use crate::*;

impl From<roci_api::ChatThread> for ChatThread {
    fn from(chat: roci_api::ChatThread) -> Self {
        Self {
            id: chat.id,
            title: chat.title,
            meeting_id: chat.meeting_id,
            last_message_at: chat.last_message_at,
            model: chat.model.map(Into::into),
            run: chat.run.map(Into::into),
        }
    }
}

impl From<roci_api::ChatMessagePage> for ChatMessagePage {
    fn from(page: roci_api::ChatMessagePage) -> Self {
        Self {
            messages: convert_all(page.messages),
            oldest_seq: page.oldest_seq,
            has_older: page.has_older,
        }
    }
}

impl From<roci_api::chat_parts::SourcePassage> for SourcePassage {
    fn from(passage: roci_api::chat_parts::SourcePassage) -> Self {
        Self {
            page: passage.page,
            quote: passage.quote,
            excerpt: passage.excerpt,
        }
    }
}

impl From<roci_api::chat_parts::ReplySource> for ReplySource {
    fn from(source: roci_api::chat_parts::ReplySource) -> Self {
        use roci_api::chat_parts::ReplySource as Api;
        match source {
            Api::Meeting { id, title, at, excerpt } => Self::Meeting { id, title, at, excerpt },
            Api::Entity { entity } => Self::Entity { entity: entity.into() },
            Api::Document { path, name, passages } => Self::Document {
                path,
                name,
                passages: convert_all(passages),
            },
            Api::Chat { id, title, excerpt } => Self::Chat { id, title, excerpt },
            Api::Note { id, title, excerpt } => Self::Note { id, title, excerpt },
            Api::Web { url, title } => Self::Web { url, title },
        }
    }
}

impl From<roci_api::ChatMessageView> for ChatMessageView {
    fn from(message: roci_api::ChatMessageView) -> Self {
        Self {
            id: message.id,
            role: message.role,
            is_run_task: message.is_run_task,
            voice: message.voice,
            text: message.text,
            parts: convert_all(message.parts),
            provider: message.provider,
            model: message.model,
            created_at: message.created_at,
            error: message.error.map(Into::into),
            suggestions: message.suggestions,
            usage: message.usage.map(Into::into),
            cost: message.cost,
            tokens_per_second: message.tokens_per_second,
            duration_ms: message.duration_ms,
            call_limit_reached: message.call_limit_reached,
            length_limit_reached: message.length_limit_reached,
            sources: convert_all(message.sources),
        }
    }
}

impl From<roci_api::MessagePart> for MessagePart {
    fn from(part: roci_api::MessagePart) -> Self {
        use roci_api::MessagePart as Api;
        match part {
            Api::Text { text } => Self::Text { text },
            Api::Reasoning { text } => Self::Reasoning { text },
            Api::Tool { call } => Self::Tool { call: (*call).into() },
            Api::Source { source } => Self::Source { source: source.into() },
            Api::File {
                path,
                filename,
                media_type,
            } => Self::File {
                path,
                filename,
                media_type,
            },
            Api::References { references } => Self::References {
                references: convert_all(references),
            },
        }
    }
}

impl From<roci_api::ToolCallPart> for ToolCallPart {
    fn from(call: roci_api::ToolCallPart) -> Self {
        Self {
            id: call.id,
            name: call.name,
            activity: call.activity.into(),
            arguments: convert_all(call.arguments),
            state: call.state.into(),
            output: call.output.map(Into::into),
        }
    }
}

impl From<roci_api::ToolActivity> for ToolActivity {
    fn from(activity: roci_api::ToolActivity) -> Self {
        Self {
            key: activity.key,
            subject: activity.subject,
        }
    }
}

impl From<roci_api::ToolArgument> for ToolArgument {
    fn from(argument: roci_api::ToolArgument) -> Self {
        Self {
            name: argument.name,
            value: argument.value,
        }
    }
}

impl From<roci_api::ToolState> for ToolState {
    fn from(state: roci_api::ToolState) -> Self {
        use roci_api::ToolState as Api;
        match state {
            Api::Running => Self::Running,
            Api::Done => Self::Done,
            Api::Failed => Self::Failed,
            Api::Stopped => Self::Stopped,
        }
    }
}

impl From<roci_api::ToolOutput> for ToolOutput {
    fn from(output: roci_api::ToolOutput) -> Self {
        Self {
            content: output.content,
            meta: output.meta.map(Into::into),
        }
    }
}

impl From<ai_tools::ToolResultMeta> for ToolResultMeta {
    fn from(meta: ai_tools::ToolResultMeta) -> Self {
        Self {
            tool_name: meta.tool_name,
            execution_ms: meta.execution_ms,
            result_count: meta.result_count.map(|count| count as u64),
            citations: convert_all(meta.citations),
            document_citations: convert_all(meta.document_citations),
            media: convert_all(meta.media),
            view: meta.view.map(Into::into),
            apple: meta.apple.and_then(AppleResult::new),
            proposed: meta.proposed.map(|write| (*write).into()),
            meetings: convert_all(meta.meetings),
            revealed_tools: meta.revealed_tools,
            skipped: meta.skipped,
        }
    }
}

impl AppleResult {
    /// None for notes found: the reply's sources show them.
    fn new(result: ai_tools::AppleResult) -> Option<Self> {
        use ai_tools::AppleResult as Ai;
        Some(match result {
            Ai::NoteSaved { id, title } => Self::NoteSaved { id, title },
            Ai::NoteEdited { id, title } => Self::NoteEdited { id, title },
            Ai::NotesFound { .. } => return None,
            Ai::Events {
                start_at,
                end_at,
                events,
            } => Self::Events {
                start_at,
                end_at,
                events: convert_all(events),
            },
            Ai::AccessOff { app } => Self::AccessOff {
                app: match app {
                    ai_tools::AppleApp::Notes => AppleApp::Notes,
                    ai_tools::AppleApp::Calendar => AppleApp::Calendar,
                },
            },
        })
    }
}

impl From<ai_tools::MeetingCitation> for MeetingCitation {
    fn from(citation: ai_tools::MeetingCitation) -> Self {
        Self {
            meeting_id: citation.meeting_id,
            meeting_title: citation.meeting_title,
            meeting_at: citation.meeting_at,
            excerpt: citation.excerpt,
            score: citation.score,
        }
    }
}

impl From<ai_tools::DocumentCitation> for DocumentCitation {
    fn from(citation: ai_tools::DocumentCitation) -> Self {
        Self {
            path: citation.path,
            name: citation.name,
            page: citation.page,
            excerpt: citation.excerpt,
            score: citation.score,
        }
    }
}

impl From<ai_tools::MediaKind> for MediaKind {
    fn from(kind: ai_tools::MediaKind) -> Self {
        match kind {
            ai_tools::MediaKind::Image => Self::Image,
            ai_tools::MediaKind::Audio => Self::Audio,
            ai_tools::MediaKind::Artifact => Self::Artifact,
        }
    }
}

impl From<ai_tools::ToolMedia> for ToolMedia {
    fn from(media: ai_tools::ToolMedia) -> Self {
        Self {
            kind: media.kind.into(),
            path: media.path,
            media_type: media.media_type,
            alt: media.alt,
            duration_seconds: media.duration_seconds,
            removed: media.removed,
        }
    }
}

impl From<ai_tools::MeetingRow> for FoundMeeting {
    fn from(row: ai_tools::MeetingRow) -> Self {
        Self {
            id: row.id,
            title: row.title,
            date: row.date,
            snippet: row.snippet,
        }
    }
}

impl From<ai_chart::ResultView> for ResultView {
    fn from(view: ai_chart::ResultView) -> Self {
        use ai_chart::ResultView as Ai;
        match view {
            Ai::Chart {
                title,
                source,
                chart_type,
                labels,
                series,
                unit,
            } => Self::Chart {
                title,
                source: source.into(),
                chart_type,
                labels,
                series: convert_all(series),
                unit,
            },
            Ai::Stats {
                title,
                source,
                stats,
                as_of,
            } => Self::Stats {
                title,
                source: source.into(),
                stats: convert_all(stats),
                as_of,
            },
            Ai::Table {
                title,
                source,
                columns,
                rows,
            } => Self::Table {
                title,
                source: source.into(),
                columns,
                rows,
            },
        }
    }
}

impl From<ai_chart::ViewSource> for ViewSource {
    fn from(source: ai_chart::ViewSource) -> Self {
        Self {
            name: source.name,
            url: source.url,
        }
    }
}

impl From<ai_chart::Series> for ChartSeries {
    fn from(series: ai_chart::Series) -> Self {
        Self {
            name: series.name,
            values: series.values,
        }
    }
}

impl From<ai_chart::Stat> for ViewStat {
    fn from(stat: ai_chart::Stat) -> Self {
        Self {
            label: stat.label,
            value: stat.value,
            change: stat.change,
        }
    }
}
