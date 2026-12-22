//! The skills that come with the app: their text lives here and is written over their rows at each launch.

use rusqlite::{Connection, params};

use super::{SkillId, find_free_name};
use crate::Result;

struct AppSkill {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    body: &'static str,
}

const APP_SKILLS: [AppSkill; 4] = [
    AppSkill {
        id: "app-meeting-follow-through",
        name: "Meeting Follow-Through",
        description: "Checks a finished meeting against open to-dos. Use after a meeting, or when asked what a meeting changed.",
        body: "\
Goal
Show what a finished meeting changed in the open to-dos.

Steps
1. Read the meeting: the one named, else the most recent.
2. Find the open to-dos of the people in it, and those about the same project.
3. Match what was said against them: finished, moved to another date, or promised again.
4. Propose each change to a to-do, naming the meeting it came from.
5. Propose a new to-do only for a clear promise that no to-do covers.

Result
One line on what changed, then a short list of the changes. Name anything promised for the second time.

When to stop
If the meeting changed nothing, say so and stop. Never guess that something is done.",
    },
    AppSkill {
        id: "app-meeting-brief",
        name: "Meeting Brief",
        description: "Prepares the user for a meeting from their earlier ones. Use before a meeting, or when asked to prepare for one.",
        body: "\
Goal
Prepare me for a meeting in one minute of reading.

Steps
1. Find the meeting: the one named, else the next on the calendar.
2. Find the last meetings with the same people or on the same subject, and read the most recent.
3. Find the open to-dos those people owe me, and those I owe them.

Result
- Last time: what was decided, in one or two lines.
- Open promises: who owes what, and since when.
- To raise: at most three points.
Name the meeting each point came from.

When to stop
If there is no earlier meeting and no open to-do, say this is a first meeting and stop.",
    },
    AppSkill {
        id: "app-morning-plan",
        name: "Morning Plan",
        description: "Plans the day from the calendar and to-dos. Use when asked to plan today or what to do first.",
        body: "\
Goal
Plan today around my meetings and what is due.

Steps
1. Read today's calendar.
2. Find my to-dos that are late or due today, and what others owe me today.
3. Pick the three that matter most, and the free time each could fit in.

Result
- First: the one thing to do before anything else, and why.
- Today: meetings and the three to-dos, in time order.
- Late: what slipped, with a proposed new date for each.

When to stop
If nothing is due and there are no meetings, say the day is clear and stop.",
    },
    AppSkill {
        id: "app-weekly-review",
        name: "Weekly Review",
        description: "Shows what a week decided and what it dropped. Use for a weekly review, or when asked what slipped this week.",
        body: "\
Goal
Show what this week settled and what it dropped.

Steps
1. Read this week's meetings and my to-dos: finished, late and still open.
2. List what was decided, and what slipped.
3. Name each project that was active before and went quiet this week.
4. Propose a new date for each late to-do.

Result
- Decided: each decision and its meeting.
- Slipped: each late to-do, who owns it, and since when.
- Gone quiet: each project and when it last came up.

When to stop
If there were no meetings and nothing is late, say so and stop.",
    },
];

/// Writes the app's own skills as this build words them; each keeps its on or off, and a name the user took stays theirs.
pub fn write_app_skills(conn: &Connection, now: i64) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    write_app_skill_rows(&tx, now)?;
    tx.commit()?;
    Ok(())
}

/// `write_app_skills` inside the caller's transaction.
pub(crate) fn write_app_skill_rows(conn: &Connection, now: i64) -> Result<()> {
    for skill in &APP_SKILLS {
        let name = find_free_name(conn, skill.name, Some(&SkillId::from(skill.id)))?;
        conn.execute(
            "INSERT INTO skills (id, name, description, body, source, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'app', ?5, ?5)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, description = excluded.description,
                 body = excluded.body, updated_at = excluded.updated_at
             WHERE name <> excluded.name OR description <> excluded.description OR body <> excluded.body",
            params![skill.id, name, skill.description, skill.body, now],
        )?;
    }
    Ok(())
}
