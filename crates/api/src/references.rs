//! What "@" offers in a message, found by name, and what a message's references become when it is sent.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use roci_ai::prompts::attached::{Reference, ReferenceKind, load_references, make_named_people_text, read_references};
use roci_ai::tools::image::IMAGE_TOOL;
use roci_ai::tools::memory::MEMORY_TOOL;
use roci_core::knowledge::{EntityId, list_named_entities};
use roci_core::meetings::MeetingId;
use roci_core::search::{
    KnownName, NameHit, NameKind, NameRank, TextRange, find_names, get_knowledge_file, match_name, read_name,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::chat_parts::ChatMessagePage;
use crate::chat_tools::{BUILT_IN_TOOLS, ChatToolsMenu, McpServerTools, NamedTool, WEB_SEARCH_TOOL};
use crate::{ApiError, ApiResult, Backend, BuiltInTool, ChatAttachment, McpServerStatus};

/// Most of People that go with a question because its words name them.
const MAX_NAMED_PEOPLE: usize = 3;

/// Most references a message takes.
const MAX_REFERENCES: usize = 10;
/// The newest things offered before anything is typed.
const RECENT_ROWS: usize = 4;
/// Rows each group shows while all are searched.
const GROUP_ROWS: usize = 5;
/// Rows of an open group read at once.
const PAGE_ROWS: usize = 50;

/// The groups "@" lists things in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceGroup {
    Recent,
    Skills,
    Tools,
    Meetings,
    People,
    Files,
    Chats,
}

impl ReferenceGroup {
    /// The groups that open, in the order they are listed.
    const ALL: [Self; 6] = [
        Self::Skills,
        Self::Tools,
        Self::Meetings,
        Self::People,
        Self::Files,
        Self::Chats,
    ];

    /// What its things are found by name as; none for skills and tools, which aren't many.
    const fn name_kinds(self) -> &'static [NameKind] {
        match self {
            Self::Recent => &[NameKind::Meeting, NameKind::File, NameKind::Chat],
            Self::Skills | Self::Tools => &[],
            Self::Meetings => &[NameKind::Meeting],
            Self::People => &[NameKind::Entity],
            Self::Files => &[NameKind::File],
            Self::Chats => &[NameKind::Chat],
        }
    }
}

/// Whether a reference can be used in the next message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceState {
    Ready,
    /// Off in the Tools menu: naming it uses it for this message.
    OffInTools,
    NeedsImageModel,
    /// Memory is off in Personalization.
    MemoryOff,
    /// The app is on but not connected now.
    NotConnected,
    /// The chat's model can't call tools.
    ModelTakesNoTools,
    /// The chat's model can't search the web.
    ModelHasNoWebSearch,
}

/// One thing "@" offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ReferenceRow {
    pub reference: Reference,
    /// A skill's description, an entity's type or a file's media type; empty for the rest.
    pub detail: String,
    /// Where the words typed are in its label.
    pub label_ranges: Vec<TextRange>,
    /// When a meeting or file was made, or a chat last written in, Unix ms.
    pub at: Option<i64>,
    /// The meeting being recorded now.
    pub is_live: bool,
    pub state: ReferenceState,
}

/// A group's rows; none while only its name is offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ReferenceSection {
    pub group: ReferenceGroup,
    pub rows: Vec<ReferenceRow>,
}

/// What "@" shows now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ReferencePage {
    pub sections: Vec<ReferenceSection>,
    /// The open group has more rows after these.
    pub has_more: bool,
}

/// A reference as a message carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SentReference {
    pub reference: Reference,
    /// Its label's place in the message's text, in UTF-8 bytes; none for one beside the text.
    #[serde(default)]
    pub range: Option<TextRange>,
    /// A file goes to the model whole instead of being looked up as needed.
    #[serde(default)]
    pub send_whole: bool,
}

