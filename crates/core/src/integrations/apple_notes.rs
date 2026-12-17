//! Apple Notes (ADR 0032): what Roci writes there, and when. Notes are Markdown rendered for Notes (`render`), written to
//! the app's folder through [`NotesStore`], which the Mac app implements (Automation). Each is remembered with the content
//! Notes returned, so a later write finds it again and never replaces one the user edited.

mod render;

use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, Row};
use sha2::{Digest, Sha256};

pub use render::render_note;

use crate::meetings::MeetingId;
use crate::meetings::export::{ExportFormat, ExportPart, NoteHeadings, export_meeting, read_meeting_content};
use crate::meetings::records::{MeetingDetail, MeetingPhase};
use crate::settings::integrations::IntegrationSetting;
use crate::store::Store;
use crate::{Error, Result};

/// A note as Notes has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: String,
    pub title: String,
    /// Its words, without formatting.
    pub text: String,
}

/// How a meeting's note is worded, in the user's language and locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteWording {
    pub headings: NoteHeadings,
    /// The meeting's date and time.
    pub date: String,
    /// The link back to the meeting.
    pub open_link: String,
}

/// Reads and writes Apple Notes. Calls block until Notes answers; one that can't be used errs.
pub trait NotesStore: Send + Sync {
    /// Whether Notes may be used, asking the user while undecided.
    fn request_access(&self) -> Result<bool>;
    /// Every note but locked and deleted ones.
    fn list_notes(&self) -> Result<Vec<Note>>;
    /// The note; None when it is gone or locked.
    fn read_note(&self, id: &str) -> Result<Option<Note>>;
    /// The note's content as Notes returns it; None when it is gone or locked.
    fn read_body(&self, id: &str) -> Result<Option<String>>;
    /// A new note in `folder`, made when missing; its id.
    fn create_note(&self, folder: &str, html: &str) -> Result<String>;
    /// Replaces a note's content.
    fn replace_note(&self, id: &str, html: &str) -> Result<()>;
    /// Shows the note in Notes.
    fn show_note(&self, id: &str) -> Result<()>;
    fn word_note(&self, meeting_id: &str, created_at: i64) -> NoteWording;
}

/// What became of a write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteWrite {
    Saved {
        id: String,
    },
    /// The user edited the note since: it was left as it is.
    Edited {
        id: String,
    },
    /// The user deleted the note.
    Deleted,
}

/// A note Roci wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NoteRecord {
    note_id: String,
    meeting_id: Option<MeetingId>,
    /// Of the content sent: the same again needs no write.
    sent_hash: String,
    /// Of the content Notes returned: another means the user edited it.
    body_hash: String,
}

impl NoteRecord {
    fn read_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            note_id: row.get(0)?,
            meeting_id: row.get(1)?,
            sent_hash: row.get(2)?,
            body_hash: row.get(3)?,
        })
    }
}

/// Writes the app's notes and remembers them.
#[derive(Clone)]
pub struct NotesWriter {
    store: Store,
    notes: Arc<dyn NotesStore>,
    /// The folder they go to: the app's name.
    folder: String,
}

impl NotesWriter {
    pub fn new(store: Store, notes: Arc<dyn NotesStore>, folder: String) -> Self {
        Self { store, notes, folder }
    }

    pub async fn request_access(&self) -> Result<bool> {
        self.call(|notes| notes.request_access()).await
    }

    pub async fn list_notes(&self) -> Result<Vec<Note>> {
        self.call(|notes| notes.list_notes()).await
    }

    pub async fn read_note(&self, id: String) -> Result<Option<Note>> {
        self.call(move |notes| notes.read_note(&id)).await
    }

    pub async fn show_note(&self, id: String) -> Result<()> {
        self.call(move |notes| notes.show_note(&id)).await
    }

    pub async fn create_note(&self, title: &str, markdown: &str) -> Result<NoteWrite> {
        self.write_new(None, render_note(title, markdown)).await
    }

    /// Replaces a note Roci wrote; None when it wrote none by that id.
    pub async fn update_note(&self, id: &str, title: &str, markdown: &str) -> Result<Option<NoteWrite>> {
        let id = id.to_owned();
        let Some(record) = self
            .store
            .read_blocking(move |conn| find_record(conn, "note_id", &id))
            .await?
        else {
            return Ok(None);
        };
        self.replace(record, render_note(title, markdown)).await.map(Some)
    }

