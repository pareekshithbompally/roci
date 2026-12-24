//! roci_people: fill in the card of a person, organization or project, or make two of them one.

use futures::future::BoxFuture;
use roci_core::knowledge::{
    ENTITY_KINDS, EntityEdit, EntityHit, EntityId, EntityProfile, MAX_ABOUT_CHARS, MAX_NAME_CHARS, SavedEntity,
    find_known, get_entity, get_self, merge_entities, save_entity, write_entities,
};
use roci_core::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{AgentTool, Args, Proposal, ToolContext, ToolData, ToolResult, core_error, fail, submit_proposal};
use crate::Result;

pub const PEOPLE_TOOL: &str = "roci_people";

const ACTIONS: [&str; 3] = ["create", "update", "combine"];
const CLEARABLE: [&str; 3] = ["organization", "role", "about"];

const DESCRIPTION: &str = "Suggest a change to the card of a person, organization or project in the user's work, or of the user: name, other names, emails, where they work, role, about. Meetings, to-dos and invitations are linked by these. update changes only the fields given; combine makes two cards that are the same one, which can't be undone. Get IDs with roci_knowledge find in people_and_projects. The user approves it on a card: say you suggested it, never that it is saved. A loose fact goes to roci_memory.";

/// What a change to a card does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityAction {
    Create,
    Update,
    Combine,
}

/// One change to a card, as the approval shows it and the commit writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityChange {
    pub action: EntityAction,
    /// The card as it will be; for a combine, the one kept.
    pub edit: EntityEdit,
    /// The card before an update.
    pub original: Option<EntityProfile>,
    /// combine: the one that becomes part of it.
    pub other: Option<EntityHit>,
}

/// The change in one line, as the model reads it.
pub(super) fn describe_entity_change(change: &EntityChange) -> String {
    let (kind, name) = (&change.edit.entity_type, &change.edit.profile.name);
    let who = if change.edit.is_self {
        format!("the user's own card, \"{name}\"")
    } else {
        format!("{kind} \"{name}\"")
    };
    match (change.action, &change.other) {
        (EntityAction::Create, _) => format!("create {who}"),
        (EntityAction::Combine, Some(other)) => format!("combine \"{}\" into {who}", other.name),
        _ => format!("update {who}"),
    }
}

/// Writes one approved change, by the same code as the card's own Edit.
pub async fn commit_entity_change(store: &Store, change: &EntityChange) -> Result<()> {
    let EntityChange { edit, other, .. } = change.clone();
    write_entities(store, move |conn| {
        let now = roci_core::now_ms();
        if let (Some(other), Some(keep)) = (other, &edit.id) {
            return merge_entities(conn, keep, &other.id, now);
        }
        match save_entity(conn, edit, now)? {
            SavedEntity::Saved(_) => Ok(()),
            SavedEntity::Known(known) => Err(roci_core::Error::InvalidInput(format!(
                "Already known by that name: {}",
                list_known(&known)
            ))),
        }
    })
    .await?;
    Ok(())
}

fn list_known(known: &[EntityHit]) -> String {
    let named = known
        .iter()
        .map(|hit| format!("\"{}\" (ID: {})", hit.name, hit.id.as_str()));
    named.collect::<Vec<_>>().join(", ")
}

/// The call, checked.
struct Input {
    action: &'static str,
    id: Option<String>,
    other_id: Option<String>,
    is_user: bool,
    kind: Option<&'static str>,
    name: Option<String>,
    other_names: Option<Vec<String>>,
    emails: Option<Vec<String>>,
    organization: Option<String>,
    role: Option<String>,
    about: Option<String>,
    clear: Vec<&'static str>,
}

/// A list of texts, when given.
fn read_texts(args: &mut Args, field: &str) -> Option<Vec<String>> {
    let value = args.get_value(field)?.clone();
    let texts = value
        .as_array()
        .and_then(|list| list.iter().map(|v| v.as_str().map(str::to_owned)).collect());
    if texts.is_none() {
        args.add_problem(field, "Give a list of texts.");
    }
    texts
}

impl Input {
    fn read(args: &mut Args) -> Self {
        Self {
            action: args.require_choice("action", &ACTIONS).unwrap_or("update"),
            id: args.read_id("entity_id"),
            other_id: args.read_id("other_id"),
            is_user: args.read_bool("is_user").unwrap_or_default(),
            kind: args.read_choice("type", &ENTITY_KINDS, None),
            name: args.read_text_max("name", MAX_NAME_CHARS),
            other_names: read_texts(args, "other_names"),
            emails: read_texts(args, "emails"),
            organization: args.read_text_max("organization", MAX_NAME_CHARS),
            role: args.read_text_max("role", MAX_NAME_CHARS),
            about: args.read_text_max("about", MAX_ABOUT_CHARS),
            clear: args.read_choices("clear", &CLEARABLE),
        }
    }

