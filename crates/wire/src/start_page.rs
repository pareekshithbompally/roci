//! The new chat page's cards, picked and ordered by Rust.

use serde::{Deserialize, Serialize};

use crate::{RoutineRun, TodoWithReminder, UpcomingEvent};

/// What the new chat page suggests.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct StartPage {
    /// The most worth doing first; empty when there is nothing, or the user hid them.
    pub cards: Vec<StartCard>,
    /// When to read them again (Unix ms).
    pub next_change_at: Option<i64>,
}

/// One suggestion: something the user made, scheduled or asked for, or a first step in a new app.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Enum)]
// A UniFFI enum's fields can't be boxed; a page has a few cards.
#[allow(clippy::large_enum_variant)]
pub enum StartCard {
    Meeting {
        upcoming: UpcomingEvent,
    },
    /// A routine's result with something to approve.
    Approval {
        run: RoutineRun,
    },
    /// A routine's result not opened yet.
    Result {
        run: RoutineRun,
    },
    /// Due today.
    Todo {
        todo: TodoWithReminder,
    },
    FirstRecording,
    ConnectCalendar,
    /// The app's own Morning Plan, still off.
    MorningPlan {
        routine_id: String,
    },
}
