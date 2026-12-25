//! An entity's card: what the user says about a person, organization or project, which wins over what meetings say.

use std::collections::HashSet;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::entities::{EntityHit, delete_entity, delete_orphans, merge_into};
use super::graph::{RELATES, link_nodes, query_ids, query_rows, run_cypher};
use super::meetings::{admit_entity, link_heard, link_meeting};
use super::names::{
    SELF_NAME, add_other_name, dismiss_name, find_current_id, find_entity, find_self, list_other_names, name_self,
    normalize_name, resolve_entity, restore_name,
};
use super::pages::get_hit;
use super::{EntityId, EntityRef, MAX_NAME_CHARS, ORGANIZATION, PERSON, PROJECT, check_text, find_label};
use crate::meetings::MeetingId;
use crate::{Error, Result, collapse_spaces};

/// Longest text about an entity.
pub const MAX_ABOUT_CHARS: usize = 1_000;
/// Most other names, and most emails, one entity goes by.
const MAX_OTHER_NAMES: usize = 20;
/// Where a relation comes from when the user said it, not a meeting.
pub(super) const USER_SOURCE: &str = "user";

/// What a card says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct EntityProfile {
    pub name: String,
    pub other_names: Vec<String>,
    /// A person's.
    pub emails: Vec<String>,
    /// Where a person works, or whom a project is for.
    pub organization: Option<String>,
    /// A person's.
    pub role: Option<String>,
    pub about: Option<String>,
}

/// A card as the user filled it in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityEdit {
    /// None: a new one (for the user's own card, the person they already are).
    pub id: Option<EntityId>,
    pub entity_type: String,
    pub profile: EntityProfile,
    /// This is the user's own card.
    pub is_self: bool,
    /// Others known by one of these names are the same: combine them, which can't be undone.
    pub combine: bool,
}

/// What came of saving a card.
#[derive(Debug)]
pub enum SavedEntity {
    Saved(EntityId),
    /// Nothing was saved: these others go by one of its names, and the user hasn't said they are the same.
    Known(Vec<EntityHit>),
}

/// An entity's own fields on the graph.
#[derive(Debug, Deserialize)]
struct Node {
    name: String,
    kind: String,
    role: Option<String>,
    about: Option<String>,
    edited: Option<bool>,
}

impl EntityProfile {
    /// Fills what this leaves blank from `other`, a card of the same entity, and goes by its names too.
    fn absorb(&mut self, other: Self) {
        self.organization = self.organization.take().or(other.organization);
        self.role = self.role.take().or(other.role);
        self.about = self.about.take().or(other.about);
        self.emails.extend(other.emails);
        self.other_names.push(other.name);
        self.other_names.extend(other.other_names);
    }

    /// This card with what changed from `was` to `new`; None where it holds something else than either.
    fn revise(self, was: &Self, new: Self) -> Option<Self> {
        Some(Self {
            name: revise_field(Some(self.name), Some(&was.name), Some(new.name))??,
            other_names: revise_list(self.other_names, &was.other_names, new.other_names),
            emails: revise_list(self.emails, &was.emails, new.emails),
            organization: revise_field(self.organization, was.organization.as_ref(), new.organization)?,
            role: revise_field(self.role, was.role.as_ref(), new.role)?,
            about: revise_field(self.about, was.about.as_ref(), new.about)?,
        })
    }

    /// Every name it goes by.
    fn list_names(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.name).chain(&self.other_names).chain(&self.emails)
    }

    /// Every name it goes by, as lookups compare them.
    fn list_keys(&self) -> HashSet<String> {
        self.list_names().map(|name| normalize_name(name)).collect()
    }
}

/// A field that went from `was` to `new`, on a card that has `now`; None when it was changed to something else meanwhile.
fn revise_field(now: Option<String>, was: Option<&String>, new: Option<String>) -> Option<Option<String>> {
    if new.as_ref() == was || new == now {
        return Some(now);
    }
    (now.as_ref() == was).then_some(new)
}

