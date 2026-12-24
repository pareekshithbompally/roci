//! roci_todo: create a to-do, change one (done, reopen, text, due date, reminder, owner) or delete one.

use futures::future::BoxFuture;
use roci_core::meetings::records::find_meeting;
use roci_core::meetings::todos::{TodoUpsertInput, TodoWithReminder, get_todos};
use roci_core::meetings::{self, MeetingId, TodoId};
use roci_core::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    AgentTool, Args, Proposal, ScheduleReminder, ToolContext, ToolData, ToolResult, core_error, fail,
    format_local_date_time, is_past, local_ms, meeting_not_found, parse_local_date_time, submit_proposal,
    todo_not_found,
};
use crate::{Error, Result};

pub const TODO_TOOL: &str = "roci_todo";

const ACTIONS: [&str; 3] = ["create", "update", "delete"];

/// What a to-do change does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoAction {
    Create,
    Update,
    Delete,
}

/// What an update can take away from a to-do, named as the tool's fields are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoField {
    DueDate,
    ReminderAt,
    Owner,
}

impl TodoField {
    const ALL: [Self; 3] = [Self::DueDate, Self::ReminderAt, Self::Owner];

    const fn name(self) -> &'static str {
        match self {
            Self::DueDate => "due_date",
            Self::ReminderAt => "reminder_at",
            Self::Owner => "owner",
        }
    }
}

/// One to-do change, as the card shows it and the commit writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TodoChange {
    pub action: TodoAction,
    /// The to-do it changes (update, delete); none when creating.
    pub todo_id: Option<String>,
    /// That to-do's text before the change.
    pub original_text: Option<String>,
    pub text: String,
    /// `YYYY-MM-DD`.
    pub due_date: Option<String>,
    /// Local wall-clock time, `YYYY-MM-DDTHH:MM`.
    pub reminder_date_time: Option<String>,
    pub owner: Option<String>,
    /// update: true marks it done, false reopens it.
    pub done: Option<bool>,
    /// update: what it takes away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cleared: Vec<TodoField>,
    pub meeting_id: Option<String>,
    pub meeting_title: Option<String>,
}

/// A to-do change in one line, as the model reads it.
pub(super) fn describe_todo_change(change: &TodoChange) -> String {
    let verb = match (change.action, change.done) {
        (TodoAction::Create, _) => "create",
        (TodoAction::Delete, _) => return format!("delete to-do \"{}\"", change.text),
        (TodoAction::Update, Some(true)) => "mark done",
        (TodoAction::Update, Some(false)) => "reopen",
        (TodoAction::Update, None) => "update",
    };
    let was = change.original_text.as_ref().unwrap_or(&change.text);
    let reworded = if *was == change.text {
        String::new()
    } else {
        format!(" to \"{}\"", change.text)
    };
    format!("{verb} to-do \"{was}\"{reworded}{}", format_change_details(change))
}

/// ` — due 2026-11-20, reminder 2026-11-19T09:00, owner Sam, in "Standup"` for the proposal's one-line summary.
pub fn format_change_details(change: &TodoChange) -> String {
    let mut details = Vec::new();
    if let Some(due) = change.due_date.as_deref().filter(|d| !d.is_empty()) {
        details.push(format!("due {due}"));
    }
    if change.cleared.contains(&TodoField::DueDate) {
        details.push("no due date".to_owned());
    }
    if let Some(at) = change.reminder_date_time.as_deref().filter(|d| !d.is_empty()) {
        details.push(format!("reminder {at}"));
    }
    if change.cleared.contains(&TodoField::ReminderAt) {
        details.push("no reminder".to_owned());
    }
    if let Some(owner) = change.owner.as_deref().filter(|o| !o.is_empty()) {
        details.push(format!("owner {owner}"));
    }
    if change.cleared.contains(&TodoField::Owner) {
        details.push("no owner".to_owned());
    }
    details.push(match change.meeting_title.as_deref().filter(|t| !t.is_empty()) {
        Some(title) => format!("in \"{title}\""),
        None => "not tied to a meeting".to_owned(),
    });
    format!(" — {}", details.join(", "))
}