    /// `profile` with the fields this call gives.
    fn fill(self, mut profile: EntityProfile) -> EntityProfile {
        let given = |field: &str, new: Option<String>, was: Option<String>| {
            if self.clear.contains(&field) { None } else { new.or(was) }
        };
        profile.organization = given("organization", self.organization, profile.organization);
        profile.role = given("role", self.role, profile.role);
        profile.about = given("about", self.about, profile.about);
        profile.name = self.name.unwrap_or(profile.name);
        profile.other_names = self.other_names.unwrap_or(profile.other_names);
        profile.emails = self.emails.unwrap_or(profile.emails);
        profile
    }
}

pub struct PeopleTool {
    data: ToolData,
}

impl PeopleTool {
    pub fn new(data: ToolData) -> Self {
        Self { data }
    }

    /// The card with this id, or the error the model can act on.
    async fn read_card(&self, id: String) -> Result<std::result::Result<(EntityHit, EntityProfile), ToolResult>> {
        let entity_id = EntityId(id.clone());
        let detail = self
            .data
            .store
            .read_blocking(move |conn| get_entity(conn, &entity_id))
            .await
            .map_err(|e| core_error(PEOPLE_TOOL, e))?;
        Ok(detail.map(|detail| (detail.entity, detail.profile)).ok_or_else(|| {
            fail(format!(
                "Nothing known has the ID \"{id}\". Get IDs with roci_knowledge find in people_and_projects."
            ))
        }))
    }

    /// Proposes `change`, unless another card goes by one of its names.
    async fn propose(&self, change: EntityChange, context: &ToolContext) -> Result<ToolResult> {
        let edit = change.edit.clone();
        let known = self.data.store.read_blocking(move |conn| find_known(conn, &edit)).await;
        match known {
            Ok(known) if known.is_empty() => submit_proposal(Proposal::Entity(Box::new(change)), context).await,
            Ok(known) => Ok(fail(format!(
                "Already known by that name: {}. Update that card, or combine the two if they are the same.",
                list_known(&known)
            ))),
            Err(roci_core::Error::InvalidInput(problem)) => Ok(fail(problem)),
            Err(error) => Err(core_error(PEOPLE_TOOL, error)),
        }
    }

    async fn create(&self, input: Input, context: &ToolContext) -> Result<ToolResult> {
        let (Some(kind), true) = (input.kind, input.name.is_some()) else {
            return Ok(fail("create needs type and name."));
        };
        let edit = EntityEdit {
            id: None,
            entity_type: kind.into(),
            is_self: false,
            combine: false,
            profile: input.fill(EntityProfile::default()),
        };
        let change = EntityChange {
            action: EntityAction::Create,
            edit,
            original: None,
            other: None,
        };
        self.propose(change, context).await
    }

    async fn update(&self, mut input: Input, context: &ToolContext) -> Result<ToolResult> {
        let user = self
            .data
            .store
            .read_blocking(get_self)
            .await
            .map_err(|e| core_error(PEOPLE_TOOL, e))?;
        if input.is_user && input.id.is_none() {
            input.id = user.as_ref().map(|user| user.id.0.clone());
        }
        let is_self = input.is_user || user.is_some_and(|user| Some(&user.id.0) == input.id.as_ref());
        let (id, kind, original) = match input.id.clone() {
            Some(id) => match self.read_card(id).await? {
                Ok((entity, profile)) => (Some(entity.id), entity.entity_type, Some(profile)),
                Err(missing) => return Ok(missing),
            },
            None if input.is_user && input.name.is_some() => (None, "person".to_owned(), None),
            None if input.is_user => return Ok(fail("The user has no card yet: give their name.")),
            None => return Ok(fail("update needs entity_id, or is_user for the user's own card.")),
        };
        let profile = input.fill(original.clone().unwrap_or_default());
        if original.as_ref() == Some(&profile) {
            return Ok(fail("The card says this already. Nothing to do."));
        }
        let edit = EntityEdit {
            id,
            entity_type: kind,
            profile,
            is_self,
            combine: false,
        };
        let change = EntityChange {
            action: EntityAction::Update,
            edit,
            original,
            other: None,
        };
        self.propose(change, context).await
    }