/// A list with what was added and taken out between `was` and `new`.
fn revise_list(mut now: Vec<String>, was: &[String], new: Vec<String>) -> Vec<String> {
    now.retain(|text| new.contains(text) || !was.contains(text));
    let added = new.into_iter().filter(|text| !was.contains(text));
    for text in added {
        if !now.contains(&text) {
            now.push(text);
        }
    }
    now
}

fn read_node(conn: &Connection, id: &EntityId) -> Result<Node> {
    query_rows(
        conn,
        "MATCH (e {id: $id}) WHERE e.kind IS NOT NULL
         RETURN e.name AS name, e.kind AS kind, e.role AS role, e.about AS about, e.edited AS edited",
        json!({ "id": id }),
    )?
    .pop()
    .ok_or_else(|| Error::NotFound("That entity is no longer there".into()))
}

/// What an entity is; an error when it is gone.
pub(super) fn read_kind(conn: &Connection, id: &EntityId) -> Result<String> {
    Ok(read_node(conn, id)?.kind)
}

/// Whether the user filled in this card: what they left blank stays blank.
pub(super) fn is_edited(conn: &Connection, id: &EntityId) -> Result<bool> {
    Ok(read_node(conn, id)?.edited == Some(true))
}

/// The organization the user put it with.
fn find_organization(conn: &Connection, id: &EntityId) -> Result<Vec<(String, String)>> {
    #[derive(Deserialize)]
    struct Stated {
        id: String,
        name: String,
    }
    let stated = query_rows::<Stated>(
        conn,
        "MATCH ({id: $id})-[:RELATES {source: $source}]->(o) RETURN o.id AS id, o.name AS name",
        json!({ "id": id, "source": USER_SOURCE }),
    )?;
    Ok(stated.into_iter().map(|o| (o.id, o.name)).collect())
}

/// What the user's card of an entity says, with every name it goes by.
pub(super) fn read_profile(conn: &Connection, id: &EntityId) -> Result<EntityProfile> {
    let node = read_node(conn, id)?;
    let (emails, other_names) = list_other_names(conn, id)?
        .into_iter()
        .partition(|name| name.contains('@'));
    Ok(EntityProfile {
        name: node.name,
        other_names,
        emails,
        organization: find_organization(conn, id)?.into_iter().next().map(|(_, name)| name),
        role: node.role.filter(|role| !role.is_empty()),
        about: node.about.filter(|about| !about.is_empty()),
    })
}

/// The user's own card; none until they say who they are.
pub fn get_self_profile(conn: &Connection) -> Result<Option<EntityProfile>> {
    find_self(conn)?.map(|id| read_profile(conn, &id)).transpose()
}

/// An optional field: trimmed, none when blank.
fn check_optional(text: Option<String>, max: usize, what: &str) -> Result<Option<String>> {
    match text.filter(|text| !text.trim().is_empty()) {
        Some(text) => check_text(&text, max, what).map(Some),
        None => Ok(None),
    }
}

/// These names checked, each once however it is written, without those in `taken`.
fn check_names(names: Vec<String>, what: &str, taken: &mut Vec<String>) -> Result<Vec<String>> {
    let mut kept = Vec::new();
    for name in names.iter().filter(|name| !name.trim().is_empty()) {
        let name = collapse_spaces(&check_text(name, MAX_NAME_CHARS, what)?);
        let key = normalize_name(&name);
        if key == SELF_NAME {
            return Err(Error::InvalidInput("\"You\" isn't a name".into()));
        }
        if !taken.contains(&key) {
            taken.push(key);
            kept.push(name);
        }
    }
    if kept.len() > MAX_OTHER_NAMES {
        return Err(Error::InvalidInput(format!("At most {MAX_OTHER_NAMES} of each {what}")));
    }
    Ok(kept)
}