/// A reminder must be ahead of now; the error says what now is, so the model can fix the date.
pub fn check_reminder(reminder_at: &str) -> Option<ToolResult> {
    if !is_past(reminder_at) {
        return None;
    }
    Some(fail(format!(
        "reminder_at {reminder_at} has already passed; it is now {}. Give a later time.",
        format_local_date_time(roci_core::now_ms())
    )))
}

/// Writes one approved change: a new to-do, its fields over the stored one, or its delete.
pub async fn commit_todo_change(
    store: &Store,
    change: &TodoChange,
    reminders: Option<&dyn ScheduleReminder>,
) -> Result<()> {
    match change.action {
        TodoAction::Create => {
            let id = roci_core::new_id();
            let input = TodoUpsertInput {
                id: TodoId(id.clone()),
                meeting_id: change.meeting_id.clone().map(MeetingId),
                text: change.text.clone(),
                owner: change.owner.clone().filter(|o| !o.is_empty()),
                due_date: change.due_date.clone(),
                completed: Some(false),
                source: Some("user".into()),
                created_at: None,
            };
            meetings::save_todo(store, input).await?;
            if change.reminder_date_time.is_some()
                && let Some(reminders) = reminders
            {
                // The to-do is saved: a reminder that can't be set doesn't undo it.
                if let Err(error) = reminders.schedule_reminder(change, &id).await {
                    tracing::warn!("to-do {id} saved without its reminder: {error}");
                }
            }
            Ok(())
        }
        TodoAction::Delete => {
            let id = change
                .todo_id
                .clone()
                .ok_or_else(|| Error::InvalidInput("No to-do to change".into()))?;
            Ok(meetings::delete_todo(store, TodoId(id)).await?)
        }
        TodoAction::Update => {
            let id = change
                .todo_id
                .clone()
                .ok_or_else(|| Error::InvalidInput("No to-do to change".into()))?;
            let todo_id = TodoId(id.clone());
            let current = store
                .read_blocking(move |conn| Ok(get_todos(conn, &[todo_id])?.pop()))
                .await?
                .ok_or_else(|| roci_core::Error::NotFound("This to-do no longer exists".into()))?;
            let done = change.done.unwrap_or(current.completed);
            let input = TodoUpsertInput {
                id: current.id.clone(),
                meeting_id: current.meeting_id.clone(),
                text: change.text.clone(),
                owner: change.owner.clone().filter(|o| !o.is_empty()),
                due_date: change.due_date.clone(),
                completed: Some(done),
                source: Some(current.source.clone()),
                created_at: Some(current.created_at),
            };
            meetings::save_todo(store, input).await?;
            if change.cleared.contains(&TodoField::ReminderAt) {
                return match reminders {
                    Some(reminders) => reminders.cancel_reminder(&id).await,
                    None => Ok(meetings::cancel_todo_reminder(store, TodoId(id)).await?),
                };
            }
            // Compared as instants: the proposal's time is local, the stored one an instant.
            let wanted = change
                .reminder_date_time
                .as_deref()
                .and_then(parse_local_date_time)
                .and_then(local_ms);
            let stored = current.reminder.as_ref().map(|r| r.fire_at);
            if !done
                && wanted.is_some()
                && wanted != stored
                && let Some(reminders) = reminders
            {
                // The to-do is saved: a reminder that can't be set doesn't undo it.
                if let Err(error) = reminders.schedule_reminder(change, &id).await {
                    tracing::warn!("to-do {id} saved without its reminder: {error}");
                }
            }
            Ok(())
        }
    }
}

pub struct TodoTool {
    data: ToolData,
}

impl TodoTool {
    pub fn new(data: ToolData) -> Self {
        Self { data }
    }
}

/// The call, checked.
struct Input {
    action: &'static str,
    todo_id: Option<String>,
    text: Option<String>,
    done: Option<bool>,
    due_date: Option<String>,
    reminder_at: Option<String>,
    owner: Option<String>,
    cleared: Vec<TodoField>,
    meeting_id: Option<String>,
}

impl Input {
    fn gives(&self, field: TodoField) -> bool {
        match field {
            TodoField::DueDate => self.due_date.is_some(),
            TodoField::ReminderAt => self.reminder_at.is_some(),
            TodoField::Owner => self.owner.is_some(),
        }
    }

