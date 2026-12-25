//! roci_people: suggest who belongs in People, and what their cards say.

pub mod change;

use futures::future::BoxFuture;
use roci_core::knowledge::{
    ENTITY_KINDS, EntityDetail, EntityEdit, EntityId, EntityProfile, EntityRef, MAX_ABOUT_CHARS, MAX_NAME_CHARS,
    find_heard_in, find_known, get_entity, get_self,
};
use roci_core::meetings::MeetingId;
use serde_json::{Map, Value, json};

use self::change::{EntityAction, EntityChange, list_known};
use super::{AgentTool, Args, Proposal, ToolContext, ToolData, ToolResult, core_error, fail, submit_proposal};
use crate::Result;

pub const PEOPLE_TOOL: &str = "roci_people";

const ACTIONS: [&str; 5] = ["create", "update", "combine", "link", "remove"];
const CLEARABLE: [&str; 3] = ["organization", "role", "about"];
/// Most changes one call suggests.
const MAX_CHANGES: usize = 20;
/// Longest reason for a change.
const MAX_REASON_CHARS: usize = 200;

const DESCRIPTION: &str = "Suggest changes to People: the cards of the people, organizations and projects the user works with, and the user's own card. Someone belongs in People when the user meets them, works with them, or owes or is owed something by them; not when they are only talked about, in a video, an author or a public figure. Put everything you suggest in one call: the user ticks the changes they want on one card and approves. Say you suggested them, never that they are saved. To review who belongs, first read roci_knowledge find in names_in_meetings and in people_and_projects, and the meeting where a name alone doesn't settle it. Base every change on those results or the user's words, never on a guess: when you are unsure of someone, leave them out and ask the user. A loose fact goes to roci_memory.";

/// One change of a call, checked.
struct Input {
    action: &'static str,
    reason: Option<String>,
    meeting_id: Option<String>,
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
            reason: args.read_text_max("reason", MAX_REASON_CHARS),
            meeting_id: args.read_id("meeting_id"),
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

/// A change ready to propose, or what is wrong with it, for the model to put right.
type Checked = std::result::Result<EntityChange, String>;

/// A change that takes a card as it is.
fn make_card_change(action: EntityAction, card: EntityDetail) -> EntityChange {
    let edit = EntityEdit {
        id: Some(card.entity.id),
        entity_type: card.entity.entity_type,
        profile: card.profile,
        is_self: false,
        combine: false,
    };
    EntityChange::new(action, edit)
}

pub struct PeopleTool {
    data: ToolData,
}

impl PeopleTool {
    pub fn new(data: ToolData) -> Self {
        Self { data }
    }

    /// The card with this id, or what to tell the model.
    async fn read_card(&self, id: String) -> Result<std::result::Result<EntityDetail, String>> {
        let entity_id = EntityId(id.clone());
        let detail = self
            .data
            .store
            .read_blocking(move |conn| get_entity(conn, &entity_id))
            .await
            .map_err(|e| core_error(PEOPLE_TOOL, e))?;
        Ok(detail.ok_or_else(|| {
            format!("Nothing in People has the ID \"{id}\". Get IDs with roci_knowledge find in people_and_projects.")
        }))
    }

    /// The id of the user's own card; none until they say who they are.
    async fn read_self(&self) -> Result<Option<EntityId>> {
        let user = self.data.store.read_blocking(get_self).await;
        Ok(user.map_err(|e| core_error(PEOPLE_TOOL, e))?.map(|user| user.id))
    }

    /// `change`, unless another card goes by one of its names.
    async fn check_names(&self, change: EntityChange) -> Result<Checked> {
        let edit = change.edit.clone();
        let known = self.data.store.read_blocking(move |conn| find_known(conn, &edit)).await;
        match known {
            Ok(known) if known.is_empty() => Ok(Ok(change)),
            Ok(known) => Ok(Err(format!(
                "Already in People by that name: {}. Update that card, or combine the two if they are the same.",
                list_known(&known)
            ))),
            Err(roci_core::Error::InvalidInput(problem)) => Ok(Err(problem)),
            Err(error) => Err(core_error(PEOPLE_TOOL, error)),
        }
    }

    async fn check(&self, mut input: Input) -> Result<Checked> {
        let reason = input.reason.take();
        let checked = match input.action {
            "create" => self.create(input).await?,
            "combine" => self.combine(input).await?,
            "link" => self.link(input).await?,
            "remove" => self.remove(input).await?,
            _ => self.update(input).await?,
        };
        Ok(checked.map(|change| EntityChange { reason, ..change }))
    }

    async fn create(&self, input: Input) -> Result<Checked> {
        let (Some(kind), true) = (input.kind, input.name.is_some()) else {
            return Ok(Err("create needs type and name.".into()));
        };
        let edit = EntityEdit {
            id: None,
            entity_type: kind.into(),
            is_self: false,
            combine: false,
            profile: input.fill(EntityProfile::default()),
        };
        self.check_names(EntityChange::new(EntityAction::Create, edit)).await
    }