/// The card with every field checked and tidied, and none its kind doesn't have.
fn check_profile(kind: &str, profile: EntityProfile) -> Result<EntityProfile> {
    find_label(kind)?;
    let mut taken = Vec::new();
    let name = check_names(vec![profile.name], "name", &mut taken)?
        .pop()
        .ok_or_else(|| Error::InvalidInput("A name can't be empty".into()))?;
    let is_person = kind == PERSON;
    // An address typed among the names is an email.
    let (typed, other_names): (Vec<String>, Vec<String>) = profile
        .other_names
        .into_iter()
        .partition(|name| is_person && name.contains('@'));
    let emails = if is_person {
        [profile.emails, typed].concat()
    } else {
        Vec::new()
    };
    if let Some(wrong) = emails
        .iter()
        .find(|email| !email.trim().is_empty() && !email.contains('@'))
    {
        return Err(Error::InvalidInput(format!("\"{wrong}\" isn't an email address")));
    }
    let organization = profile.organization.filter(|_| is_person || kind == PROJECT);
    Ok(EntityProfile {
        name,
        other_names: check_names(other_names, "other name", &mut taken)?,
        emails: check_names(emails, "email", &mut taken)?,
        organization: check_optional(organization, MAX_NAME_CHARS, "organization")?,
        role: check_optional(profile.role.filter(|_| is_person), MAX_NAME_CHARS, "role")?,
        about: check_optional(profile.about, MAX_ABOUT_CHARS, "description")?,
    })
}

/// The entities of `kind` that go by one of the card's names, but for `own`.
fn list_same(conn: &Connection, kind: &str, profile: &EntityProfile, own: Option<&EntityId>) -> Result<Vec<EntityId>> {
    let mut same = Vec::new();
    for name in profile.list_names() {
        if let Some(id) = find_entity(conn, kind, name)?
            && Some(&id) != own
            && !same.contains(&id)
        {
            same.push(id);
        }
    }
    Ok(same)
}

/// The others that go by one of a card's names: saving it would ask whether they are the same.
pub fn find_known(conn: &Connection, edit: &EntityEdit) -> Result<Vec<EntityHit>> {
    let profile = check_profile(&edit.entity_type, edit.profile.clone())?;
    let same = list_same(conn, &edit.entity_type, &profile, find_own(conn, edit)?.as_ref())?;
    read_hits(conn, &same)
}

fn read_hits(conn: &Connection, ids: &[EntityId]) -> Result<Vec<EntityHit>> {
    ids.iter()
        .filter_map(|id| get_hit(conn, id, true).transpose())
        .collect()
}

/// The entity a card is already of; none for a new one.
fn find_own(conn: &Connection, edit: &EntityEdit) -> Result<Option<EntityId>> {
    match &edit.id {
        Some(id) => find_current_id(conn, id).map(Some),
        None if edit.is_self => find_self(conn),
        None => Ok(None),
    }
}

/// Saves a card: every later meeting, to-do and invitation that uses one of its names means this entity.
pub fn save_entity(conn: &Connection, edit: EntityEdit, now: i64) -> Result<SavedEntity> {
    let tx = conn.unchecked_transaction()?;
    let saved = save_card(&tx, edit, now)?;
    tx.commit()?;
    Ok(saved)
}

/// Saves what `edit` changed in `original`, a card as the user was shown it, on the card as it is now; refused where both changed a field.
pub fn revise_entity(
    conn: &Connection,
    edit: EntityEdit,
    original: Option<&EntityProfile>,
    now: i64,
) -> Result<SavedEntity> {
    let (Some(id), Some(original)) = (&edit.id, original) else {
        return save_entity(conn, edit, now);
    };
    // Fails for one combined into another since: it isn't the card the user was shown.
    let current = read_profile(conn, id)?;
    let changed = format!("\"{}\" changed after this was proposed. Ask again.", current.name);
    let profile = current.revise(original, edit.profile).ok_or(Error::Conflict(changed))?;
    save_entity(conn, EntityEdit { profile, ..edit }, now)
}