    /// `given`, else the to-do's own unless the update takes it away.
    fn keep(&self, field: TodoField, given: &Option<String>, own: Option<String>) -> Option<String> {
        given.clone().or(own.filter(|_| !self.cleared.contains(&field)))
    }
}

impl AgentTool for TodoTool {
    fn name(&self) -> &str {
        TODO_TOOL
    }

    fn description(&self) -> String {
        format!(
            "Suggest one to-do change. create: when the user asks to add a task, or to be reminded to do something. update: give only what changes (done=true finishes it; clear takes a date, reminder or owner away). delete: remove it for good. todo_id comes from roci_knowledge find in todos. {}",
            crate::prompts::tool_results::make_confirmed_on_a_card(&self.data.app_name)
        )
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ACTIONS, "description": "create a new to-do, update one (done, text, dates, owner), or delete one for good." },
                "todo_id": { "type": "string", "minLength": 1, "description": "update / delete: the to-do. Copy it exactly from roci_knowledge: find in todos, or read of a meeting." },
                "text": { "type": "string", "minLength": 1, "description": "create: what to do, as a short task (\"Send the Q3 report to Priya\"). update: new wording." },
                "done": { "type": "boolean", "description": "update: true marks it done, false reopens it." },
                "due_date": { "type": "string", "description": "When it is due, YYYY-MM-DD." },
                "reminder_at": { "type": "string", "description": "When to notify the user, local time YYYY-MM-DDTHH:MM. Must be in the future." },
                "owner": { "type": "string", "minLength": 1, "description": "Who will do it, when it is not the user." },
                "clear": { "type": "array", "items": { "type": "string", "enum": TodoField::ALL.map(TodoField::name) }, "description": "update: what to take away." },
                "meeting_id": { "type": "string", "minLength": 1, "description": "create: the meeting it comes from, only when it comes from one. Copy it exactly from roci_knowledge find in meetings." }
            },
            "required": ["action"]
        })
    }

    fn writes(&self) -> bool {
        true
    }

    fn execute<'a>(&'a self, args: Value, context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let cleared = args.read_choices("clear", &TodoField::ALL.map(TodoField::name));
            let action = args.require_choice("action", &ACTIONS);
            let input = Input {
                action: action.unwrap_or("create"),
                todo_id: args.read_id("todo_id"),
                text: args.read_text("text", false),
                done: args.read_bool("done"),
                due_date: args.read_day("due_date"),
                reminder_at: args.read_local_date_time("reminder_at"),
                owner: args.read_text("owner", false),
                cleared: TodoField::ALL
                    .into_iter()
                    .filter(|f| cleared.contains(&f.name()))
                    .collect(),
                meeting_id: args.read_id("meeting_id"),
            };
            if let Some(bad) = args.finish_args(TODO_TOOL) {
                return Ok(bad);
            }
            if input.action != "create" && input.todo_id.is_none() {
                return Ok(fail(format!(
                    "{} needs todo_id: get it from roci_knowledge find in todos.",
                    input.action
                )));
            }
            if let Some(field) = input.cleared.iter().find(|f| input.gives(**f)) {
                return Ok(fail(format!("Give {0} or clear it, not both.", field.name())));
            }
            if let Some(past) = input.reminder_at.as_deref().and_then(check_reminder) {
                return Ok(past);
            }
            match input.action {
                "create" => self.create_todo(input, context).await,
                "update" => self.update_todo(input, context).await,
                _ => self.delete_todo(input, context).await,
            }
        })
    }
}

impl TodoTool {
    async fn get_todo(&self, id: &str) -> Result<Option<TodoWithReminder>> {
        let id = TodoId(id.to_owned());
        self.data
            .store
            .read_blocking(move |conn| Ok(get_todos(conn, &[id])?.pop()))
            .await
            .map_err(|e| core_error(TODO_TOOL, e))
    }