impl SentReference {
    /// One beside the text, known by its id alone.
    pub(crate) fn beside_text(kind: ReferenceKind, id: &str) -> Self {
        Self {
            reference: Reference {
                kind,
                id: id.to_owned(),
                label: String::new(),
            },
            range: None,
            send_whole: false,
        }
    }
}

/// A message's reference as the chat shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ShownReference {
    pub sent: SentReference,
    /// An entity's type or a file's media type; empty for the rest.
    pub sort: String,
    /// What it points to was deleted since.
    pub is_deleted: bool,
}

impl From<SentReference> for ShownReference {
    fn from(sent: SentReference) -> Self {
        Self {
            sent,
            sort: String::new(),
            is_deleted: false,
        }
    }
}

/// A row and where it comes among the others.
struct Candidate {
    rank: NameRank,
    row: ReferenceRow,
}

impl Candidate {
    /// `label` against `words`; None when it doesn't match. Equals keep the order they are made in.
    fn find(kind: ReferenceKind, id: &str, label: &str, words: &str) -> Option<Self> {
        let matched = match_name(label, words, 0)?;
        Some(Self {
            rank: matched.rank,
            row: ReferenceRow {
                reference: Reference {
                    kind,
                    id: id.to_owned(),
                    label: label.to_owned(),
                },
                detail: String::new(),
                label_ranges: matched.ranges,
                at: None,
                is_live: false,
                state: ReferenceState::Ready,
            },
        })
    }
}

impl Backend {
    /// What "@" offers for `words` in `group`, or in every group; `skip` rows of an open group were read before.
    pub async fn find_references(
        &self,
        words: String,
        group: Option<ReferenceGroup>,
        chat_id: Option<String>,
        skip: u32,
    ) -> ApiResult<ReferencePage> {
        if let Some(group) = group {
            let found = self.find_candidates(group, &words, chat_id.as_deref()).await?;
            let skip = usize::try_from(skip).unwrap_or(usize::MAX);
            let has_more = found.len() > skip.saturating_add(PAGE_ROWS);
            let rows = found.into_iter().skip(skip).take(PAGE_ROWS).map(|c| c.row).collect();
            return Ok(ReferencePage {
                sections: vec![ReferenceSection { group, rows }],
                has_more,
            });
        }
        let sections = if words.trim().is_empty() {
            self.list_groups(chat_id.as_deref()).await?
        } else {
            self.search_groups(&words, chat_id.as_deref()).await?
        };
        Ok(ReferencePage {
            sections,
            has_more: false,
        })
    }

    /// The newest things, then every group by name.
    async fn list_groups(&self, chat_id: Option<&str>) -> ApiResult<Vec<ReferenceSection>> {
        let recent = self.find_candidates(ReferenceGroup::Recent, "", chat_id).await?;
        let groups = ReferenceGroup::ALL.map(|group| ReferenceSection {
            group,
            rows: Vec::new(),
        });
        let recent = ReferenceSection {
            group: ReferenceGroup::Recent,
            rows: recent.into_iter().take(RECENT_ROWS).map(|c| c.row).collect(),
        };
        Ok(std::iter::once(recent)
            .filter(|s| !s.rows.is_empty())
            .chain(groups)
            .collect())
    }

    /// The best rows of every group that has any, the group with the best row first.
    async fn search_groups(&self, words: &str, chat_id: Option<&str>) -> ApiResult<Vec<ReferenceSection>> {
        let mut found = Vec::new();
        for group in ReferenceGroup::ALL {
            let candidates = self.find_candidates(group, words, chat_id).await?;
            if let Some(best) = candidates.first().map(|c| c.rank) {
                let rows = candidates.into_iter().take(GROUP_ROWS).map(|c| c.row).collect();
                found.push((best, ReferenceSection { group, rows }));
            }
        }
        found.sort_by_key(|(best, _)| *best);
        Ok(found.into_iter().map(|(_, section)| section).collect())
    }

