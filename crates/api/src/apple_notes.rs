//! Apple Notes: each meeting's note kept up to date as the meeting changes (Settings › Integrations), and notes opened.

use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;
use roci_core::integrations::apple_notes::NotesWriter;
use roci_core::meetings::MeetingId;
use roci_core::meetings::records::find_meeting;
use roci_core::settings::integrations::{IntegrationKind, read_integration};
use roci_core::settings::values::read_setting_values;
use roci_core::store::Store;

use crate::{ApiError, ApiResult, Backend};

/// Writes a meeting's note whenever the meeting changes, one at a time, while the switch is on.
pub(crate) fn follow_meetings(store: &Store, notes: &NotesWriter) {
    let mut events = store.events().subscribe_events();
    let (store, notes) = (store.clone(), notes.clone());
    tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(Event::MeetingUpdated { meeting_id }) => {
                    if let Err(error) = sync_meeting(&store, &notes, MeetingId(meeting_id)).await {
                        tracing::warn!("meeting not saved to Apple Notes: {error}");
                    }
                }
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
}

async fn sync_meeting(store: &Store, notes: &NotesWriter, id: MeetingId) -> roci_core::Result<()> {
    let found = store
        .read_blocking(move |conn| {
            let settings = read_setting_values(conn)?;
            let setting = read_integration(&settings, IntegrationKind::AppleNotes);
            if !setting.enabled {
                return Ok(None);
            }
            Ok(find_meeting(conn, &id)?.map(|meeting| (meeting, setting)))
        })
        .await?;
    if let Some((meeting, setting)) = found {
        notes.sync_meeting(&meeting, &setting).await?;
    }
    Ok(())
}

impl Backend {
    /// Opens a note in Apple Notes.
    pub async fn show_apple_note(&self, id: String) -> ApiResult<()> {
        let notes = self
            .inner
            .notes
            .as_ref()
            .ok_or_else(|| ApiError::unavailable("no Apple Notes on this device"))?;
        Ok(notes.show_note(id).await?)
    }
}