    async fn create_todo(&self, input: Input, context: &ToolContext) -> Result<ToolResult> {
        let Some(task) = input.text else {
            return Ok(fail("create needs text: what to do."));
        };
        let meeting = match &input.meeting_id {
            Some(id) => {
                let id = MeetingId(id.clone());
                let found = self
                    .data
                    .store
                    .read_blocking(move |conn| Ok(find_meeting(conn, &id)?.map(|m| (m.id.0, m.title))))
                    .await
                    .map_err(|e| core_error(TODO_TOOL, e))?;
                match found {
                    Some(meeting) => Some(meeting),
                    None => return Ok(meeting_not_found(input.meeting_id.as_deref().unwrap_or_default())),
                }
            }
            None => None,
        };
        let change = TodoChange {
            action: TodoAction::Create,
            todo_id: None,
            original_text: None,
            text: task,
            due_date: input.due_date,
            reminder_date_time: input.reminder_at,
            owner: input.owner,
            done: None,
            cleared: Vec::new(),
            meeting_id: meeting.as_ref().map(|(id, _)| id.clone()),
            meeting_title: meeting.map(|(_, title)| title),
        };
        submit_proposal(Proposal::Todo(change), context).await
    }

    async fn update_todo(&self, input: Input, context: &ToolContext) -> Result<ToolResult> {
        let id = input.todo_id.clone().unwrap_or_default();
        let Some(todo) = self.get_todo(&id).await? else {
            return Ok(todo_not_found(&id));
        };
        if input.done.is_none()
            && input.text.is_none()
            && input.due_date.is_none()
            && input.reminder_at.is_none()
            && input.owner.is_none()
            && input.cleared.is_empty()
        {
            return Ok(fail(
                "Nothing to change: give done, text, due_date, reminder_at, owner or clear.",
            ));
        }
        let change = TodoChange {
            action: TodoAction::Update,
            todo_id: Some(todo.id.0.clone()),
            original_text: Some(todo.text.clone()),
            due_date: input.keep(TodoField::DueDate, &input.due_date, todo.due_date.clone()),
            reminder_date_time: input.keep(
                TodoField::ReminderAt,
                &input.reminder_at,
                todo.reminder.as_ref().map(|r| format_local_date_time(r.fire_at)),
            ),
            owner: input.keep(TodoField::Owner, &input.owner, todo.owner.clone()),
            text: input.text.unwrap_or_else(|| todo.text.clone()),
            done: input.done,
            cleared: input.cleared,
            meeting_id: todo.meeting_id.as_ref().map(|m| m.0.clone()),
            meeting_title: todo.meeting_title.clone(),
        };
        submit_proposal(Proposal::Todo(change), context).await
    }