/// `save_entity` in the caller's transaction; one it doesn't save writes nothing.
pub(super) fn save_card(conn: &Connection, edit: EntityEdit, now: i64) -> Result<SavedEntity> {
    if edit.is_self && edit.entity_type != PERSON {
        return Err(Error::InvalidInput("Only a person can be the user".into()));
    }
    let own = find_own(conn, &edit)?;
    if let Some(id) = &own
        && read_node(conn, id)?.kind != edit.entity_type
    {
        return Err(Error::InvalidInput("What it is can't be changed".into()));
    }
    let kind = edit.entity_type.as_str();
    let mut profile = check_profile(kind, edit.profile)?;
    let mut same = list_same(conn, kind, &profile, own.as_ref())?;
    if !edit.combine && !same.is_empty() {
        return Ok(SavedEntity::Known(read_hits(conn, &same)?));
    }
    let before = own.as_ref().map(|id| read_profile(conn, id)).transpose()?;
    for id in &same {
        profile.absorb(read_profile(conn, id)?);
    }
    let id = match own {
        Some(id) => id,
        None if same.is_empty() => {
            let entity = EntityRef {
                name: profile.name.clone(),
                entity_type: kind.into(),
            };
            resolve_entity(conn, &entity, now)?
        }
        None => same.remove(0),
    };
    for other in &same {
        merge_into(conn, &id, other)?;
    }
    write_profile(conn, &id, kind, profile, now)?;
    follow_names(conn, &id, kind, before.as_ref())?;
    if edit.is_self {
        become_self(conn, &id)?;
    }
    Ok(SavedEntity::Saved(id))
}

/// Links again the meetings that heard a name this card gained or lost since `before`; none of its names is removed any more.
fn follow_names(conn: &Connection, id: &EntityId, kind: &str, before: Option<&EntityProfile>) -> Result<()> {
    let now = read_profile(conn, id)?.list_keys();
    for name in &now {
        restore_name(conn, kind, name)?;
    }
    let before = before.map(EntityProfile::list_keys).unwrap_or_default();
    let changed: Vec<String> = now.symmetric_difference(&before).cloned().collect();
    link_heard(conn, kind, &changed)
}

/// Says which person the user is.
pub fn set_self(conn: &Connection, person: &EntityId) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    become_self(&tx, person)?;
    tx.commit()?;
    Ok(())
}

/// Makes "you" this person, and links them to the meetings that said it.
fn become_self(conn: &Connection, person: &EntityId) -> Result<()> {
    if find_self(conn)?.as_ref() == Some(person) {
        return Ok(());
    }
    name_self(conn, person)?;
    link_heard(conn, PERSON, &[SELF_NAME.to_string()])
}

/// Takes an entity out of People: its card, links and the memories about it. Its names stay in the meetings that said them.
pub fn remove_entity(conn: &Connection, id: &EntityId) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    // Fails for one combined into another since, whose card must not go in its place.
    let kind = read_kind(&tx, id)?;
    if find_self(&tx)?.as_ref() == Some(id) {
        return Err(Error::InvalidInput("Your own card can't be removed".into()));
    }
    let removed = json!({ "id": id });
    let meetings = query_ids(
        &tx,
        "MATCH (m:Meeting)-->({id: $id}) RETURN DISTINCT m.id AS id",
        removed.clone(),
    )?;
    let beside = query_ids(
        &tx,
        "MATCH ({id: $id})-[:RELATES]-(o) RETURN DISTINCT o.id AS id",
        removed.clone(),
    )?;
    for name in read_profile(&tx, id)?.list_names() {
        dismiss_name(&tx, &kind, name)?;
    }
    // Left about no one, a memory would be about the user.
    run_cypher(&tx, "MATCH (f:Fact)-[:ABOUT]->({id: $id}) DETACH DELETE f", removed)?;
    delete_entity(&tx, id.as_str())?;
    for meeting in meetings {
        link_meeting(&tx, &MeetingId(meeting))?;
    }
    delete_orphans(&tx, &beside)?;
    tx.commit()?;
    Ok(())
}

/// Writes a card in the caller's transaction; the name it had stays one it goes by.
fn write_profile(conn: &Connection, id: &EntityId, kind: &str, profile: EntityProfile, now: i64) -> Result<()> {
    let mut profile = profile;
    profile.other_names.push(read_node(conn, id)?.name);
    let profile = check_profile(kind, profile)?;
    run_cypher(
        conn,
        "MATCH (e {id: $id}) SET e.name = $name, e.key = $key, e.role = $role, e.about = $about,
             e.edited = true, e.updated_at = $now",
        json!({
            "id": id,
            "name": profile.name,
            "key": normalize_name(&profile.name),
            "role": profile.role.unwrap_or_default(),
            "about": profile.about.unwrap_or_default(),
            "now": now,
        }),
    )?;
    conn.execute(
        "DELETE FROM entity_names WHERE entity_id = ?1 AND name_key <> ?2",
        rusqlite::params![id, SELF_NAME],
    )?;
    for name in profile.other_names.iter().chain(&profile.emails) {
        add_other_name(conn, kind, name, id)?;
    }
    write_organization(conn, id, kind, profile.organization, now)
}