    /// Writes the meeting's note: the one it has, else a new one (always, when `new`).
    pub async fn save_meeting(&self, meeting: &MeetingDetail, new: bool) -> Result<NoteWrite> {
        let html = self.render_meeting(meeting).await?;
        match self.find_meeting_record(&meeting.id).await? {
            Some(record) if !new => match self.replace(record, html.clone()).await? {
                NoteWrite::Deleted => self.write_new(Some(meeting.id.clone()), html).await,
                written => Ok(written),
            },
            _ => self.write_new(Some(meeting.id.clone()), html).await,
        }
    }

    /// Keeps the meeting's note as the meeting is now; None when there was nothing to write. A note the user deleted
    /// isn't made again.
    pub async fn sync_meeting(
        &self,
        meeting: &MeetingDetail,
        setting: &IntegrationSetting,
    ) -> Result<Option<NoteWrite>> {
        if !is_synced(meeting, setting) {
            return Ok(None);
        }
        let html = self.render_meeting(meeting).await?;
        let record = self.find_meeting_record(&meeting.id).await?;
        if record.as_ref().is_some_and(|record| record.sent_hash == hash(&html)) {
            return Ok(None);
        }
        if !self.request_access().await? {
            return Err(Error::Unavailable("access to Notes is off".into()));
        }
        match record {
            Some(record) => self.replace(record, html).await.map(Some),
            None => self.write_new(Some(meeting.id.clone()), html).await.map(Some),
        }
    }

    async fn find_meeting_record(&self, id: &MeetingId) -> Result<Option<NoteRecord>> {
        let id = id.0.clone();
        self.store
            .read_blocking(move |conn| find_record(conn, "meeting_id", &id))
            .await
    }

    async fn render_meeting(&self, meeting: &MeetingDetail) -> Result<String> {
        let (id, created_at) = (meeting.id.0.clone(), meeting.created_at);
        let wording = self.call(move |notes| Ok(notes.word_note(&id, created_at))).await?;
        let content = read_meeting_content(meeting, &wording.headings);
        let body = export_meeting(&content, &wording.headings, ExportFormat::Markdown, ExportPart::All);
        // The export opens with the title as its heading, which the note's own title replaces.
        let body = body.split_once('\n').map_or("", |(_, rest)| rest);
        let markdown = format!("{} · {}\n{body}", wording.date, wording.open_link);
        Ok(render_note(&meeting.title, &markdown))
    }

    async fn write_new(&self, meeting_id: Option<MeetingId>, html: String) -> Result<NoteWrite> {
        let (folder, sent_hash) = (self.folder.clone(), hash(&html));
        let note_id = self.call(move |notes| notes.create_note(&folder, &html)).await?;
        self.remember(note_id, meeting_id, sent_hash).await
    }

    async fn replace(&self, record: NoteRecord, html: String) -> Result<NoteWrite> {
        let id = record.note_id.clone();
        let Some(body) = self.call(move |notes| notes.read_body(&id)).await? else {
            return Ok(NoteWrite::Deleted);
        };
        if hash(&body) != record.body_hash {
            return Ok(NoteWrite::Edited { id: record.note_id });
        }
        let (id, sent_hash) = (record.note_id.clone(), hash(&html));
        self.call(move |notes| notes.replace_note(&id, &html)).await?;
        self.remember(record.note_id, record.meeting_id, sent_hash).await
    }

    /// Keeps the note just written, with its content as Notes now returns it.
    async fn remember(&self, id: String, meeting_id: Option<MeetingId>, sent_hash: String) -> Result<NoteWrite> {
        let note_id = id.clone();
        let body = self
            .call(move |notes| notes.read_body(&note_id))
            .await?
            .unwrap_or_default();
        let record = NoteRecord {
            note_id: id.clone(),
            meeting_id,
            sent_hash,
            body_hash: hash(&body),
        };
        self.store
            .write_blocking(move |conn| save_record(conn, &record))
            .await?;
        Ok(NoteWrite::Saved { id })
    }

    /// Runs `work` where it may block.
    async fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn NotesStore) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let notes = Arc::clone(&self.notes);
        tokio::task::spawn_blocking(move || work(notes.as_ref())).await?
    }
}