    async fn combine(&self, input: Input, context: &ToolContext) -> Result<ToolResult> {
        let (Some(id), Some(other_id)) = (input.id, input.other_id) else {
            return Ok(fail("combine needs entity_id, the one to keep, and other_id."));
        };
        let (kept, other) = match (self.read_card(id).await?, self.read_card(other_id).await?) {
            (Ok(kept), Ok(other)) => (kept, other),
            (Err(missing), _) | (_, Err(missing)) => return Ok(missing),
        };
        if kept.0.id == other.0.id || kept.0.entity_type != other.0.entity_type {
            return Ok(fail("Only two different cards of the same type can be combined."));
        }
        let change = EntityChange {
            action: EntityAction::Combine,
            edit: EntityEdit {
                id: Some(kept.0.id),
                entity_type: kept.0.entity_type,
                profile: kept.1,
                is_self: false,
                combine: true,
            },
            original: None,
            other: Some(other.0),
        };
        submit_proposal(Proposal::Entity(Box::new(change)), context).await
    }
}

impl AgentTool for PeopleTool {
    fn name(&self) -> &str {
        PEOPLE_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    fn parameters(&self) -> Value {
        let text =
            |max: usize, what: &str| json!({ "type": "string", "minLength": 1, "maxLength": max, "description": what });
        let texts = |what: &str| json!({ "type": "array", "items": { "type": "string" }, "description": what });
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ACTIONS },
                "entity_id": { "type": "string", "description": "update: the card to change. combine: the one to keep." },
                "other_id": { "type": "string", "description": "combine: the one that becomes part of entity_id." },
                "is_user": { "type": "boolean", "description": "update: true for the user's own card, in place of entity_id." },
                "type": { "type": "string", "enum": ENTITY_KINDS, "description": "create: what it is." },
                "name": text(MAX_NAME_CHARS, "Its name. A name it had keeps working."),
                "other_names": texts("Every other name it goes by: the whole list as it should be."),
                "emails": texts("A person's addresses: the whole list as it should be."),
                "organization": text(MAX_NAME_CHARS, "Where a person works, or whom a project is for."),
                "role": text(MAX_NAME_CHARS, "A person's job, e.g. \"Product lead\"."),
                "about": text(MAX_ABOUT_CHARS, "A line or two about it."),
                "clear": { "type": "array", "items": { "type": "string", "enum": CLEARABLE }, "description": "update: the fields to empty." }
            },
            "required": ["action"]
        })
    }

    fn writes(&self) -> bool {
        true
    }

    fn deferred(&self) -> bool {
        true
    }

    fn execute<'a>(&'a self, args: Value, context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let input = Input::read(&mut args);
            if let Some(bad) = args.finish_args(PEOPLE_TOOL) {
                return Ok(bad);
            }
            match input.action {
                "create" => self.create(input, context).await,
                "combine" => self.combine(input, context).await,
                _ => self.update(input, context).await,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::run_tool;
    use crate::tools::testing::{chat_context, open_test_data};

    // An approved change writes only the fields it named, and a name someone else has is never taken over unasked.
    #[tokio::test]
    async fn a_card_changes_only_where_it_was_told_to() {
        let data = open_test_data();
        let tool = PeopleTool::new(data.clone());
        let (context, approval) = chat_context();
        let call = async |args: Value| run_tool(&tool, args, &context, "call").await;
        let approve = async || {
            let Some(Proposal::Entity(change)) = approval.asked.lock().pop() else {
                panic!("nothing was proposed");
            };
            commit_entity_change(&data.store, &change).await.unwrap();
        };
        call(json!({ "action": "create", "type": "person", "name": "Sam Rivera", "role": "Engineer", "emails": ["sam@example.com"] })).await;
        approve().await;
        call(json!({ "action": "update", "is_user": true, "name": "Noor Khan" })).await;
        approve().await;
        let user = data.store.read_blocking(get_self).await.unwrap().unwrap();
        assert_eq!(user.name, "Noor Khan");

        let sam = data
            .store
            .read_blocking(|conn| roci_core::knowledge::find_entities(conn, "Sam", None, 1))
            .await
            .unwrap()
            .remove(0)
            .entity
            .id;
        call(json!({ "action": "update", "entity_id": sam.as_str(), "about": "Runs the beta.", "clear": ["role"] }))
            .await;
        approve().await;
        let id = sam.clone();
        let card = data
            .store
            .read_blocking(move |conn| get_entity(conn, &id))
            .await
            .unwrap()
            .unwrap()
            .profile;
        assert_eq!((card.role, card.about.as_deref()), (None, Some("Runs the beta.")));
        assert_eq!(card.emails, ["sam@example.com"]);

        let taken = call(json!({ "action": "update", "is_user": true, "other_names": ["sam rivera"] })).await;
        assert!(taken.is_error && approval.asked.lock().is_empty(), "{}", taken.content);
    }
}