    async fn update(&self, mut input: Input) -> Result<Checked> {
        let user = self.read_self().await?;
        if input.is_user && input.id.is_none() {
            input.id = user.as_ref().map(|user| user.0.clone());
        }
        let (id, kind, original) = match input.id.clone() {
            Some(id) => match self.read_card(id).await? {
                Ok(card) => (Some(card.entity.id), card.entity.entity_type, Some(card.profile)),
                Err(missing) => return Ok(Err(missing)),
            },
            None if input.is_user && input.name.is_some() => (None, "person".to_owned(), None),
            None if input.is_user => return Ok(Err("The user has no card yet: give their name.".into())),
            None => return Ok(Err("update needs entity_id, or is_user for the user's own card.".into())),
        };
        let is_self = input.is_user || (id.is_some() && id == user);
        let profile = input.fill(original.clone().unwrap_or_default());
        if original.as_ref() == Some(&profile) {
            return Ok(Err("The card says this already. Leave this change out.".into()));
        }
        let edit = EntityEdit {
            id,
            entity_type: kind,
            profile,
            is_self,
            combine: false,
        };
        self.check_names(EntityChange {
            original,
            ..EntityChange::new(EntityAction::Update, edit)
        })
        .await
    }

    async fn combine(&self, input: Input) -> Result<Checked> {
        let (Some(id), Some(other_id)) = (input.id, input.other_id) else {
            return Ok(Err("combine needs entity_id, the one to keep, and other_id.".into()));
        };
        let (kept, other) = match (self.read_card(id).await?, self.read_card(other_id).await?) {
            (Ok(kept), Ok(other)) => (kept, other.entity),
            (Err(missing), _) | (_, Err(missing)) => return Ok(Err(missing)),
        };
        if kept.entity.id == other.id || kept.entity.entity_type != other.entity_type {
            return Ok(Err("Only two different cards of the same type can be combined.".into()));
        }
        Ok(Ok(EntityChange {
            other: Some(other),
            ..make_card_change(EntityAction::Combine, kept)
        }))
    }

    async fn link(&self, input: Input) -> Result<Checked> {
        let (Some(id), Some(meeting_id), Some(name)) = (input.id, input.meeting_id, input.name) else {
            return Ok(Err(
                "link needs entity_id, meeting_id, and name as the meeting has it.".into()
            ));
        };
        let card = match self.read_card(id).await? {
            Ok(card) => card,
            Err(missing) => return Ok(Err(missing)),
        };
        let missing = format!(
            "The meeting \"{meeting_id}\" has no {} \"{name}\".",
            card.entity.entity_type
        );
        let named = EntityRef {
            name,
            entity_type: card.entity.entity_type.clone(),
        };
        let heard = self
            .data
            .store
            .read_blocking(move |conn| find_heard_in(conn, &MeetingId(meeting_id), &named))
            .await
            .map_err(|e| core_error(PEOPLE_TOOL, e))?;
        Ok(match heard {
            None => Err(missing),
            Some(heard) if heard.entity_id.as_ref() == Some(&card.entity.id) => {
                Err("That name is linked to this card already. Leave this change out.".into())
            }
            Some(heard) => Ok(EntityChange {
                heard: Some(heard),
                ..make_card_change(EntityAction::Link, card)
            }),
        })
    }

