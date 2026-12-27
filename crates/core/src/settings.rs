//! Settings: the key-value settings, changed by one typed change per area, and the AI provider rows.

pub mod default_models;
pub mod engine;
pub mod general;
pub mod integrations;
pub mod keys;
pub mod markup;
pub mod notification_prefs;
pub mod pairing;
pub mod patch;
pub mod personalization;
pub mod providers;
pub mod routines;
pub mod storage;
pub mod values;

pub use keys::SettingKey;

use crate::Result;
use crate::events::Event;
use crate::store::Store;
use default_models::DefaultModelsChange;
use engine::EngineChange;
use general::GeneralChange;
use integrations::{IntegrationChange, IntegrationKind};
use notification_prefs::NotificationsChange;
use patch::{Patch, write_patches};
use providers::{ProviderChange, ProviderRow, ProviderRowEdit, ProviderUpsertInput};
use routines::RoutineSettingsChange;
use values::{SettingValues, SettingsSetInput, read_setting_values};

/// Every saved setting, each value's JSON read.
pub async fn read_settings(store: &Store) -> Result<SettingValues> {
    store.read_blocking(read_setting_values).await
}

/// Writes the patches `build` makes from the settings saved now, in one transaction.
pub async fn update_settings(
    store: &Store,
    build: impl FnOnce(&SettingValues) -> Result<Vec<Patch>> + Send + 'static,
) -> Result<Vec<SettingKey>> {
    let changed = store
        .write_blocking(move |conn| {
            let patches = build(&read_setting_values(conn)?)?;
            write_patches(conn, &patches)
        })
        .await?;
    for key in &changed {
        store.events().send_event(Event::SettingChanged { key: *key });
    }
    Ok(changed)
}

pub async fn update_general(store: &Store, change: GeneralChange) -> Result<()> {
    update_settings(store, move |_| change.to_patches()).await?;
    Ok(())
}

pub async fn update_routine_settings(store: &Store, change: RoutineSettingsChange) -> Result<()> {
    update_settings(store, move |_| change.to_patches()).await?;
    Ok(())
}

pub async fn update_default_models(store: &Store, change: DefaultModelsChange) -> Result<()> {
    update_settings(store, move |saved| {
        change.to_patches(&default_models::read_default_models(saved))
    })
    .await?;
    Ok(())
}

pub async fn update_notifications(store: &Store, change: NotificationsChange) -> Result<()> {
    update_settings(store, move |_| change.to_patches()).await?;
    Ok(())
}

pub async fn update_storage(store: &Store, change: storage::StorageChange) -> Result<()> {
    update_settings(store, move |_| change.to_patches()).await?;
    Ok(())
}

/// Keeps the style a PDF was last marked up in.
pub async fn save_markup_style(store: &Store, style: markup::MarkupStyle) -> Result<()> {
    update_settings(store, move |_| style.to_patches()).await?;
    Ok(())
}

/// Changes the paired devices, or the key and port they know.
pub async fn update_pairing(store: &Store, change: pairing::PairingChange) -> Result<()> {
    update_settings(store, move |saved| change.to_patches(&pairing::read_pairing(saved))).await?;
    Ok(())
}

pub async fn update_engine(store: &Store, change: EngineChange) -> Result<()> {
    update_settings(store, move |_| change.to_patches()).await?;
    Ok(())
}

pub async fn update_integration(store: &Store, kind: IntegrationKind, change: IntegrationChange) -> Result<()> {
    update_settings(store, move |_| change.to_patches(kind)).await?;
    Ok(())
}

/// Saves a setting's raw JSON text (the developer CLI), then announces it when the app knows the key.
pub async fn set_setting(store: &Store, input: SettingsSetInput) -> Result<()> {
    let key = SettingKey::parse(&input.key);
    store
        .write_blocking(move |conn| values::set_setting(conn, &input))
        .await?;
    if let Some(key) = key {
        store.events().send_event(Event::SettingChanged { key });
    }
    Ok(())
}