    async fn delete_todo(&self, input: Input, context: &ToolContext) -> Result<ToolResult> {
        let id = input.todo_id.unwrap_or_default();
        let Some(todo) = self.get_todo(&id).await? else {
            return Ok(todo_not_found(&id));
        };
        let change = TodoChange {
            action: TodoAction::Delete,
            todo_id: Some(todo.id.0.clone()),
            original_text: Some(todo.text.clone()),
            text: todo.text.clone(),
            due_date: todo.due_date.clone(),
            reminder_date_time: None,
            owner: todo.owner.clone(),
            done: None,
            cleared: Vec::new(),
            meeting_id: todo.meeting_id.as_ref().map(|m| m.0.clone()),
            meeting_title: todo.meeting_title.clone(),
        };
        submit_proposal(Proposal::Todo(change), context).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{chat_context, insert_meeting, open_test_data};
    use crate::tools::{CommitAtOnce, run_tool};
    use roci_core::meetings::todos::list_todos;
    use std::sync::Arc;

    #[tokio::test]
    async fn in_chat_a_new_todo_is_proposed_on_a_card_and_not_saved() {
        let data = open_test_data();
        insert_meeting(&data.store, "m1", "Standup", 0);
        let tool = TodoTool::new(data.clone());
        let (context, approval) = chat_context();
        let out = run_tool(
            &tool,
            json!({"action": "create", "text": "Send the deck", "due_date": "2026-11-20", "meeting_id": "m1"}),
            &context,
            "c",
        )
        .await;
        assert_eq!(
            out.content,
            "Proposed: create to-do \"Send the deck\" — due 2026-11-20, in \"Standup\".\nThe user decides on its card in the chat; it is not saved until they do."
        );
        let asked = approval.asked.lock();
        let Proposal::Todo(change) = &asked[0] else {
            panic!("a to-do proposal")
        };
        assert_eq!(change.meeting_id.as_deref(), Some("m1"));
        let saved = data.store.write_now(|conn| list_todos(conn, None, None, None)).unwrap();
        assert_eq!(saved.total, 0);
    }

    #[tokio::test]
    async fn over_mcp_a_change_commits_at_once() {
        let data = open_test_data();
        let tool = TodoTool::new(data.clone());
        let context = ToolContext {
            approval: Arc::new(CommitAtOnce {
                store: data.store.clone(),
                reminders: None,
            }),
            session_id: None,
            context_tokens: None,
        };
        let out = run_tool(
            &tool,
            json!({"action": "create", "text": "Book flights"}),
            &context,
            "c",
        )
        .await;
        assert_eq!(
            out.content,
            "Done: create to-do \"Book flights\" — not tied to a meeting."
        );
        let saved = data.store.write_now(|conn| list_todos(conn, None, None, None)).unwrap();
        assert_eq!(saved.items[0].text, "Book flights");
        let id = saved.items[0].id.0.clone();
        let out = run_tool(
            &tool,
            json!({"action": "update", "todo_id": id, "done": true}),
            &context,
            "c",
        )
        .await;
        assert!(
            out.content.starts_with("Done: mark done to-do \"Book flights\""),
            "{}",
            out.content
        );
        let saved = data.store.write_now(|conn| list_todos(conn, None, None, None)).unwrap();
        assert!(saved.items[0].completed);
        let out = run_tool(&tool, json!({"action": "delete", "todo_id": id}), &context, "c").await;
        assert_eq!(out.content, "Done: delete to-do \"Book flights\".");
        assert_eq!(
            data.store
                .write_now(|conn| list_todos(conn, None, None, None))
                .unwrap()
                .total,
            0
        );
    }

    #[tokio::test]
    async fn an_update_takes_away_only_what_is_cleared() {
        let data = open_test_data();
        let tool = TodoTool::new(data.clone());
        let context = ToolContext {
            approval: Arc::new(CommitAtOnce {
                store: data.store.clone(),
                reminders: None,
            }),
            session_id: None,
            context_tokens: None,
        };
        let create = json!({"action": "create", "text": "Book flights", "due_date": "2026-11-20", "owner": "Sam"});
        run_tool(&tool, create, &context, "c").await;
        let read = || {
            data.store
                .write_now(|conn| list_todos(conn, None, None, None))
                .unwrap()
                .items
                .remove(0)
        };
        let id = read().id.0;
        let clear = json!({"action": "update", "todo_id": id, "clear": ["due_date"]});
        let out = run_tool(&tool, clear, &context, "c").await;
        assert_eq!(
            out.content,
            "Done: update to-do \"Book flights\" — no due date, owner Sam, not tied to a meeting."
        );
        assert_eq!((read().due_date, read().owner.as_deref()), (None, Some("Sam")));
        let both = json!({"action": "update", "todo_id": id, "owner": "Ana", "clear": ["owner"]});
        assert!(run_tool(&tool, both, &context, "c").await.is_error);
    }

    #[tokio::test]
    async fn refuses_what_it_cannot_do() {
        let tool = TodoTool::new(open_test_data());
        let (context, _) = chat_context();
        let out = run_tool(&tool, json!({"action": "update"}), &context, "c").await;
        assert_eq!(
            out.content,
            "update needs todo_id: get it from roci_knowledge find in todos."
        );
        let out = run_tool(
            &tool,
            json!({"action": "create", "text": "x", "reminder_at": "2000-01-01T09:00"}),
            &context,
            "c",
        )
        .await;
        assert!(
            out.content
                .starts_with("reminder_at 2000-01-01T09:00 has already passed; it is now ")
        );
        let out = run_tool(&tool, json!({"action": "delete", "todo_id": "nope"}), &context, "c").await;
        assert_eq!(
            out.content,
            "No to-do has the id \"nope\". Get to-do ids from roci_knowledge find in todos."
        );
        let out = run_tool(&tool, json!({"action": "create"}), &context, "c").await;
        assert_eq!(out.content, "create needs text: what to do.");
    }
}