/// Puts an entity with `organization`, made when new, in place of the one the user put it with.
fn write_organization(
    conn: &Connection,
    id: &EntityId,
    kind: &str,
    organization: Option<String>,
    now: i64,
) -> Result<()> {
    let before: Vec<String> = find_organization(conn, id)?.into_iter().map(|(id, _)| id).collect();
    run_cypher(
        conn,
        "MATCH ({id: $id})-[r:RELATES {source: $source}]->() DELETE r",
        json!({ "id": id, "source": USER_SOURCE }),
    )?;
    if let Some(name) = organization {
        let entity = EntityRef {
            name,
            entity_type: ORGANIZATION.into(),
        };
        let organization = admit_entity(conn, &entity, now)?;
        let relation = if kind == PERSON { "works at" } else { "is for" };
        let params = json!({ "type": relation, "source": USER_SOURCE });
        link_nodes(conn, id.as_str(), organization.as_str(), RELATES, params)?;
    }
    delete_orphans(conn, &before)
}

/// Makes `other` the same entity as `keep`: its links, names and card move, and later summaries follow them.
pub fn merge_entities(conn: &Connection, keep: &EntityId, other: &EntityId, now: i64) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let (kept, merged) = (read_node(&tx, keep)?, read_node(&tx, other)?);
    if keep == other || kept.kind != merged.kind {
        return Err(Error::InvalidInput("Only two of the same kind can be the same".into()));
    }
    let edited = [&kept, &merged].iter().any(|node| node.edited == Some(true));
    let before = read_profile(&tx, keep)?;
    let mut profile = before.clone();
    profile.absorb(read_profile(&tx, other)?);
    merge_into(&tx, keep, other)?;
    if edited {
        write_profile(&tx, keep, &kept.kind, profile, now)?;
    }
    follow_names(&tx, keep, &kept.kind, Some(&before))?;
    tx.commit()?;
    Ok(())
}

/// Moves who the user is from Settings (a name, and what they said about themselves) onto their card.
pub(crate) fn adopt_settings_profile(conn: &Connection, name: &str, about: &str, now: i64) -> Result<()> {
    let own = find_self(conn)?;
    let mut profile = own
        .as_ref()
        .map(|id| read_profile(conn, id))
        .transpose()?
        .unwrap_or_default();
    let name = collapse_spaces(name);
    if !name.is_empty() && normalize_name(&name) != SELF_NAME {
        profile.name = name;
    }
    if profile.name.is_empty() {
        profile.name = "Me".into();
    }
    if !about.trim().is_empty() {
        profile.about = Some(about.chars().take(MAX_ABOUT_CHARS).collect());
    }
    // One other person by that name is them; two people known apart are never combined unasked.
    let known = find_entity(conn, PERSON, &profile.name)?;
    let id = match (own, known) {
        (Some(own), Some(known)) if own != known => {
            profile.name = read_node(conn, &own)?.name;
            own
        }
        (Some(own), _) => own,
        (None, Some(known)) => {
            profile.absorb(read_profile(conn, &known)?);
            known
        }
        (None, None) => {
            let person = EntityRef {
                name: profile.name.clone(),
                entity_type: PERSON.into(),
            };
            resolve_entity(conn, &person, now)?
        }
    };
    write_profile(conn, &id, PERSON, profile, now)?;
    name_self(conn, &id)
}

