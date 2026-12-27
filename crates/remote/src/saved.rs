//! What this device keeps of the computer's for while it can't be reached: a copy, so one that can't be read is missing.

use std::path::{Path, PathBuf};
use std::sync::Weak;

use roci_link::{LinkState, Refusal};
use roci_wire::{
    ApiError, ApiEvent, ChatIndexRow, ChatMessagePage, ChatThread, DictationPage, Event, ItemFilter, ItemKind,
    Personalization, RecognitionBoost, SessionItem, SettingKey, VocabularyTerm,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::fs;
use tokio::sync::{Mutex, watch};

use crate::calls::{get_chat, get_chat_messages, get_personalization, list_dictations, list_items};
use crate::remote::Remote;
use crate::speech::DeviceSpeech;

/// How much is kept: the chats listed, those of them that open, the messages of each, and the dictations.
const LISTED_CHATS: u32 = 50;
const OPENABLE_CHATS: usize = 20;
const KEPT_MESSAGES: u32 = 30;
const KEPT_DICTATIONS: u32 = 100;

const CHATS_FILE: &str = "chats.json";
const DICTATIONS_FILE: &str = "dictations.json";
const PERSONALIZATION_FILE: &str = "personalization.json";
const CHAT_PREFIX: &str = "chat-";

/// A chat that opens without the computer.
#[derive(Serialize, Deserialize)]
struct SavedChat {
    thread: ChatThread,
    latest: ChatMessagePage,
}

impl SavedChat {
    /// Nothing the list shows of the chat has changed since it was saved.
    fn is_current(&self, row: &ChatIndexRow) -> bool {
        self.thread.last_message_at == row.last_message_at && self.thread.title == row.title
    }
}

/// The saved items, each a file in a folder the app gives.
pub(crate) struct Saved {
    folder: PathBuf,
    /// False once closed: nothing more is saved, or kept of its vocabulary, for a computer this device left.
    is_open: Mutex<bool>,
}

impl Saved {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            is_open: Mutex::new(true),
        }
    }

    /// The saved answer to a call; None when nothing saved answers it. Only first pages are kept.
    pub(crate) async fn find_answer(&self, method: &str, arguments: &Value) -> Option<Value> {
        let answer = match method {
            list_items::NAME => {
                let list_items::Arguments { before, filter, .. } =
                    list_items::Arguments::deserialize(arguments).ok()?;
                let is_all_chats =
                    filter.kind == Some(ItemKind::Chat) && filter.since.is_none() && filter.until.is_none();
                if before.is_some() || !is_all_chats {
                    return None;
                }
                serde_json::to_value(self.read::<Vec<SessionItem>>(CHATS_FILE).await?)
            }
            get_chat::NAME => {
                let get_chat::Arguments { id } = get_chat::Arguments::deserialize(arguments).ok()?;
                serde_json::to_value(self.read_chat(&id).await?.thread)
            }
            get_chat_messages::NAME => {
                let asked = get_chat_messages::Arguments::deserialize(arguments).ok()?;
                if asked.before_seq.is_some() {
                    return None;
                }
                serde_json::to_value(self.read_chat(&asked.id).await?.latest)
            }
            list_dictations::NAME => {
                let asked = list_dictations::Arguments::deserialize(arguments).ok()?;
                if asked.cursor.is_some() {
                    return None;
                }
                serde_json::to_value(self.read::<DictationPage>(DICTATIONS_FILE).await?)
            }
            get_personalization::NAME => {
                serde_json::to_value(self.read::<Personalization>(PERSONALIZATION_FILE).await?)
            }
            _ => return None,
        };
        answer.ok()
    }

    /// Saves no more, and takes the computer's vocabulary out of `speech`. What is saved stays for its next turn.
    pub(crate) async fn close(&self, speech: Option<&DeviceSpeech>) {
        let mut is_open = self.is_open.lock().await;
        if std::mem::replace(&mut *is_open, false)
            && let Some(speech) = speech
        {
            speech.keep_vocabulary(Vec::new(), RecognitionBoost::Normal).await;
        }
    }

    /// Closes, then removes every saved item. The folder stays, with the protection the app gave it.
    pub(crate) async fn erase(&self, speech: Option<&DeviceSpeech>) {
        self.close(speech).await;
        self.remove_files(|_| true).await;
    }

    /// Gives `speech` the computer's vocabulary as last saved, or none, in place of another computer's.
    pub(crate) async fn restore_vocabulary(&self, speech: &DeviceSpeech) {
        let (vocabulary, boost) = match self.read::<Personalization>(PERSONALIZATION_FILE).await {
            Some(saved) => (saved.vocabulary, saved.recognition_boost),
            None => (Vec::new(), RecognitionBoost::Normal),
        };
        self.keep_vocabulary(speech, vocabulary, boost).await;
    }

    /// Keeps the computer's vocabulary in `speech` while it is the open one: a late answer never replaces another's.
    async fn keep_vocabulary(&self, speech: &DeviceSpeech, vocabulary: Vec<VocabularyTerm>, boost: RecognitionBoost) {
        let is_open = self.is_open.lock().await;
        if *is_open {
            speech.keep_vocabulary(vocabulary, boost).await;
        }
    }

    async fn read_chat(&self, id: &str) -> Option<SavedChat> {
        self.read(&name_chat_file(id)).await
    }

    async fn read<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let bytes = fs::read(self.folder.join(name)).await.ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    /// Writes beside the file, then puts it in place, so it is never half written.
    async fn write(&self, name: &str, item: &impl Serialize) {
        let is_open = self.is_open.lock().await;
        let Ok(bytes) = serde_json::to_vec(item) else { return };
        let partial = self.folder.join(format!("{name}.partial"));
        if *is_open && fs::write(&partial, bytes).await.is_ok() {
            let _ = fs::rename(&partial, self.folder.join(name)).await;
        }
    }

    async fn remove_files(&self, is_gone: impl Fn(&str) -> bool) {
        let Ok(mut files) = fs::read_dir(&self.folder).await else {
            return;
        };
        while let Ok(Some(file)) = files.next_entry().await {
            if file.file_name().to_str().is_some_and(&is_gone) {
                let _ = fs::remove_file(file.path()).await;
            }
        }
    }

    /// Saves the list of chats and the latest of them: `changed`, and those that aren't as the list has them.
    async fn save_chats(&self, remote: &Remote, changed: Option<&str>) -> Result<(), ApiError> {
        let asked = list_items::Arguments {
            before: None,
            limit: LISTED_CHATS,
            filter: ItemFilter {
                kind: Some(ItemKind::Chat),
                ..ItemFilter::default()
            },
        };
        let items: Vec<SessionItem> = remote.ask(list_items::NAME, &asked).await?;
        self.write(CHATS_FILE, &items).await;
        let openable: Vec<&ChatIndexRow> = items
            .iter()
            .filter_map(|item| item.chat.as_ref())
            .take(OPENABLE_CHATS)
            .collect();
        let kept: Vec<String> = openable.iter().map(|row| name_chat_file(&row.id)).collect();
        self.remove_files(|name| name.starts_with(CHAT_PREFIX) && !kept.iter().any(|kept| kept == name))
            .await;
        for row in openable {
            let is_current = self.read_chat(&row.id).await.is_some_and(|chat| chat.is_current(row));
            if changed == Some(row.id.as_str()) || !is_current {
                self.save_chat(remote, &row.id).await?;
            }
        }
        Ok(())
    }

    async fn save_chat(&self, remote: &Remote, id: &str) -> Result<(), ApiError> {
        let thread = remote
            .ask(get_chat::NAME, &get_chat::Arguments { id: id.into() })
            .await?;
        let asked = get_chat_messages::Arguments {
            id: id.into(),
            before_seq: None,
            limit: KEPT_MESSAGES,
        };
        let page: ChatMessagePage = remote.ask(get_chat_messages::NAME, &asked).await?;
        // The older ones aren't here to load.
        let latest = ChatMessagePage {
            has_older: false,
            ..page
        };
        self.write(&name_chat_file(id), &SavedChat { thread, latest }).await;
        Ok(())
    }

    async fn save_dictations(&self, remote: &Remote) -> Result<(), ApiError> {
        let asked = list_dictations::Arguments {
            cursor: None,
            limit: KEPT_DICTATIONS,
        };
        let page: DictationPage = remote.ask(list_dictations::NAME, &asked).await?;
        self.write(DICTATIONS_FILE, &DictationPage { next: None, ..page }).await;
        Ok(())
    }

    /// Saves the computer's personalization, whose vocabulary this device's own dictations use too.
    async fn save_personalization(&self, remote: &Remote) -> Result<(), ApiError> {
        let personalization: Personalization = remote
            .ask(get_personalization::NAME, &get_personalization::Arguments {})
            .await?;
        self.write(PERSONALIZATION_FILE, &personalization).await;
        if let Some(speech) = remote.speech() {
            let Personalization {
                vocabulary,
                recognition_boost,
                ..
            } = personalization;
            self.keep_vocabulary(speech, vocabulary, recognition_boost).await;
        }
        Ok(())
    }

    async fn save_all(&self, remote: &Remote) -> Result<(), ApiError> {
        self.save_chats(remote, None).await?;
        self.save_dictations(remote).await?;
        self.save_personalization(remote).await
    }

    /// Saves again what `event` says has changed.
    async fn save_change(&self, remote: &Remote, event: ApiEvent) -> Result<(), ApiError> {
        match event {
            ApiEvent::Lagged { .. } => self.save_all(remote).await,
            ApiEvent::Core { event } => match event {
                Event::ChatSaved { session_id } | Event::ChatDeleted { session_id } => {
                    self.save_chats(remote, Some(&session_id)).await
                }
                Event::DictationSaved { .. } | Event::DictationDeleted { .. } => self.save_dictations(remote).await,
                Event::SettingChanged {
                    key: SettingKey::Personalization,
                } => self.save_personalization(remote).await,
                _ => Ok(()),
            },
            _ => Ok(()),
        }
    }
}

