//! roci_artifact: a live web page the chat makes, changes and reads; it runs on this Mac beside the chat.

use futures::future::BoxFuture;
use roci_core::Error as CoreError;
use roci_core::library::AssetId;
use roci_core::library::artifacts::runtime::{RUNTIME_FILES, STYLESHEET};
use roci_core::library::artifacts::{
    ARTIFACT_MEDIA_TYPE, Artifact, ArtifactChange, ArtifactEdit, MAX_ARTIFACT_CHARS, change_artifact, create_artifact,
    get_artifact, read_artifact,
};
use roci_core::store::Store;
use serde_json::{Value, json};

use super::{
    AgentTool, Args, MediaKind, ToolContext, ToolData, ToolMedia, ToolResult, ToolResultMeta, core_error, fail, ok,
};
use crate::Result;

pub const ARTIFACT_TOOL: &str = "roci_artifact";

const ACTIONS: [&str; 3] = ["create", "update", "read"];
/// The most replacements one update makes.
const MAX_EDITS: usize = 20;

pub struct ArtifactTool {
    store: Store,
}

/// The call, checked.
struct Input {
    id: Option<String>,
    title: Option<String>,
    content: Option<String>,
    edits: Vec<ArtifactEdit>,
}

impl ArtifactTool {
    pub fn new(data: ToolData) -> Self {
        Self { store: data.store }
    }
}

/// The bundled files as the description lists them: the tag a page loads each with, and what it gives.
fn list_runtime() -> String {
    RUNTIME_FILES
        .iter()
        .filter(|file| file.name != STYLESHEET.name)
        .map(|file| format!("`{}` ({})", file.write_tag(), file.description))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The replacements of an update, each with its text exactly as given; an empty list is none.
fn read_edits(args: &mut Args) -> Vec<ArtifactEdit> {
    let Some(value) = args.get_value("edits").cloned() else {
        return Vec::new();
    };
    let items = value.as_array().map(Vec::as_slice).unwrap_or_default();
    if items.len() > MAX_EDITS {
        args.add_problem("edits", format!("Invalid input: expected at most {MAX_EDITS} edits"));
        return Vec::new();
    }
    let mut edits = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match (item["find"].as_str(), item["replace"].as_str()) {
            (Some(find), Some(replace)) if !find.is_empty() => edits.push(ArtifactEdit {
                find: find.into(),
                replace: replace.into(),
            }),
            _ => args.add_problem(
                &format!("edits.{index}"),
                "Invalid input: expected a non-empty find and a replace",
            ),
        }
    }
    edits
}

/// The artifact as a reply shows it: a card where the tool ran.
fn make_media(artifact: &Artifact) -> ToolResultMeta {
    ToolResultMeta {
        media: vec![ToolMedia {
            kind: MediaKind::Artifact,
            path: artifact.path.clone(),
            media_type: ARTIFACT_MEDIA_TYPE.into(),
            alt: artifact.facts.title.clone(),
            duration_seconds: None,
            removed: false,
        }],
        ..ToolResultMeta::default()
    }
}

/// A refusal the model can act on is a result it reads; anything else is the tool failing.
fn explain(error: CoreError) -> Result<ToolResult> {
    match error {
        CoreError::InvalidInput(message) => Ok(fail(message)),
        CoreError::NotFound(_) => Ok(fail(
            "No artifact has that id. Use the id a create or update in this chat returned.",
        )),
        CoreError::ArtifactChanged { .. } => Ok(fail(
            "The artifact changed while you were changing it. Nothing changed: read it, then update it again.",
        )),
        other => Err(core_error(ARTIFACT_TOOL, other)),
    }
}

impl AgentTool for ArtifactTool {
    fn name(&self) -> &str {
        ARTIFACT_TOOL
    }

    fn description(&self) -> String {
        format!(
            "Make a live, interactive web page the user sees and uses beside the chat: a visual explainer, simulation, diagram, small tool or prototype. Use it unasked when showing beats telling; never for plain text or a static chart. create: the page's body as HTML of at most {MAX_ARTIFACT_CHARS} characters (no doctype, `<head>` or `<body>` tags: the app adds them and its stylesheet), and a short title. update: change one you made, by its id: small changes as `edits` (each `find` must be in the page exactly once), a rewrite as a whole new `content`; the page before is kept and the user can go back. read: its current source, which the user may have edited; read first when an edit doesn't match. The stylesheet does the design: {}. So write plain HTML and a small `<script>`, the least that carries the idea; add CSS only for what is special to the page, and never a colour of your own. The page has no network, so nothing loads from a CDN or any URL; only these built-in scripts do, each with its tag: {}. For React, load all three and write the app in a `<script type=\"text/babel\">`. Only a page that needs its own head is written whole, starting `<!doctype html>`: it then gets no stylesheet. It is shown to the user as a card in your reply: never repeat its source in your answer.",
            STYLESHEET.description,
            list_runtime()
        )
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ACTIONS },
                "id": { "type": "string", "minLength": 1, "description": "update / read: the artifact. Copy it exactly from the create or update that returned it." },
                "title": { "type": "string", "minLength": 1, "description": "create: a name of two to four words, e.g. \"Transformer attention\". update: a new name, only when it should change." },
                "content": { "type": "string", "minLength": 1, "description": "create: the page's body. update: a whole new body, instead of edits." },
                "edits": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": MAX_EDITS,
                    "description": "update: replacements made in order, instead of content.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "find": { "type": "string", "minLength": 1, "description": "Text that is in the page exactly once, copied exactly, with enough around it to be the only match." },
                            "replace": { "type": "string", "description": "What takes its place." }
                        },
                        "required": ["find", "replace"]
                    }
                }
            },
            "required": ["action"]
        })
    }

    /// A read is the whole page, which the page limit already bounds.
    fn max_result_chars(&self) -> Option<usize> {
        None
    }

    fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let action = args.require_choice("action", &ACTIONS);
            let input = Input {
                id: args.read_text("id", matches!(action, Some("update" | "read"))),
                title: args.read_text("title", action == Some("create")),
                content: args.read_text("content", action == Some("create")),
                edits: if action == Some("update") {
                    read_edits(&mut args)
                } else {
                    Vec::new()
                },
            };
            if let Some(bad) = args.finish_args(ARTIFACT_TOOL) {
                return Ok(bad);
            }
            let done = match action.unwrap_or_default() {
                "create" => self.create(input).await,
                "update" => self.update(input).await,
                _ => self.read(input).await,
            };
            done.or_else(explain)
        })
    }
}