/// Every provider, each with its API key opened.
pub async fn list_providers(store: &Store) -> Result<Vec<ProviderRow>> {
    let sealer = store.clone();
    store
        .read_blocking(move |conn| providers::list_providers(conn, sealer.secrets()))
        .await
}

/// Makes one change to a provider's row in one transaction, then announces it (`ProvidersChanged`).
pub async fn update_provider(store: &Store, change: ProviderChange) -> Result<()> {
    let provider = change.provider().to_string();
    edit_provider(store, provider, move |row| change.apply(row)).await?;
    Ok(())
}

/// Changes a provider's row by `edit` in one transaction; announces it when anything was written.
pub async fn edit_provider(
    store: &Store,
    provider: String,
    edit: impl FnOnce(&mut ProviderRowEdit) -> Result<()> + Send + 'static,
) -> Result<bool> {
    let sealer = store.clone();
    let name = provider.clone();
    let changed = store
        .write_blocking(move |conn| providers::edit_provider(conn, sealer.secrets(), &name, edit))
        .await?;
    if changed {
        store.events().send_event(Event::ProvidersChanged { provider });
    }
    Ok(changed)
}

/// Deletes a provider's row, then announces it.
pub async fn delete_provider(store: &Store, provider: String) -> Result<()> {
    let name = provider.clone();
    store
        .write_blocking(move |conn| providers::delete_provider(conn, &name))
        .await?;
    store.events().send_event(Event::ProvidersChanged { provider });
    Ok(())
}