/// Synced while the switch is on, once the meeting's work is over, when it was made after the switch went on.
fn is_synced(meeting: &MeetingDetail, setting: &IntegrationSetting) -> bool {
    setting.enabled
        && setting.since.is_none_or(|since| meeting.created_at >= since)
        && matches!(
            meeting.status.phase(),
            MeetingPhase::Ready | MeetingPhase::Failed { .. }
        )
        && (meeting.summary.is_some() || meeting.transcript.is_some())
}

fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

/// The record whose `column` is `value`.
fn find_record(conn: &Connection, column: &'static str, value: &str) -> Result<Option<NoteRecord>> {
    Ok(conn
        .query_row(
            &format!("SELECT note_id, meeting_id, sent_hash, body_hash FROM apple_notes WHERE {column} = ?1"),
            [value],
            NoteRecord::read_row,
        )
        .optional()?)
}

/// Keeps a note's record; a meeting has one, its newest.
fn save_record(conn: &Connection, record: &NoteRecord) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO apple_notes (note_id, meeting_id, sent_hash, body_hash) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![record.note_id, record.meeting_id, record.sent_hash, record.body_hash],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use parking_lot::Mutex;

    use super::*;
    use crate::meetings;
    use crate::meetings::records::{MeetingCreateInput, MeetingStatus, get_meeting, set_meeting_status};
    use crate::search::testing::open_test_store;
    use crate::transcription::format::make_stored_transcript;
    use crate::transcription::types::{TranscriptResult, TranscriptSegment};

    /// Notes in memory: each note's content by id.
    #[derive(Default)]
    struct FakeNotes(Mutex<Vec<(String, Option<String>)>>);

    impl NotesStore for FakeNotes {
        fn request_access(&self) -> Result<bool> {
            Ok(true)
        }
        fn list_notes(&self) -> Result<Vec<Note>> {
            Ok(Vec::new())
        }
        fn read_note(&self, _id: &str) -> Result<Option<Note>> {
            Ok(None)
        }
        fn read_body(&self, id: &str) -> Result<Option<String>> {
            Ok(self
                .0
                .lock()
                .iter()
                .find(|(held, _)| held == id)
                .and_then(|(_, body)| body.clone()))
        }
        fn create_note(&self, _folder: &str, html: &str) -> Result<String> {
            let mut notes = self.0.lock();
            let id = format!("n{}", notes.len() + 1);
            notes.push((id.clone(), Some(html.to_owned())));
            Ok(id)
        }
        fn replace_note(&self, id: &str, html: &str) -> Result<()> {
            self.set(id, Some(html));
            Ok(())
        }
        fn show_note(&self, _id: &str) -> Result<()> {
            Ok(())
        }
        fn word_note(&self, meeting_id: &str, _created_at: i64) -> NoteWording {
            NoteWording {
                headings: NoteHeadings {
                    summary: "Summary".into(),
                    key_points: "Key points".into(),
                    decisions: "Decisions".into(),
                    action_items: "Action items".into(),
                    next_steps: "Next steps".into(),
                    chapters: "Chapters".into(),
                    transcript: "Transcript".into(),
                },
                date: "19 November 2026".into(),
                open_link: format!("[Open](app://meeting/{meeting_id})"),
            }
        }
    }

    impl FakeNotes {
        fn set(&self, id: &str, body: Option<&str>) {
            for (held, content) in self.0.lock().iter_mut().filter(|(held, _)| held == id) {
                *content = body.map(str::to_owned);
                debug_assert_eq!(held, id);
            }
        }
        fn body(&self, id: &str) -> String {
            self.read_body(id).unwrap().unwrap()
        }
        fn count(&self) -> usize {
            self.0.lock().len()
        }
    }

    const ON: IntegrationSetting = IntegrationSetting {
        enabled: true,
        since: Some(1_000),
        list_id: None,
    };

    async fn start() -> (Store, Arc<FakeNotes>, NotesWriter) {
        let store = open_test_store();
        let mut said = [("Ship", 0.0), ("<Friday>?", 1.0), ("Yes", 2.0)].map(|(text, at)| {
            let mut segment = TranscriptSegment::new(text, at, at + 1.0);
            segment.speaker = Some("You".into());
            segment
        });
        said[2].speaker = Some("Others".into());
        let result = TranscriptResult {
            text: String::new(),
            segments: said.to_vec(),
            words: Vec::new(),
        };
        let input = MeetingCreateInput {
            id: "m1".into(),
            title: "Pricing".into(),
            status: "ready".into(),
            input_source: None,
            recording_filename: None,
            calendar_event_id: None,
            calendar_meta: None,
            created_at: Some(2_000),
            transcript: Some(make_stored_transcript(&result, None).unwrap()),
        };
        meetings::create_meeting(&store, input).await.unwrap();
        // Its transcript left it waiting for a summary.
        store
            .write_blocking(|conn| set_meeting_status(conn, &"m1".into(), &MeetingStatus::at("ready")))
            .await
            .unwrap();
        let notes = Arc::new(FakeNotes::default());
        let writer = NotesWriter::new(store.clone(), notes.clone(), "App".into());
        (store, notes, writer)
    }

    async fn read(store: &Store) -> MeetingDetail {
        store
            .read_blocking(|conn| get_meeting(conn, &"m1".into()))
            .await
            .unwrap()
    }

    async fn rename(store: &Store, title: &str) -> MeetingDetail {
        meetings::rename_meeting(store, "m1".into(), title.into())
            .await
            .unwrap();
        read(store).await
    }

    #[tokio::test]
    async fn a_meeting_is_written_once_then_only_when_it_changes() {
        let (store, notes, writer) = start().await;
        let meeting = read(&store).await;
        let off = IntegrationSetting { enabled: false, ..ON };
        let later = IntegrationSetting {
            since: Some(3_000),
            ..ON
        };
        assert_eq!(writer.sync_meeting(&meeting, &off).await.unwrap(), None);
        assert_eq!(writer.sync_meeting(&meeting, &later).await.unwrap(), None);

        let saved = Some(NoteWrite::Saved { id: "n1".into() });
        assert_eq!(writer.sync_meeting(&meeting, &ON).await.unwrap(), saved);
        assert_eq!(
            notes.body("n1"),
            "<h1>Pricing</h1>\n<p>19 November 2026 · <a href=\"app://meeting/m1\">Open</a></p>\n\
             <div><br></div>\n<h2>Transcript</h2>\n\
             <p><strong>You</strong></p>\n<p>Ship &lt;Friday&gt;?</p>\n\
             <div><br></div>\n<p><strong>Others</strong></p>\n<p>Yes</p>\n"
        );
        assert_eq!(writer.sync_meeting(&meeting, &ON).await.unwrap(), None);
        let renamed = rename(&store, "Prices").await;
        assert_eq!(writer.sync_meeting(&renamed, &ON).await.unwrap(), saved);
        assert!(notes.body("n1").starts_with("<h1>Prices</h1>"));
        assert_eq!(notes.count(), 1);
    }

    #[tokio::test]
    async fn an_edited_note_is_left_alone_and_a_deleted_one_comes_back_only_when_asked() {
        let (store, notes, writer) = start().await;
        let meeting = read(&store).await;
        writer.sync_meeting(&meeting, &ON).await.unwrap();
        notes.set("n1", Some("mine"));
        let renamed = rename(&store, "Prices").await;
        let edited = NoteWrite::Edited { id: "n1".into() };
        assert_eq!(writer.sync_meeting(&renamed, &ON).await.unwrap(), Some(edited.clone()));
        assert_eq!(writer.save_meeting(&renamed, false).await.unwrap(), edited);
        assert_eq!(notes.body("n1"), "mine");
        let second = NoteWrite::Saved { id: "n2".into() };
        assert_eq!(writer.save_meeting(&renamed, true).await.unwrap(), second);

        notes.set("n2", None);
        let again = rename(&store, "Price list").await;
        assert_eq!(
            writer.sync_meeting(&again, &ON).await.unwrap(),
            Some(NoteWrite::Deleted)
        );
        assert_eq!(notes.count(), 2);
        let third = NoteWrite::Saved { id: "n3".into() };
        assert_eq!(writer.save_meeting(&again, false).await.unwrap(), third);
    }

    #[tokio::test]
    async fn only_notes_the_app_wrote_are_updated() {
        let (_store, notes, writer) = start().await;
        let saved = NoteWrite::Saved { id: "n1".into() };
        assert_eq!(writer.create_note("Plan", "One").await.unwrap(), saved);
        assert_eq!(writer.update_note("n1", "Plan", "Two").await.unwrap(), Some(saved));
        assert_eq!(notes.body("n1"), "<h1>Plan</h1>\n<p>Two</p>\n");
        assert_eq!(writer.update_note("theirs", "Plan", "Two").await.unwrap(), None);
    }
}