impl ArtifactTool {
    async fn create(&self, input: Input) -> roci_core::Result<ToolResult> {
        let title = input.title.unwrap_or_default();
        let artifact = create_artifact(&self.store, &title, &input.content.unwrap_or_default()).await?;
        Ok(ok(
            format!(
                "Created the artifact \"{}\" (id: {}). It is on the user's screen as a card in this reply, so don't repeat its content.",
                artifact.facts.title, artifact.id
            ),
            make_media(&artifact),
        ))
    }

    async fn update(&self, input: Input) -> roci_core::Result<ToolResult> {
        let change = match (input.content, input.edits.is_empty()) {
            (Some(content), true) => ArtifactChange::Content(content),
            (None, false) => ArtifactChange::Edits(input.edits),
            _ => return Ok(fail("update needs either edits or content, not both.")),
        };
        let id = AssetId::from(input.id.unwrap_or_default());
        let based_on = get_artifact(&self.store, id.clone()).await?.facts.version;
        let artifact = change_artifact(&self.store, id, based_on, change, input.title.as_deref()).await?;
        Ok(ok(
            format!(
                "Updated the artifact \"{}\" (id: {}); it is now version {}. The user sees the new page, so don't repeat its content.",
                artifact.facts.title, artifact.id, artifact.facts.version
            ),
            make_media(&artifact),
        ))
    }

    async fn read(&self, input: Input) -> roci_core::Result<ToolResult> {
        let page = read_artifact(&self.store, AssetId::from(input.id.unwrap_or_default())).await?;
        Ok(ok(
            format!(
                "Artifact \"{}\" (id: {}), version {}:\n\n{}",
                page.artifact.facts.title, page.artifact.id, page.artifact.facts.version, page.content
            ),
            ToolResultMeta::default(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::run_tool;
    use crate::tools::testing::{chat_context, open_test_data};

    async fn call(tool: &ArtifactTool, args: Value) -> ToolResult {
        run_tool(tool, args, &chat_context().0, "call").await
    }

    /// The id a create or update told the model.
    fn read_id(out: &ToolResult) -> String {
        let after = out.content.split("(id: ").nth(1).unwrap_or_default();
        after.split(')').next().unwrap_or_default().to_owned()
    }

    #[tokio::test]
    async fn a_page_is_made_changed_by_edits_and_read_back() {
        let tool = ArtifactTool::new(open_test_data());
        let made = call(
            &tool,
            json!({"action": "create", "title": "Orbit", "content": "<p>one</p>", "edits": []}),
        )
        .await;
        assert!(!made.is_error, "an empty list of edits is none: {}", made.content);
        assert_eq!(made.meta.media[0].kind, MediaKind::Artifact);
        assert!(!made.content.contains("assets/"), "the model is never shown a path");
        let id = read_id(&made);

        let edits = json!([{"find": "one", "replace": " two "}]);
        let changed = call(&tool, json!({"action": "update", "id": id, "edits": edits})).await;
        assert!(changed.content.contains("version 2"), "{}", changed.content);
        assert_eq!(changed.meta.media[0].path, made.meta.media[0].path);

        let read = call(&tool, json!({"action": "read", "id": id})).await;
        assert!(read.content.ends_with("<p> two </p>"), "{}", read.content);
    }

    #[tokio::test]
    async fn a_refused_update_says_why_and_changes_nothing() {
        let tool = ArtifactTool::new(open_test_data());
        let made = call(
            &tool,
            json!({"action": "create", "title": "Orbit", "content": "<p>one</p>"}),
        )
        .await;
        let id = read_id(&made);
        let update = |fields: Value| {
            let mut args = json!({"action": "update", "id": id});
            args.as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            args
        };

        let unmatched = call(&tool, update(json!({"edits": [{"find": "nine", "replace": "x"}]}))).await;
        assert!(
            unmatched.is_error && unmatched.content.contains("Edit 1"),
            "{}",
            unmatched.content
        );
        let neither = call(&tool, update(json!({}))).await;
        assert!(
            neither.content.contains("either edits or content"),
            "{}",
            neither.content
        );
        let gone = call(&tool, json!({"action": "read", "id": "nope"})).await;
        assert!(
            gone.is_error && gone.content.starts_with("No artifact has that id"),
            "{}",
            gone.content
        );

        let read = call(&tool, json!({"action": "read", "id": id})).await;
        assert!(read.content.contains("version 1") && read.content.ends_with("<p>one</p>"));
    }

    #[tokio::test]
    async fn the_description_gives_the_stylesheet_and_every_script_by_its_tag() {
        let description = ArtifactTool::new(open_test_data()).description();
        assert!(description.contains(STYLESHEET.description));
        for file in RUNTIME_FILES.iter().filter(|file| file.name != STYLESHEET.name) {
            assert!(description.contains(&file.write_tag()), "{}", file.name);
        }
    }
}