    /// Everything in `group` whose name holds `words`, best first.
    async fn find_candidates(
        &self,
        group: ReferenceGroup,
        words: &str,
        chat_id: Option<&str>,
    ) -> ApiResult<Vec<Candidate>> {
        let mut found = match group {
            ReferenceGroup::Skills => self.find_skills(words).await?,
            ReferenceGroup::Tools => self.find_tools(words, chat_id).await?,
            _ => self.find_named(group.name_kinds(), words, chat_id).await?,
        };
        found.sort_by_key(|c| c.rank);
        if words.trim().is_empty() {
            found.sort_by_key(|c| Reverse(c.row.is_live));
        }
        Ok(found)
    }

    async fn find_skills(&self, words: &str) -> ApiResult<Vec<Candidate>> {
        let skills = self.list_skills().await?.into_iter().filter(|skill| skill.enabled);
        Ok(skills
            .filter_map(|skill| {
                let mut found = Candidate::find(ReferenceKind::Skill, &skill.id.0, &skill.name, words)?;
                found.row.detail = skill.description;
                Some(found)
            })
            .collect())
    }

    async fn find_tools(&self, words: &str, chat_id: Option<&str>) -> ApiResult<Vec<Candidate>> {
        let next = self.read_next_reply(chat_id.map(str::to_owned)).await?;
        let menu = self.list_chat_tools(&next).await?;
        let built_in = BUILT_IN_TOOLS.iter().filter_map(|tool| {
            let state = read_tool_state(tool, &menu)?;
            let mut found = Candidate::find(ReferenceKind::Tool, tool.key, tool.title, words)?;
            found.row.state = state;
            Some(found)
        });
        let apps = menu.servers.iter().filter_map(|server| {
            let state = read_app_state(server, menu.takes_tools)?;
            let mut found = Candidate::find(ReferenceKind::App, &server.name, &server.name, words)?;
            found.row.state = state;
            Some(found)
        });
        Ok(built_in.chain(apps).collect())
    }

    async fn find_named(
        &self,
        kinds: &'static [NameKind],
        words: &str,
        chat_id: Option<&str>,
    ) -> ApiResult<Vec<Candidate>> {
        let words = words.to_owned();
        let hits = self
            .store()
            .read_blocking(move |conn| find_names(conn, &words, kinds))
            .await?;
        let is_open_chat = |hit: &NameHit| hit.kind == NameKind::Chat && chat_id == Some(hit.id.as_str());
        Ok(hits
            .into_iter()
            .filter(|hit| !is_open_chat(hit))
            .map(|hit| self.make_named_row(hit))
            .collect())
    }

    fn make_named_row(&self, hit: NameHit) -> Candidate {
        let kind = match hit.kind {
            NameKind::Meeting => ReferenceKind::Meeting,
            NameKind::Chat => ReferenceKind::Chat,
            NameKind::File => ReferenceKind::File,
            NameKind::Entity => ReferenceKind::Entity,
        };
        Candidate {
            rank: hit.matched.rank,
            row: ReferenceRow {
                at: (hit.kind != NameKind::Entity).then_some(hit.at),
                is_live: hit.kind == NameKind::Meeting && self.inner.meeting_live.is_recording(&hit.id),
                reference: Reference {
                    kind,
                    id: hit.id,
                    label: hit.name,
                },
                detail: hit.sort,
                label_ranges: hit.matched.ranges,
                state: ReferenceState::Ready,
            },
        }
    }

