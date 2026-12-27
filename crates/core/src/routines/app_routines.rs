//! The four routines the app starts with: ordinary rows, added once and turned off.

use rusqlite::{Connection, OptionalExtension, params};

use super::triggers::Trigger;
use super::{Notify, RoutineId, ToolGrants, make_grants};
use crate::Result;

/// The skill Morning Plan follows, which tells it from the user's own routines.
const MORNING_PLAN_SKILL: &str = "app-morning-plan";

struct AppRoutine {
    name: &'static str,
    skill_id: &'static str,
    trigger: Trigger,
    tools: &'static [&'static str],
}

fn list_app_routines() -> [AppRoutine; 4] {
    [
        AppRoutine {
            name: "Meeting Follow-Through",
            skill_id: "app-meeting-follow-through",
            trigger: Trigger::SummaryReady,
            tools: &["roci_knowledge", "roci_todo"],
        },
        AppRoutine {
            name: "Meeting Brief",
            skill_id: "app-meeting-brief",
            trigger: Trigger::BeforeMeeting { minutes: 15 },
            tools: &["roci_knowledge", "roci_todo", "apple_calendar"],
        },
        AppRoutine {
            name: "Morning Plan",
            skill_id: MORNING_PLAN_SKILL,
            trigger: Trigger::Schedule {
                days: vec![1, 2, 3, 4, 5],
                hour: 8,
                minute: 30,
            },
            tools: &["roci_knowledge", "roci_todo", "apple_calendar"],
        },
        AppRoutine {
            name: "Weekly Review",
            skill_id: "app-weekly-review",
            trigger: Trigger::Schedule {
                days: vec![5],
                hour: 16,
                minute: 0,
            },
            tools: &["roci_knowledge", "roci_todo"],
        },
    ]
}

/// Morning Plan, while no routine that follows its skill is on; None once one is, or it was deleted.
pub fn find_idle_morning_plan(conn: &Connection) -> Result<Option<RoutineId>> {
    let id = conn
        .query_row(
            "SELECT id FROM routines WHERE skill_id = ?1
               AND NOT EXISTS (SELECT 1 FROM routines WHERE skill_id = ?1 AND enabled = 1)
             ORDER BY created_at LIMIT 1",
            [MORNING_PLAN_SKILL],
            |row| row.get(0),
        )
        .optional()?;
    Ok(id)
}

/// Adds them after the skills they use; called once per database, so a deleted one doesn't come back.
pub(crate) fn add_app_routines(conn: &Connection, now: i64) -> Result<()> {
    for routine in list_app_routines() {
        let tools: ToolGrants = make_grants(routine.tools);
        conn.execute(
            "INSERT INTO routines (id, name, skill_id, starts_on, tools, notify, enabled, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?7)",
            params![
                RoutineId::new_random(),
                routine.name,
                routine.skill_id,
                serde_json::to_string(&routine.trigger)?,
                serde_json::to_string(&tools)?,
                Notify::Result.as_str(),
                now
            ],
        )?;
    }
    Ok(())
}
