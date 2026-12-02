//! Settings, storage, and the integrations the Mac app drives: notifications, the calendar, call detection and Hex.

use std::collections::HashMap;

use roci_core::integrations::calendar::CalendarEvent;
use roci_core::integrations::hex::{self, HexMeeting, HexMeetingDetail, HexStatus};
use roci_core::integrations::notifications::{NotificationStatus, Response};
use roci_core::meetings::call_detection;
use roci_core::meetings::call_links::fill_call_links;
use roci_core::settings::values::{self, SettingsEntry, SettingsSetInput};
use roci_core::store::retention::{PurgeResult, purge_storage};
use roci_core::store::usage::{StorageUsage, get_storage_usage};

use crate::events::ApiEvent;
use crate::{ApiError, ApiResult, Backend};

impl Backend {
    /// Every saved setting, its value as JSON text.
    pub async fn list_settings(&self) -> ApiResult<Vec<SettingsEntry>> {
        Ok(self.store().run_blocking(|conn| values::list_settings(conn)).await?)
    }

    pub async fn get_setting(&self, key: String) -> ApiResult<Option<String>> {
        Ok(self
            .store()
            .run_blocking(move |conn| values::get_setting(conn, &key))
            .await?)
    }

    /// Saves a setting (its value as JSON text) and announces it (`SettingChanged`).
    pub async fn set_setting(&self, key: String, value: String) -> ApiResult<()> {
        Ok(roci_core::settings::set_setting(self.store(), SettingsSetInput { key, value }).await?)
    }

    /// What the app keeps on disk, by kind.
    pub async fn get_storage_usage(&self) -> ApiResult<StorageUsage> {
        Ok(get_storage_usage(self.store()).await?)
    }

    /// Deletes what is older than each class's days (Settings › Storage).
    pub async fn purge_storage(&self, keep_days: HashMap<String, u32>) -> ApiResult<PurgeResult> {
        Ok(purge_storage(self.store(), keep_days).await?)
    }
}

// ── Notifications ──

impl Backend {
    pub fn get_notification_status(&self) -> NotificationStatus {
        self.inner.notifications.get_status()
    }

    /// Raises the system prompt when undecided; blocks until it's answered.
    pub async fn request_notification_permission(&self) -> ApiResult<NotificationStatus> {
        let notifications = self.inner.notifications.clone();
        Ok(tokio::task::spawn_blocking(move || notifications.request_permission())
            .await
            .map_err(roci_core::Error::from)??)
    }

    /// The user answered a notification (the Mac app calls this): it reaches its handlers and goes out as
    /// `NotificationAnswered`.
    pub fn answer_notification(&self, response: Response) {
        self.inner.notifications.receive_response(&response);
    }
}

// ── Calendar and call detection ──

impl Backend {
    /// Calendar events between two Unix-ms times, each with its video-call link filled in.
    pub async fn list_calendar_events(&self, start_at: i64, end_at: i64) -> ApiResult<Vec<CalendarEvent>> {
        let calendar = self
            .inner
            .calendar
            .clone()
            .ok_or_else(|| ApiError::unavailable("no calendar on this device"))?;
        let events = tokio::task::spawn_blocking(move || calendar.list_events(start_at, end_at))
            .await
            .map_err(roci_core::Error::from)??;
        Ok(fill_call_links(events))
    }

    /// The calendar's events changed (EventKit's change notification, in the Mac app): `CalendarChanged` goes out so
    /// whatever shows or schedules from them reads them again.
    pub fn report_calendar_changed(&self) {
        self.inner.own_events.send_event(ApiEvent::CalendarChanged);
    }

    /// A calendar reminder was answered: its call (one of `keys`) isn't offered again before `until_ms`.
    pub fn snooze_calendar_call(&self, keys: Vec<String>, until_ms: i64) {
        call_detection::snooze_calendar_call(keys, until_ms);
    }

    /// Mutes or unmutes call detection directly (it also follows Settings › Notifications' detected-calls switch).
    pub fn set_call_detection_muted(&self, muted: bool) {
        call_detection::set_call_detection_muted(muted);
    }
}

// ── Hex ──

impl Backend {
    /// Whether Hex is running, and its models.
    pub async fn get_hex_status(&self) -> ApiResult<HexStatus> {
        Ok(hex::get_hex_status(&self.inner.hex_data_dir).await?)
    }

    pub async fn list_hex_meetings(&self) -> ApiResult<Vec<HexMeeting>> {
        Ok(hex::list_hex_meetings().await?)
    }

    pub async fn get_hex_meeting(&self, id: String) -> ApiResult<HexMeetingDetail> {
        Ok(hex::get_hex_meeting(&id).await?)
    }

    /// Starts or stops following Hex's finished meetings (the integration switch).
    pub fn set_hex_watch(&self, on: bool) -> ApiResult<()> {
        Ok(self
            .inner
            .hex_watch
            .set_hex_watch(on, self.inner.hex_data_dir.clone(), self.inner.events.clone())?)
    }
}