    /// The text the model reads for the question `text`: `sent`, and those in People it names, in chat `chat_id`, and for the chat's own meeting while it records.
    pub(crate) async fn read_reference_context(
        &self,
        text: &str,
        sent: &[SentReference],
        chat_id: Option<&str>,
        own_meeting: Option<&MeetingId>,
    ) -> ApiResult<String> {
        let live = &self.inner.meeting_live;
        let mut references: Vec<Reference> = list_once(sent).into_iter().map(|one| one.reference.clone()).collect();
        let is_named = |id: &str| {
            references
                .iter()
                .any(|r| r.kind == ReferenceKind::Meeting && r.id == id)
        };
        if let Some(own) = own_meeting.filter(|own| live.is_recording(own.as_str()) && !is_named(own.as_str())) {
            references.push(Reference {
                kind: ReferenceKind::Meeting,
                id: own.0.clone(),
                label: String::new(),
            });
        }
        let tail = |id: &str, chars: usize| live.get_running_transcript(id, Some(chars));
        let usable = self.list_usable(&references, chat_id).await?;
        let is_usable = |one: &Reference| usable.contains(&(one.kind, one.id.clone()));
        let context = load_references(self.store(), &references, is_usable, tail).await?;
        let named = references.iter().filter(|one| one.kind == ReferenceKind::Entity);
        let named: Vec<EntityId> = named.map(|one| EntityId(one.id.clone())).collect();
        let text = text.to_owned();
        let people = self
            .store()
            .read_blocking(move |conn| list_named_entities(conn, &text, &named, MAX_NAMED_PEOPLE))
            .await?;
        let blocks = [context, make_named_people_text(&people)];
        Ok(blocks
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"))
    }

    /// The tools and apps the next reply in `chat_id` can use, by kind and id; none are read when `references` has none.
    async fn list_usable(
        &self,
        references: &[Reference],
        chat_id: Option<&str>,
    ) -> ApiResult<HashSet<(ReferenceKind, String)>> {
        if !references.iter().any(is_tool) {
            return Ok(HashSet::new());
        }
        let found = self.find_tools("", chat_id).await?.into_iter().map(|c| c.row);
        Ok(found
            .filter(|row| matches!(row.state, ReferenceState::Ready | ReferenceState::OffInTools))
            .map(|row| (row.reference.kind, row.reference.id))
            .collect())
    }

    /// Fills in what `page`'s references point to now: their sort, a name for one kept without, and whether it is gone.
    pub(crate) async fn mark_references(&self, page: &mut ChatMessagePage) -> ApiResult<()> {
        let mut shown: Vec<&mut ShownReference> = page.references_mut().collect();
        if shown.is_empty() {
            return Ok(());
        }
        let known = self
            .read_known(shown.iter().map(|one| one.sent.reference.clone()).collect())
            .await?;
        for one in &mut shown {
            let reference = &mut one.sent.reference;
            match known.get(&(reference.kind, reference.id.clone())) {
                Some(now) => {
                    one.sort.clone_from(&now.sort);
                    if reference.label.is_empty() {
                        reference.label.clone_from(&now.name);
                    }
                }
                None => one.is_deleted = true,
            }
        }
        Ok(())
    }

    /// Those of `references` that are still there, by kind and id.
    async fn read_known(&self, references: Vec<Reference>) -> ApiResult<HashMap<(ReferenceKind, String), KnownName>> {
        let is_among = |kind| references.iter().any(|one| one.kind == kind);
        let mut known = HashMap::new();
        let mut keep = |kind: ReferenceKind, id: String, name: String| {
            let sort = String::new();
            known.insert((kind, id), KnownName { name, sort });
        };
        for tool in BUILT_IN_TOOLS {
            keep(ReferenceKind::Tool, tool.key.to_owned(), tool.title.to_owned());
        }
        if is_among(ReferenceKind::App) {
            for server in self.get_mcp_settings().await?.servers {
                keep(ReferenceKind::App, server.row.name.clone(), server.row.name);
            }
        }
        if is_among(ReferenceKind::Skill) {
            for skill in self.list_skills().await? {
                keep(ReferenceKind::Skill, skill.id.0, skill.name);
            }
        }
        let read = self
            .store()
            .read_blocking(move |conn| {
                let mut found = Vec::new();
                for one in references {
                    let Some(kind) = to_name_kind(one.kind) else { continue };
                    if let Some(now) = read_name(conn, kind, &one.id)? {
                        found.push(((one.kind, one.id), now));
                    }
                }
                Ok(found)
            })
            .await?;
        known.extend(read);
        Ok(known)
    }

    /// The files among `sent`, as the attachments they are sent as; one that is gone is left to the context to say.
    pub(crate) async fn list_reference_files(&self, sent: &[SentReference]) -> ApiResult<Vec<ChatAttachment>> {
        let files: Vec<(String, bool)> = list_once(sent)
            .into_iter()
            .filter(|one| one.reference.kind == ReferenceKind::File)
            .map(|one| (one.reference.id.clone(), one.send_whole))
            .collect();
        if files.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self
            .store()
            .read_blocking(move |conn| {
                let mut found = Vec::new();
                for (path, send_whole) in files {
                    if let Some(file) = get_knowledge_file(conn, &path)? {
                        found.push(ChatAttachment {
                            path,
                            media_type: file.media_type,
                            filename: file.name,
                            send_whole,
                            ..ChatAttachment::default()
                        });
                    }
                }
                Ok(found)
            })
            .await?)
    }
}

