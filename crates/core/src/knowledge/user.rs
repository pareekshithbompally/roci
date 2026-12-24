//! Which person the user is, until they say: a guess from their calendar and their account's name, for them to confirm.

use rusqlite::Connection;

use super::entities::EntityHit;
use super::names::{find_entity, find_full_name, find_self, list_person_names, normalize_name};
use super::pages::get_hit;
use super::{EntityId, PERSON};
use crate::Result;
use crate::meetings::calendar_meta::CalendarMeta;
use crate::memories::is_memory_on;

/// Newest meetings with a calendar event read to find the user among the guests.
const MAX_EVENTS: i64 = 50;

/// What to ask while no one has said which person the user is.
#[derive(Debug)]
pub struct SelfQuestion {
    /// Who it looks like; none when nothing points to one person.
    pub guess: Option<EntityHit>,
}

/// The question of who the user is; none once they said, or while Roci knows no people. `account_name`: this Mac's user.
pub fn get_self_question(conn: &Connection, account_name: &str) -> Result<Option<SelfQuestion>> {
    if find_self(conn)?.is_some() || list_person_names(conn)?.is_empty() {
        return Ok(None);
    }
    let mut names = list_calendar_names(conn)?;
    names.push(account_name.to_string());
    let memory_on = is_memory_on(conn)?;
    for name in names {
        if let Some(id) = find_person(conn, &name)?
            && let Some(guess) = get_hit(conn, &id, memory_on)?
        {
            return Ok(Some(SelfQuestion { guess: Some(guess) }));
        }
    }
    Ok(Some(SelfQuestion { guess: None }))
}

/// What the newest calendar event that marks the user calls them: their address, then their name.
fn list_calendar_names(conn: &Connection) -> Result<Vec<String>> {
    let events = conn
        .prepare(
            "SELECT calendar_meta FROM meetings WHERE calendar_meta IS NOT NULL ORDER BY created_at DESC LIMIT ?1",
        )?
        .query_map([MAX_EVENTS], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let user = events
        .iter()
        .filter_map(|event| CalendarMeta::read(Some(event)))
        .find_map(|event| event.participants.into_iter().find(|guest| guest.is_user()));
    Ok(user
        .iter()
        .flat_map(|user| [user.email(), user.name()])
        .flatten()
        .map(str::to_string)
        .collect())
}

/// The one person `name` could mean: who goes by it, by its first name alone, or the only full name it begins.
fn find_person(conn: &Connection, name: &str) -> Result<Option<EntityId>> {
    let name = normalize_name(name);
    if name.is_empty() {
        return Ok(None);
    }
    if let Some(id) = find_entity(conn, PERSON, &name)? {
        return Ok(Some(id));
    }
    if let Some((first, _)) = name.split_once(' ') {
        let Some(id) = find_entity(conn, PERSON, first)? else {
            return Ok(None);
        };
        // Someone merely also called that has a full name of their own, and it isn't this one.
        let own = get_hit(conn, &id, true)?;
        return Ok(own.filter(|hit| normalize_name(&hit.name) == first).map(|hit| hit.id));
    }
    let known = list_person_names(conn)?;
    match find_full_name(&name, known.iter().map(|person| person.name.as_str())) {
        Some(full) => find_entity(conn, PERSON, full),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::testing::find_id;
    use crate::knowledge::{EntityRef, merge_entities, resolve_entity, set_self};
    use crate::meetings::open_test_db;

    // The calendar's word comes before the account's, no one is guessed from a name two share, and an answer ends it.
    #[test]
    fn the_user_is_guessed_from_the_calendar_then_the_account() {
        let conn = open_test_db();
        let ask = |account: &str| get_self_question(&conn, account).unwrap();
        let guess = |account: &str| ask(account).unwrap().guess.map(|hit| hit.name);
        assert!(ask("Noor Khan").is_none(), "no one to choose from");
        for name in ["Noor", "Sam Lee", "Sam Hart", "Priya Raman"] {
            let person = EntityRef {
                name: name.into(),
                entity_type: PERSON.into(),
            };
            resolve_entity(&conn, &person, 1).unwrap();
        }
        assert_eq!(guess("Noor Khan").as_deref(), Some("Noor"), "a first name alone");
        assert_eq!(guess("Priya").as_deref(), Some("Priya Raman"));
        assert_eq!(guess("Sam"), None, "two people are Sam");
        assert_eq!(guess(""), None);

        let priya = EntityRef {
            name: "Priya".into(),
            entity_type: PERSON.into(),
        };
        let other = resolve_entity(&conn, &priya, 1).unwrap();
        merge_entities(&conn, &find_id(&conn, "Priya Raman"), &other, 2).unwrap();
        assert_eq!(guess("Priya Shah"), None, "Priya Raman is only also called Priya");

        conn.execute(
            r#"INSERT INTO meetings (id, title, calendar_meta, created_at, updated_at) VALUES
               ('m1', 'Sync', '{"participants":[{"name":"Sam Lee","isCurrentUser":true},{"name":"Noor"}]}', 1, 1)"#,
            [],
        )
        .unwrap();
        assert_eq!(guess("Noor Khan").as_deref(), Some("Sam Lee"));

        set_self(&conn, &find_id(&conn, "Noor")).unwrap();
        assert!(ask("Noor Khan").is_none());
    }
}
