//! Changes to People as the user approves them: what each says, and how they are saved.

use roci_core::Error;
use roci_core::knowledge::{
    EntityEdit, EntityHit, EntityProfile, EntityRef, HeardIn, SavedEntity, find_heard_in, get_entity, link_name,
    merge_entities, remove_entity, revise_entity, save_entity, write_entities,
};
use roci_core::store::Store;
use serde::{Deserialize, Serialize};

use crate::Result;

/// What a change to a card does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityAction {
    Create,
    Update,
    Combine,
    /// Says a name in one meeting is this card.
    Link,
    Remove,
}

/// One change to a card, as the approval shows it and the commit writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityChange {
    pub action: EntityAction,
    /// The card as it will be; for a combine, the one kept; for a link or a removal, as it is.
    pub edit: EntityEdit,
    /// The card before an update.
    pub original: Option<EntityProfile>,
    /// combine: the one that becomes part of it.
    pub other: Option<EntityHit>,
    /// link: the name that is this card, as its meeting had it.
    #[serde(default)]
    pub heard: Option<HeardIn>,
    /// remove: how many memories go with it.
    #[serde(default)]
    pub memory_count: i64,
    /// Why, in the model's words.
    #[serde(default)]
    pub reason: Option<String>,
    /// The user left it out.
    #[serde(default)]
    pub left_out: bool,
    /// Why it couldn't be saved once approved.
    #[serde(default)]
    pub problem: Option<String>,
}

impl EntityChange {
    pub(super) fn new(action: EntityAction, edit: EntityEdit) -> Self {
        Self {
            action,
            edit,
            original: None,
            other: None,
            heard: None,
            memory_count: 0,
            reason: None,
            left_out: false,
            problem: None,
        }
    }
}

/// The change in one line, as the model reads it.
pub(in crate::tools) fn describe_entity_change(change: &EntityChange) -> String {
    let (kind, name) = (&change.edit.entity_type, &change.edit.profile.name);
    let who = if change.edit.is_self {
        format!("the user's own card, \"{name}\"")
    } else {
        format!("{kind} \"{name}\"")
    };
    match (change.action, &change.other, &change.heard) {
        (EntityAction::Create, ..) => format!("create {who}"),
        (EntityAction::Combine, Some(other), _) => format!("combine \"{}\" into {who}", other.name),
        (EntityAction::Link, _, Some(heard)) => {
            format!(
                "link \"{}\" in the meeting \"{}\" to {who}",
                heard.name, heard.meeting.title
            )
        }
        (EntityAction::Remove, ..) => format!("remove {who} from People"),
        _ => format!("update {who}"),
    }
}

/// Several changes, each on a line with what became of it.
pub(in crate::tools) fn describe_entity_changes(changes: &[EntityChange]) -> String {
    let lines = changes.iter().map(|change| {
        let what = describe_entity_change(change);
        match &change.problem {
            _ if change.left_out => format!("- {what} (the user left it out)"),
            Some(problem) => format!("- {what} (not saved: {problem})"),
            None => format!("- {what}"),
        }
    });
    format!("changes to People:\n{}", lines.collect::<Vec<_>>().join("\n"))
}

/// Writes one approved change, by the same code as the card's own controls.
pub async fn commit_entity_change(store: &Store, change: &EntityChange) -> Result<()> {
    let saved = commit_entity_changes(store, vec![change.clone()]).await?;
    Ok(saved.into_iter().collect::<roci_core::Result<()>>()?)
}

/// Writes approved changes in order, each whole or not at all; what became of each.
pub async fn commit_entity_changes(store: &Store, changes: Vec<EntityChange>) -> Result<Vec<roci_core::Result<()>>> {
    let written = write_entities(store, move |conn| {
        let now = roci_core::now_ms();
        let saved = changes.into_iter().map(|change| {
            let EntityChange { edit, original, .. } = change;
            match (change.action, edit.id.clone(), change.other, change.heard) {
                (EntityAction::Create, ..) => check_saved(save_entity(conn, edit, now)?),
                (EntityAction::Update, ..) => check_saved(revise_entity(conn, edit, original.as_ref(), now)?),
                (EntityAction::Combine, Some(keep), Some(other), _) => merge_entities(conn, &keep, &other.id, now),
                (EntityAction::Link, Some(id), _, Some(heard)) => {
                    let name = EntityRef {
                        name: heard.name.clone(),
                        entity_type: edit.entity_type,
                    };
                    check_unplaced(&heard, find_heard_in(conn, &heard.meeting.id, &name)?.as_ref())?;
                    link_name(conn, &heard.meeting.id, &name, Some(&id), now).map(drop)
                }
                (EntityAction::Remove, Some(id), ..) => {
                    let memories = get_entity(conn, &id)?.map_or(0, |card| card.memory_count);
                    if memories > change.memory_count {
                        return Err(make_conflict(&edit.profile.name));
                    }
                    remove_entity(conn, &id)
                }
                _ => Err(Error::InvalidInput("This change can't be read.".into())),
            }
        });
        Ok(saved.collect())
    });
    Ok(written.await?)
}

/// An error when others go by one of a card's names: nothing was saved.
fn check_saved(saved: SavedEntity) -> roci_core::Result<()> {
    match saved {
        SavedEntity::Saved(_) => Ok(()),
        SavedEntity::Known(known) => Err(Error::InvalidInput(format!(
            "Already in People by that name: {}",
            list_known(&known)
        ))),
    }
}

/// An error when the user has said who a name is since the link was proposed: their choice stands.
fn check_unplaced(proposed: &HeardIn, now: Option<&HeardIn>) -> roci_core::Result<()> {
    let said = |heard: &HeardIn| heard.by_user.then(|| heard.entity_id.clone());
    match now {
        Some(now) if now.by_user && said(now) != said(proposed) => Err(make_conflict(&proposed.name)),
        _ => Ok(()),
    }
}

fn make_conflict(name: &str) -> Error {
    Error::Conflict(format!("\"{name}\" changed after this was proposed. Ask again."))
}

pub(super) fn list_known(known: &[EntityHit]) -> String {
    let named = known
        .iter()
        .map(|hit| format!("\"{}\" (ID: {})", hit.name, hit.id.as_str()));
    named.collect::<Vec<_>>().join(", ")
}