/// `sent` with each thing once, as it was first named, however often it was.
fn list_once(sent: &[SentReference]) -> Vec<&SentReference> {
    let mut seen = HashSet::new();
    sent.iter()
        .filter(|one| seen.insert((one.reference.kind, one.reference.id.as_str())))
        .collect()
}

/// What a reference is found by name as; none for skills, tools and apps, which have their own lists.
const fn to_name_kind(kind: ReferenceKind) -> Option<NameKind> {
    match kind {
        ReferenceKind::Meeting => Some(NameKind::Meeting),
        ReferenceKind::Entity => Some(NameKind::Entity),
        ReferenceKind::File => Some(NameKind::File),
        ReferenceKind::Chat => Some(NameKind::Chat),
        ReferenceKind::Skill | ReferenceKind::Tool | ReferenceKind::App => None,
    }
}

/// Whether the reply can use `tool`; None when this Mac doesn't have it.
fn read_tool_state(tool: &NamedTool, menu: &ChatToolsMenu) -> Option<ReferenceState> {
    let now = menu.find_tool(tool.key)?;
    let is_web_search = tool.key == WEB_SEARCH_TOOL;
    Some(match now {
        BuiltInTool {
            available: true,
            on: true,
            ..
        } => ReferenceState::Ready,
        _ if tool.key == MEMORY_TOOL && !now.on => ReferenceState::MemoryOff,
        BuiltInTool { available: true, .. } => ReferenceState::OffInTools,
        _ if is_web_search => ReferenceState::ModelHasNoWebSearch,
        _ if !menu.takes_tools => ReferenceState::ModelTakesNoTools,
        _ if tool.key == IMAGE_TOOL => ReferenceState::NeedsImageModel,
        _ => return None,
    })
}

/// Whether the reply can use the app `server`; None while it is switched off.
fn read_app_state(server: &McpServerTools, takes_tools: bool) -> Option<ReferenceState> {
    Some(match server.status {
        McpServerStatus::Off => return None,
        _ if !takes_tools => ReferenceState::ModelTakesNoTools,
        McpServerStatus::Connected if server.is_off() => ReferenceState::OffInTools,
        McpServerStatus::Connected => ReferenceState::Ready,
        McpServerStatus::Connecting | McpServerStatus::Offline | McpServerStatus::NotConnected => {
            ReferenceState::NotConnected
        }
    })
}

/// `sent` with each place moved as `typed` became `kept`; one that no longer holds its label is left without a place.
pub(crate) fn place_references(sent: &[SentReference], typed: &str, kept: &str) -> ApiResult<Vec<SentReference>> {
    if list_once(sent).len() > MAX_REFERENCES {
        return Err(ApiError::new(
            "invalid_input",
            format!("A message can name at most {MAX_REFERENCES} things"),
        ));
    }
    let trimmed = typed.len() - typed.trim_start().len();
    let place = |one: &SentReference| {
        let range = one.range?;
        let moved = TextRange {
            start: range.start.checked_sub(trimmed)?,
            end: range.end.checked_sub(trimmed)?,
        };
        (kept.get(moved.start..moved.end) == Some(one.reference.label.as_str())).then_some(moved)
    };
    Ok(sent
        .iter()
        .map(|one| SentReference {
            range: place(one),
            ..one.clone()
        })
        .collect())
}