/// Saves a provider whole, its API key sealed into its row (the developer CLI's and tests' seeding).
pub async fn save_provider(store: &Store, input: ProviderUpsertInput) -> Result<()> {
    let sealer = store.clone();
    store
        .write_blocking(move |conn| providers::save_provider(conn, sealer.secrets(), input))
        .await
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::{Value, json};

    use super::default_models::{ChatTool, DefaultModelsChange, ReadAloudEngine, read_default_models};
    use super::general::{GeneralChange, Transcribe, read_general};
    use super::integrations::{IntegrationChange, IntegrationKind, read_integration};
    use super::notification_prefs::{NotificationKind, NotificationsChange, read_notification_prefs};
    use super::personalization::{RecognitionBoost, read_personalization, read_storage_retention};
    use super::values::{SettingValues, get_setting, read_setting_values};
    use super::*;
    use crate::models::registry::keys::ModelRef;
    use crate::recording::CaptureSource;
    use crate::search::testing::open_test_store;

    /// Every key with every field the app knows, and a field (and a key) it doesn't.
    fn full_fixture() -> Value {
        json!({
            "chatModel": "openai::gpt-5",
            "analyzeModel": "",
            "transcriptionProvider": "on-device",
            "transcriptionModel": "whisper-small",
            "imageProvider": "openai",
            "imageModel": "gpt-image-2",
            "readAloudEngine": "macos",
            "readAloudVoice": "Alex",
            "chatTitles": true,
            "followUps": true,
            "chatTools": {
                "meetingTools": true, "imageGeneration": true, "resultViews": true, "webSearch": true,
                "disabledMcpTools": ["srv::a"], "zzUnknown": 1
            },
            "hideToolCalls": false,
            "showModelAvatars": false,
            "defaultAudioSource": "systemAndMicrophone",
            "liveTranscription": false,
            "autoTranscribe": false,
            "jobProcessing": { "mode": "sequential", "maxConcurrent": 2, "zzUnknown": 1 },
            "modelIdleMinutes": 5,
            "onDeviceEngine": { "memoryMarginMib": 1024, "cacheRamMib": 1024, "modelsMax": 0, "zzUnknown": 1 },
            "modelDirectory": null,
            "appleIntelligenceIntegration": { "enabled": false, "zzUnknown": 1 },
            "calendarIntegration": { "enabled": false, "zzUnknown": 1 },
            "remindersIntegration": { "enabled": false, "listId": "L1", "zzUnknown": 1 },
            "appleNotesIntegration": { "enabled": false, "since": 5, "zzUnknown": 1 },
            "spotlightIntegration": { "enabled": false, "zzUnknown": 1 },
            "hexIntegration": { "enabled": false, "zzUnknown": 1 },
            "notifications": {
                "meetingReminders": true, "detectedCalls": true, "recordingReady": true, "hexImports": true,
                "modelDownloads": true, "chatReplies": true, "todoReminders": true, "meetingLeadMinutes": 2,
                "zzUnknown": 1
            },
            "personalization": {
                "profile": { "name": "Ana", "about": "PM" },
                "vocabulary": [{ "term": "Roci", "soundsLike": ["rocky"] }],
                "memory": { "enabled": true },
                "zzUnknown": 1
            },
            "storageRetention": { "meetings": 30 },
            "onboarding": { "completed": true, "zzUnknown": 1 },
            "haptics": true,
            "zzUnknown": 1
        })
    }

    fn seed(store: &Store, fixture: &Value) {
        store
            .write_now(|conn| {
                for (key, value) in fixture.as_object().unwrap() {
                    values::set_setting(
                        conn,
                        &SettingsSetInput {
                            key: key.clone(),
                            value: value.to_string(),
                        },
                    )?;
                }
                Ok(())
            })
            .unwrap();
    }

    fn saved(store: &Store) -> SettingValues {
        store.write_now(|conn| read_setting_values(conn)).unwrap()
    }

    /// The paths (`key` or `key.field`) at which two sets of settings differ.
    fn diff(before: &SettingValues, after: &SettingValues) -> BTreeSet<String> {
        fn walk(path: String, a: Option<&Value>, b: Option<&Value>, out: &mut BTreeSet<String>) {
            match (a, b) {
                (Some(Value::Object(a)), Some(Value::Object(b))) => {
                    for key in a.keys().chain(b.keys()) {
                        walk(format!("{path}.{key}"), a.get(key), b.get(key), out);
                    }
                }
                (a, b) if a != b => {
                    out.insert(path);
                }
                _ => {}
            }
        }
        let mut out = BTreeSet::new();
        for key in before.keys().chain(after.keys()) {
            walk(key.clone(), before.get(key), after.get(key), &mut out);
        }
        out
    }

    fn paths(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|p| p.to_string()).collect()
    }

    /// Runs `op` on the full fixture; returns the paths it changed and the keys it announced.
    async fn changed_by<F, Fut>(op: F) -> (BTreeSet<String>, BTreeSet<SettingKey>)
    where
        F: FnOnce(Store) -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        let store = open_test_store();
        seed(&store, &full_fixture());
        let before = saved(&store);
        let mut events = store.events().subscribe_events();
        op(store.clone()).await.unwrap();
        let mut announced = BTreeSet::new();
        while let Ok(event) = events.try_recv() {
            if let Event::SettingChanged { key } = event {
                announced.insert(key);
            }
        }
        (diff(&before, &saved(&store)), announced)
    }

    // T1: a General change writes beyond its own fields or announces the wrong key.
    #[tokio::test]
    async fn each_general_change_touches_only_its_paths() {
        let cases: Vec<(GeneralChange, &[&str])> = vec![
            (GeneralChange::SetHideToolCalls(true), &["hideToolCalls"]),
            (GeneralChange::SetShowModelAvatars(true), &["showModelAvatars"]),
            (GeneralChange::SetHideStartCards(true), &["hideStartCards"]),
            (GeneralChange::SetRefineSearch(true), &["refineSearch"]),
            (GeneralChange::SetOnboarded(false), &["onboarding.completed"]),
            (
                GeneralChange::SetCaptureSource(CaptureSource::Microphone),
                &["defaultAudioSource"],
            ),
            (
                GeneralChange::SetTranscribe(Transcribe::Live),
                &["liveTranscription", "autoTranscribe"],
            ),
            (
                GeneralChange::SetImportsAtOnce(3),
                &["jobProcessing.mode", "jobProcessing.maxConcurrent"],
            ),
        ];
        for (change, expected) in cases {
            let (changed, announced) = changed_by(|store| async move { update_general(&store, change).await }).await;
            assert_eq!(changed, paths(expected), "{change:?}");
            let keys: BTreeSet<String> = expected
                .iter()
                .map(|p| p.split('.').next().unwrap().to_string())
                .collect();
            assert_eq!(announced.iter().map(|k| k.to_string()).collect::<BTreeSet<_>>(), keys);
        }
    }

    #[tokio::test]
    async fn the_recording_check_is_five_minutes_until_chosen_and_off_reads_as_none() {
        let store = open_test_store();
        let minutes = |store: &Store| read_general(&saved(store)).silence_check_minutes;
        assert_eq!(minutes(&store), Some(5));
        update_general(&store, GeneralChange::SetSilenceCheckMinutes(Some(10)))
            .await
            .unwrap();
        assert_eq!(minutes(&store), Some(10));
        update_general(&store, GeneralChange::SetSilenceCheckMinutes(None))
            .await
            .unwrap();
        assert_eq!(minutes(&store), None);
        let unoffered = GeneralChange::SetSilenceCheckMinutes(Some(3));
        assert!(update_general(&store, unoffered).await.is_err());
        assert_eq!(minutes(&store), None);
    }

    // T2: a Default Models change clobbers another job's model or a sibling chat tool.
    #[tokio::test]
    async fn each_default_models_change_touches_only_its_paths() {
        let apple_speech = ModelRef::new("apple-intelligence", "apple-speech");
        let cases: Vec<(DefaultModelsChange, &[&str])> = vec![
            (
                DefaultModelsChange::SetChatModel("anthropic::claude".into()),
                &["chatModel"],
            ),
            (
                DefaultModelsChange::SetAnalyzeModel("openai::gpt-4o".into()),
                &["analyzeModel"],
            ),
            (
                DefaultModelsChange::SetTranscriptionModel(Some(apple_speech)),
                &[
                    "transcriptionProvider",
                    "transcriptionModel",
                    "appleIntelligenceIntegration.enabled",
                ],
            ),
            (
                DefaultModelsChange::SetImageModel(Some(ModelRef::new("gemini", "flash-image"))),
                &["imageProvider", "imageModel"],
            ),
            (
                DefaultModelsChange::SetReadAloud {
                    engine: ReadAloudEngine::Model { id: "soprano".into() },
                    voice: None,
                },
                &["readAloudEngine", "readAloudVoice"],
            ),
            (DefaultModelsChange::SetChatTitles(false), &["chatTitles"]),
            (DefaultModelsChange::SetFollowUps(false), &["followUps"]),
            (
                DefaultModelsChange::SetChatTool {
                    tool: ChatTool::WebSearch,
                    on: false,
                },
                &["chatTools.webSearch"],
            ),
            (
                DefaultModelsChange::SetMcpTools {
                    keys: vec!["srv::b".into()],
                    on: false,
                },
                &["chatTools.disabledMcpTools"],
            ),
        ];
        for (change, expected) in cases {
            let run = change.clone();
            let (changed, _) = changed_by(|store| async move { update_default_models(&store, run).await }).await;
            assert_eq!(changed, paths(expected), "{change:?}");
        }
    }

    // T3: a notification or integration switch rewrites the rest of its object.
    #[tokio::test]
    async fn each_notifications_and_integration_change_touches_only_its_paths() {
        let (changed, announced) = changed_by(|store| async move {
            update_notifications(
                &store,
                NotificationsChange::SetKind {
                    kind: NotificationKind::ChatReplies,
                    on: false,
                },
            )
            .await
        })
        .await;
        assert_eq!(changed, paths(&["notifications.chatReplies"]));
        assert_eq!(announced, BTreeSet::from([SettingKey::Notifications]));
        let (changed, _) = changed_by(|store| async move {
            update_notifications(&store, NotificationsChange::SetMeetingLeadMinutes(5)).await
        })
        .await;
        assert_eq!(changed, paths(&["notifications.meetingLeadMinutes"]));

        let cases: Vec<(IntegrationKind, IntegrationChange, &[&str])> = vec![
            (
                IntegrationKind::Calendar,
                IntegrationChange::SetEnabled(true),
                &["calendarIntegration.enabled"],
            ),
            (
                IntegrationKind::AppleNotes,
                IntegrationChange::SetEnabled(true),
                &["appleNotesIntegration.enabled", "appleNotesIntegration.since"],
            ),
            (
                IntegrationKind::Reminders,
                IntegrationChange::SetListId(Some("L2".into())),
                &["remindersIntegration.listId"],
            ),
            (
                IntegrationKind::Reminders,
                IntegrationChange::SetListId(None),
                &["remindersIntegration.listId"],
            ),
        ];
        for (kind, change, expected) in cases {
            let run = change.clone();
            let (changed, _) = changed_by(|store| async move { update_integration(&store, kind, run).await }).await;
            assert_eq!(changed, paths(expected), "{kind:?} {change:?}");
        }
    }

    // T4: a retention change drops the other classes' periods.
    #[tokio::test]
    async fn each_storage_change_touches_only_its_paths() {
        use storage::{RetentionClass, StorageChange};
        let cases: Vec<(RetentionClass, Option<u32>, &[&str])> = vec![
            (RetentionClass::Recordings, Some(90), &["storageRetention.recording"]),
            (RetentionClass::Meetings, Some(120), &["storageRetention.meetings"]),
            (RetentionClass::Meetings, None, &["storageRetention.meetings"]),
        ];
        for (class, days, expected) in cases {
            let change = StorageChange::SetRetention { class, days };
            let (changed, announced) = changed_by(|store| async move { update_storage(&store, change).await }).await;
            assert_eq!(changed, paths(expected), "{change:?}");
            assert_eq!(announced, BTreeSet::from([SettingKey::StorageRetention]));
        }
    }

    // T5: an out-of-range value (imports at once, lead minutes, an unoffered period) gets saved.
    #[tokio::test]
    async fn invalid_changes_are_refused_without_writing() {
        let (changed, _) = changed_by(|store| async move {
            assert!(
                update_general(&store, GeneralChange::SetImportsAtOnce(6))
                    .await
                    .is_err()
            );
            assert!(
                update_notifications(&store, NotificationsChange::SetMeetingLeadMinutes(3))
                    .await
                    .is_err()
            );
            let unoffered = storage::StorageChange::SetRetention {
                class: storage::RetentionClass::Chats,
                days: Some(45),
            };
            assert!(update_storage(&store, unoffered).await.is_err());
            Ok(())
        })
        .await;
        assert!(changed.is_empty());
    }

    // T6: two edits at once and one of them is lost.
    #[tokio::test]
    async fn two_changes_at_once_lose_neither() {
        let store = open_test_store();
        seed(&store, &full_fixture());
        let first = tokio::spawn({
            let store = store.clone();
            async move {
                update_default_models(
                    &store,
                    DefaultModelsChange::SetMcpTools {
                        keys: vec!["srv::b".into()],
                        on: false,
                    },
                )
                .await
            }
        });
        let second = tokio::spawn({
            let store = store.clone();
            async move {
                update_default_models(
                    &store,
                    DefaultModelsChange::SetMcpTools {
                        keys: vec!["srv::c".into()],
                        on: false,
                    },
                )
                .await
            }
        });
        let third = tokio::spawn({
            let store = store.clone();
            async move { update_notifications(&store, NotificationsChange::SetMeetingLeadMinutes(10)).await }
        });
        first.await.unwrap().unwrap();
        second.await.unwrap().unwrap();
        third.await.unwrap().unwrap();
        let settings = saved(&store);
        let disabled = read_default_models(&settings).chat_tools.disabled_mcp_tools;
        assert_eq!(disabled.len(), 3, "{disabled:?}");
        assert!(disabled.contains(&"srv::b".to_string()) && disabled.contains(&"srv::c".to_string()));
        assert_eq!(read_notification_prefs(&settings).meeting_lead_minutes, 10);
    }

    // T7: a corrupt stored value is replaced by a change, losing what the user had.
    #[tokio::test]
    async fn a_value_that_cant_be_read_is_never_overwritten() {
        let store = open_test_store();
        seed(&store, &json!({ "jobProcessing": [1, 2] }));
        store
            .write_now(|conn| {
                values::set_setting(
                    conn,
                    &SettingsSetInput {
                        key: "notifications".into(),
                        value: "{broken".into(),
                    },
                )
            })
            .unwrap();
        let mut events = store.events().subscribe_events();
        let error = update_notifications(
            &store,
            NotificationsChange::SetKind {
                kind: NotificationKind::ChatReplies,
                on: false,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "conflict");
        assert!(
            update_general(&store, GeneralChange::SetImportsAtOnce(2))
                .await
                .is_err()
        );
        let text = |key| store.write_now(|conn| get_setting(conn, key)).unwrap();
        assert_eq!(text("notifications").as_deref(), Some("{broken"));
        assert_eq!(text("jobProcessing").as_deref(), Some("[1,2]"));
        assert!(events.try_recv().is_err());
    }

    /// Values as the old app saved them: scalars as text, `null` beside absent, and text that isn't JSON.
    // T8: settings the old app saved don't load, or lose fields on the way back.
    #[tokio::test]
    async fn old_data_loads_through_every_typed_reader_with_nothing_lost() {
        let store = open_test_store();
        let personalization = json!({
            "profile": { "name": "Ana" },
            "responses": { "length": "brief" },
            "customInstructions": "Be short.",
            "templates": { "chatStyle": "Plain." },
            "memory": { "enabled": false },
            "vocabulary": [{ "term": "Roci", "soundsLike": ["rocky", "roach"] }],
            "recognitionBoost": "strong",
            "spokenLanguage": "en-IN",
            "modelTuning": { "gemma-4-e2b": { "temp": 0.7, "ctx-size": 8192 } },
            "futureField": { "kept": true }
        });
        seed(
            &store,
            &json!({
                "modelIdleMinutes": "15",
                "readAloudVoice": null,
                "readAloudEngine": "soprano",
                "chatTitles": false,
                "liveTranscription": false,
                "autoTranscribe": true,
                "jobProcessing": { "mode": "parallel", "maxConcurrent": "4" },
                "notifications": { "chatReplies": false, "meetingLeadMinutes": "5" },
                "hexIntegration": { "enabled": true },
                "appleNotesIntegration": { "enabled": true, "since": 1700000000000_i64 },
                "remindersIntegration": { "enabled": true, "listId": "x-list" },
                "personalization": personalization,
                "storageRetention": { "meetings": 30, "recording": 7 },
                "onboarding": { "completed": true },
                "chatTools": { "webSearch": false }
            }),
        );
        // Text the old app saved without JSON quotes.
        store
            .write_now(|conn| {
                values::set_setting(
                    conn,
                    &SettingsSetInput {
                        key: "defaultAudioSource".into(),
                        value: "microphone".into(),
                    },
                )
            })
            .unwrap();
        let settings = saved(&store);

        let general = read_general(&settings);
        assert_eq!(general.capture_source, CaptureSource::Microphone);
        assert_eq!(general.transcribe, Transcribe::After);
        assert_eq!(general.imports_at_once(), 4);

        let models = read_default_models(&settings);
        assert!(!models.chat_titles && models.follow_ups);
        assert_eq!(
            models.read_aloud.engine,
            ReadAloudEngine::Model { id: "soprano".into() }
        );
        assert_eq!(models.read_aloud.voice, None);
        assert_eq!(models.transcription, None);
        assert!(!models.chat_tools.web_search && models.chat_tools.meeting_tools);

        let prefs = read_notification_prefs(&settings);
        assert!(!prefs.chat_replies && prefs.meeting_reminders);
        assert_eq!(prefs.meeting_lead_minutes, 5);

        assert!(read_integration(&settings, IntegrationKind::Hex).enabled);
        assert_eq!(
            read_integration(&settings, IntegrationKind::AppleNotes).since,
            Some(1_700_000_000_000)
        );
        assert_eq!(
            read_integration(&settings, IntegrationKind::Reminders)
                .list_id
                .as_deref(),
            Some("x-list")
        );
        assert!(!read_integration(&settings, IntegrationKind::Calendar).enabled);

        assert_eq!(engine::read_engine_settings(&settings).idle_minutes, 15);

        let read = read_personalization(&settings);
        assert_eq!(read.vocabulary[0].sounds_like, vec!["rocky", "roach"]);
        assert_eq!(read.recognition_boost, Some(RecognitionBoost::Strong));
        assert!(!read.memory.enabled);
        // Nothing lost: written back, the type gives what was stored.
        assert_eq!(serde_json::to_value(&read).unwrap(), personalization);

        assert_eq!(read_storage_retention(&settings).days.get("recording"), Some(&7));
        assert!(general::read_onboarding(&settings).completed);
        assert!(general::read_haptics(&settings));
    }

    // T9: a provider edit saves the whole row and loses what the screen didn't hold.
    #[tokio::test]
    async fn provider_edits_keep_the_rest_of_the_row() {
        use providers::{ConnectionCheck, ConnectionFailure, ProviderChange as C};
        let store = open_test_store();
        // A server: the one kind whose endpoint the user sets.
        let p = || "local:mac.ts.net".to_string();
        let row = |store: &Store| {
            let store = store.clone();
            async move {
                let rows = list_providers(&store).await.unwrap();
                rows.into_iter().find(|r| r.provider == "local:mac.ts.net").unwrap()
            }
        };
        update_provider(
            &store,
            C::SetApiKey {
                provider: p(),
                key: "sk-1".into(),
            },
        )
        .await
        .unwrap();
        assert!(row(&store).await.active, "the first key turns the provider on");
        update_provider(
            &store,
            C::SetBaseUrl {
                provider: p(),
                url: Some("https://mac.ts.net/v1".into()),
            },
        )
        .await
        .unwrap();
        // A field the app doesn't know, and a failed check, written behind the screen's back.
        let failed = ConnectionCheck {
            ok: false,
            at: 1,
            models: None,
            failure: Some(ConnectionFailure::Unauthorized),
        };
        edit_provider(&store, p(), move |edit| {
            edit.data.insert("zzUnknown".into(), json!(1));
            edit.record_check(&failed, &[])
        })
        .await
        .unwrap();
        update_provider(
            &store,
            C::SetActive {
                provider: p(),
                on: false,
            },
        )
        .await
        .unwrap();
        update_provider(
            &store,
            C::AddModel {
                provider: p(),
                model: "a".into(),
            },
        )
        .await
        .unwrap();
        update_provider(
            &store,
            C::AddModel {
                provider: p(),
                model: "b".into(),
            },
        )
        .await
        .unwrap();
        update_provider(
            &store,
            C::RemoveModel {
                provider: p(),
                model: "a".into(),
            },
        )
        .await
        .unwrap();

        let saved = row(&store).await;
        let data: Value = serde_json::from_str(saved.data.as_deref().unwrap()).unwrap();
        assert_eq!(saved.api_key.as_deref(), Some("sk-1"));
        assert_eq!(saved.base_url.as_deref(), Some("https://mac.ts.net/v1"));
        assert!(!saved.active);
        assert_eq!(data["models"], json!([{ "id": "b", "name": "b" }]));
        assert_eq!(data["zzUnknown"], json!(1));
        assert_eq!(data["connection_check"]["failure"]["kind"], "unauthorized");

        // A new key clears the check; plain http to another computer is refused and nothing is written.
        update_provider(
            &store,
            C::SetApiKey {
                provider: p(),
                key: "sk-2".into(),
            },
        )
        .await
        .unwrap();
        let data: Value = serde_json::from_str(row(&store).await.data.as_deref().unwrap()).unwrap();
        assert!(data.get("connection_check").is_none());
        let refused = update_provider(
            &store,
            C::SetBaseUrl {
                provider: p(),
                url: Some("http://10.0.0.2:11434".into()),
            },
        )
        .await;
        assert_eq!(refused.unwrap_err().code(), "needs_https");
        // A cloud provider's endpoint is fixed.
        let fixed = update_provider(
            &store,
            C::SetBaseUrl {
                provider: "openrouter".into(),
                url: Some("https://proxy.example/v1".into()),
            },
        )
        .await;
        assert_eq!(fixed.unwrap_err().code(), "invalid_input");
    }
}