    async fn remove(&self, input: Input) -> Result<Checked> {
        let Some(id) = input.id else {
            return Ok(Err("remove needs entity_id.".into()));
        };
        let card = match self.read_card(id).await? {
            Ok(card) => card,
            Err(missing) => return Ok(Err(missing)),
        };
        if self.read_self().await?.as_ref() == Some(&card.entity.id) {
            return Ok(Err("The user's own card can't be removed.".into()));
        }
        Ok(Ok(EntityChange {
            memory_count: card.memory_count,
            ..make_card_change(EntityAction::Remove, card)
        }))
    }
}

/// The changes a call gives; what is wrong with them is noted in `args`.
fn read_changes(args: &mut Args) -> Vec<Input> {
    let given = args.get_value("changes").and_then(Value::as_array).cloned();
    let given = given.unwrap_or_default();
    if given.is_empty() || given.len() > MAX_CHANGES {
        args.add_problem("changes", format!("Give a list of 1 to {MAX_CHANGES} changes."));
    }
    let mut inputs = Vec::new();
    for (place, one) in given.into_iter().take(MAX_CHANGES).enumerate() {
        let mut one = Args::new(one);
        inputs.push(Input::read(&mut one));
        args.add_problems_of(&format!("changes[{place}]"), one);
    }
    inputs
}

/// What one change takes, by field.
fn make_change_fields() -> Map<String, Value> {
    let text =
        |max: usize, what: &str| json!({ "type": "string", "minLength": 1, "maxLength": max, "description": what });
    let texts = |what: &str| json!({ "type": "array", "items": { "type": "string" }, "description": what });
    let fields = [
        (
            "action",
            json!({ "type": "string", "enum": ACTIONS, "description": "create: a new card. update: changes only the fields given. combine: two cards that are the same one; it can't be undone. link: a name in one meeting is this card; for a name they go by everywhere, update other_names instead. remove: takes a card out of People with the memories about it; the meetings keep the name." }),
        ),
        (
            "reason",
            text(
                MAX_REASON_CHARS,
                "Why, in one short sentence the user reads: what shows it, e.g. \"In 4 of your meetings and owes you the budget\".",
            ),
        ),
        (
            "entity_id",
            json!({ "type": "string", "description": "update, link, remove: the card. combine: the one to keep." }),
        ),
        (
            "other_id",
            json!({ "type": "string", "description": "combine: the one that becomes part of entity_id." }),
        ),
        (
            "meeting_id",
            json!({ "type": "string", "description": "link: the meeting that has the name." }),
        ),
        (
            "is_user",
            json!({ "type": "boolean", "description": "update: true for the user's own card, in place of entity_id." }),
        ),
        (
            "type",
            json!({ "type": "string", "enum": ENTITY_KINDS, "description": "create: what it is." }),
        ),
        (
            "name",
            text(
                MAX_NAME_CHARS,
                "create, update: its name; one it had keeps working. link: the name as the meeting has it.",
            ),
        ),
        (
            "other_names",
            texts("Every other name it goes by: the whole list as it should be."),
        ),
        ("emails", texts("A person's addresses: the whole list as it should be.")),
        (
            "organization",
            text(MAX_NAME_CHARS, "Where a person works, or whom a project is for."),
        ),
        ("role", text(MAX_NAME_CHARS, "A person's job, e.g. \"Product lead\".")),
        ("about", text(MAX_ABOUT_CHARS, "A line or two about it.")),
        (
            "clear",
            json!({ "type": "array", "items": { "type": "string", "enum": CLEARABLE }, "description": "update: the fields to empty." }),
        ),
    ];
    fields
        .into_iter()
        .map(|(name, field)| (name.to_owned(), field))
        .collect()
}

impl AgentTool for PeopleTool {
    fn name(&self) -> &str {
        PEOPLE_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "changes": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": MAX_CHANGES,
                    "items": {
                        "type": "object",
                        "properties": make_change_fields(),
                        "required": ["action", "reason"]
                    }
                }
            },
            "required": ["changes"]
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
            let inputs = read_changes(&mut args);
            if let Some(bad) = args.finish_args(PEOPLE_TOOL) {
                return Ok(bad);
            }
            let (mut changes, mut problems) = (Vec::new(), Vec::new());
            for (place, input) in inputs.into_iter().enumerate() {
                match self.check(input).await? {
                    Ok(change) => changes.push(change),
                    Err(problem) => problems.push(format!("changes[{place}]: {problem}")),
                }
            }
            if !problems.is_empty() {
                return Ok(fail(format!(
                    "Nothing was suggested. Fix these and send every change again:\n{}",
                    problems.join("\n")
                )));
            }
            let proposal = match changes.len() {
                1 => Proposal::Entity(Box::new(changes.remove(0))),
                _ => Proposal::Entities { changes },
            };
            submit_proposal(proposal, context).await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::change::commit_entity_change;
    use super::*;
    use crate::tools::run_tool;
    use crate::tools::testing::{chat_context, open_test_data};

    // An approved change writes only the fields it named, and a name someone else has is never taken over unasked.
    #[tokio::test]
    async fn a_card_changes_only_where_it_was_told_to() {
        let data = open_test_data();
        let tool = PeopleTool::new(data.clone());
        let (context, approval) = chat_context();
        let call = async |change: Value| run_tool(&tool, json!({ "changes": [change] }), &context, "call").await;
        let approve = async || {
            let Some(Proposal::Entity(change)) = approval.asked.lock().pop() else {
                panic!("nothing was proposed");
            };
            commit_entity_change(&data.store, &change).await.unwrap();
        };
        call(json!({ "action": "create", "reason": "Asked", "type": "person", "name": "Sam Rivera", "role": "Engineer", "emails": ["sam@example.com"] })).await;
        approve().await;
        call(json!({ "action": "update", "reason": "Asked", "is_user": true, "name": "Noor Khan" })).await;
        approve().await;
        let user = data.store.read_blocking(get_self).await.unwrap().unwrap();
        assert_eq!(user.name, "Noor Khan");

        let sam = data
            .store
            .read_blocking(|conn| roci_core::knowledge::find_entities(conn, "Sam", None, 1))
            .await
            .unwrap()
            .remove(0)
            .id;
        call(json!({ "action": "update", "reason": "Asked", "entity_id": sam.as_str(), "about": "Runs the beta.", "clear": ["role"] }))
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

        let taken =
            call(json!({ "action": "update", "reason": "Asked", "is_user": true, "other_names": ["sam rivera"] }))
                .await;
        assert!(taken.is_error && approval.asked.lock().is_empty(), "{}", taken.content);
    }
}