/// What a message's parts name to use: its tools and apps.
pub(crate) fn list_named_tools(parts: &[Value]) -> Vec<Reference> {
    let named = parts.iter().flat_map(read_references);
    named.filter(is_tool).collect()
}

/// Whether it is one of the app's own tools or a connected app.
const fn is_tool(reference: &Reference) -> bool {
    matches!(reference.kind, ReferenceKind::Tool | ReferenceKind::App)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(label: &str, start: usize) -> SentReference {
        SentReference {
            reference: Reference {
                kind: ReferenceKind::Meeting,
                id: "m1".into(),
                label: label.into(),
            },
            range: Some(TextRange {
                start,
                end: start + label.len(),
            }),
            send_whole: false,
        }
    }

    /// A key held back before a name moves it: the reference stays, without a place.
    #[test]
    fn a_reference_keeps_its_place_or_stays_beside_the_text() {
        let typed = "  Zoë: read Atlas";
        let placed =
            place_references(&[sent("Atlas", typed.find("Atlas").unwrap())], typed, "Zoë: read Atlas").unwrap();
        let range = placed[0].range.unwrap();
        assert_eq!(&"Zoë: read Atlas"[range.start..range.end], "Atlas");
        let moved = place_references(&placed, "Zoë: read Atlas", "Zoë: [key] Atlas").unwrap();
        assert_eq!(moved[0].range, None);
        assert_eq!(moved[0].reference.id, "m1");
    }

    /// Named twice, it is read once and counts once towards the message's files.
    #[test]
    fn a_thing_named_twice_is_sent_once() {
        assert_eq!(list_once(&[sent("Atlas", 0), sent("Atlas", 9)]).len(), 1);
    }

    #[tokio::test]
    async fn groups_follow_their_best_row() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        backend
            .store()
            .write_blocking(|conn| {
                conn.execute_batch(
                    "INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m1', 'Todos retro', 9, 9);",
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let page = backend.find_references("to-dos".into(), None, None, 0).await.unwrap();
        assert_eq!(page.sections[0].group, ReferenceGroup::Tools);
        assert_eq!(page.sections[0].rows[0].reference.id, "roci_todo");
        let page = backend.find_references("todos r".into(), None, None, 0).await.unwrap();
        assert_eq!(page.sections.len(), 1);
        assert_eq!(page.sections[0].rows[0].reference.label, "Todos retro");
        let browse = backend.find_references(String::new(), None, None, 0).await.unwrap();
        assert_eq!(browse.sections[0].rows[0].reference.id, "m1");
        assert_eq!(browse.sections.len(), 1 + ReferenceGroup::ALL.len());
    }

    /// A message saved before references kept only ids: it reads with today's names, and says what is gone.
    #[tokio::test]
    async fn a_saved_message_shows_what_its_references_are_now() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        backend
            .store()
            .write_blocking(|conn| {
                conn.execute_batch(
                    r#"INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m1', 'Kickoff', 9, 9);
                    INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Chat', 9, 9);
                    INSERT INTO chat_messages (id, chat_id, seq, role, data, created_at) VALUES ('q', 'c1', 0, 'user',
                    '{"parts":[{"type":"text","text":"What?"},{"type":"data-meetings","data":{"ids":["m1","gone"]}}]}', 9);"#,
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let mut page = backend.get_chat_messages("c1".into(), None, 10).await.unwrap();
        let shown: Vec<_> = page
            .references_mut()
            .map(|one| (one.sent.reference.label.clone(), one.is_deleted))
            .collect();
        assert_eq!(shown, [("Kickoff".to_owned(), false), (String::new(), true)]);
    }
}