/// The file chat `id` is saved in; an id is never a path.
fn name_chat_file(id: &str) -> String {
    let name = Path::new(id).file_name().unwrap_or_default().to_string_lossy();
    format!("{CHAT_PREFIX}{name}.json")
}

/// Keeps the saved items as the computer has them for as long as `remote` is held, and erases them once it is unpaired.
pub(crate) async fn follow_computer(remote: Weak<Remote>, mut state: watch::Receiver<LinkState>) {
    state.mark_changed();
    while state.changed().await.is_ok() {
        let now = *state.borrow_and_update();
        match now {
            LinkState::Connected => copy_changes(&remote).await,
            LinkState::Refused(Refusal::Unpaired) => {
                let Some(remote) = remote.upgrade() else { return };
                remote.erase_saved().await;
            }
            _ => {}
        }
    }
}

/// Saves everything, then each change until the connection ends.
async fn copy_changes(remote: &Weak<Remote>) {
    let events = {
        let Some(remote) = remote.upgrade() else { return };
        // Listening first, so nothing that changes while everything is saved is missed.
        let Ok(events) = remote.subscribe_events().await else {
            return;
        };
        let _ = remote.saved().save_all(&remote).await;
        events
    };
    while let Some(event) = events.next().await {
        let Some(remote) = remote.upgrade() else { return };
        // One that failed waits for the next connection, or the next change to the same.
        let _ = remote.saved().save_change(&remote, event).await;
    }
}