/// Those that stay with nothing linking to them: the user filled in the card, said a heard name is them, or it is the user.
pub(super) fn list_kept(conn: &Connection) -> Result<Vec<String>> {
    let mut kept = query_ids(conn, "MATCH (e) WHERE e.edited = true RETURN e.id AS id", json!({}))?;
    kept.extend(find_self(conn)?.map(|id| id.0));
    let mut chosen = conn.prepare("SELECT DISTINCT entity_id FROM meeting_names WHERE entity_id IS NOT NULL")?;
    for id in chosen.query_map([], |row| row.get(0))? {
        kept.push(id?);
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::testing::{discuss, find_id, hear};
    use crate::knowledge::{forget_meeting_knowledge, get_entity, get_self};
    use crate::meetings::open_test_db;
    use crate::settings::values::{SettingsSetInput, set_setting};

    fn edit(name: &str, other_names: &[&str]) -> EntityEdit {
        EntityEdit {
            id: None,
            entity_type: PERSON.into(),
            profile: EntityProfile {
                name: name.into(),
                other_names: other_names.iter().map(|name| (*name).into()).collect(),
                ..EntityProfile::default()
            },
            is_self: true,
            combine: false,
        }
    }

    // The user's card asks before it takes over someone known, then every meeting that says that name means them.
    #[test]
    fn the_users_card_takes_in_who_meetings_call_them() {
        let conn = open_test_db();
        discuss(&conn, "m1", 1, &["Noor", "Sam"]);
        let mut card = edit("Noor Khan", &["Noor", "NK"]);
        card.profile.emails = vec!["noor@example.com".into()];
        card.profile.organization = Some("Crestline".into());
        card.profile.role = Some("Product lead".into());

        let SavedEntity::Known(known) = save_entity(&conn, card.clone(), 2).unwrap() else {
            panic!("saved without asking");
        };
        assert_eq!(known.iter().map(|hit| hit.name.as_str()).collect::<Vec<_>>(), ["Noor"]);
        assert!(get_self(&conn).unwrap().is_none());

        card.combine = true;
        let SavedEntity::Saved(me) = save_entity(&conn, card, 2).unwrap() else {
            panic!("not saved");
        };
        hear(&conn, "m2", 1, &["NK"]);
        let page = get_entity(&conn, &me).unwrap().unwrap();
        assert_eq!((page.entity.name.as_str(), page.meetings.len()), ("Noor Khan", 2));
        assert_eq!(page.profile.other_names, ["NK", "Noor"], "as they were typed");
        assert_eq!(page.profile.emails, ["noor@example.com"]);
        assert_eq!(page.belongs_to.unwrap().other, "Crestline");
        assert_eq!(
            get_self_profile(&conn).unwrap().unwrap().role.as_deref(),
            Some("Product lead")
        );
    }

    // A card stays as filled in: a rename keeps the old name working, a blank stays blank, and no lost meeting removes it.
    #[test]
    fn a_card_outlives_its_meetings_and_keeps_its_old_name() {
        let conn = open_test_db();
        discuss(&conn, "m1", 1, &["Smithe"]);
        let id = find_id(&conn, "Smithe");
        let mut card = edit("Smith", &[]);
        (card.id, card.is_self) = (Some(id.clone()), false);
        card.profile.organization = Some("Acme".into());
        save_entity(&conn, card.clone(), 2).unwrap();
        hear(&conn, "m2", 1, &["Smithe"]);
        assert_eq!(get_entity(&conn, &id).unwrap().unwrap().meetings.len(), 2);

        card.profile.organization = None;
        card.profile.other_names = vec!["Smithe".into()];
        save_entity(&conn, card, 3).unwrap();
        assert!(
            find_entity(&conn, ORGANIZATION, "Acme").unwrap().is_none(),
            "nothing else is of it"
        );
        for meeting in ["m1", "m2"] {
            forget_meeting_knowledge(&conn, &meeting.into()).unwrap();
        }
        let off = SettingsSetInput {
            key: "personalization".into(),
            value: r#"{"memory":{"enabled":false}}"#.into(),
        };
        set_setting(&conn, &off).unwrap();
        let page = get_entity(&conn, &id).unwrap().unwrap();
        assert_eq!((page.entity.name.as_str(), page.belongs_to.is_none()), ("Smith", true));
        assert_eq!(page.profile.other_names, ["Smithe"]);
    }
}
