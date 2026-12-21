//! Artifacts: a web page a chat made. One asset whose file is the page; its earlier pages are `artifact_versions` rows.

pub mod runtime;

use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use super::assets::ARTIFACT_KIND;
use super::{AssetId, NewFile, save_file, swap_file};
use crate::events::Event;
use crate::sessions::SessionId;
use crate::store::Store;
use crate::{Error, Result, now_ms};

/// The most a page holds: small enough that a model with a large window reads the whole page it is asked to change.
pub const MAX_ARTIFACT_CHARS: usize = 100_000;
/// The earlier pages an artifact keeps; the oldest goes.
const MAX_ARTIFACT_VERSIONS: u32 = 20;
/// The most tags an artifact carries, and the longest one.
const MAX_TAGS: usize = 12;
const MAX_TAG_CHARS: usize = 40;
pub const ARTIFACT_MEDIA_TYPE: &str = "text/html";

/// Held across a change's two steps (the row, then the file) and a read, so no read sees a new version beside an old page.
static PAGES: Mutex<()> = Mutex::const_new(());

/// An artifact asset's stored `meta` (its one shape).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtifactFacts {
    pub title: String,
    pub tags: Vec<String>,
    /// The page's version, from 1; each change raises it by one.
    pub version: u32,
}

/// An artifact without its page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    pub id: AssetId,
    /// Its app path (`assets/….html`): what a reply carries, never shown to a model.
    pub path: String,
    pub chat_id: Option<SessionId>,
    pub facts: ArtifactFacts,
    pub created_at: i64,
}

/// An earlier page, by its number and when it was replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactVersion {
    pub version: u32,
    pub created_at: i64,
}

/// An artifact with its page and the earlier pages it can go back to, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactPage {
    pub artifact: Artifact,
    /// The page as written: a body, or a whole page.
    pub content: String,
    /// The page as it runs: `content` in the app's frame when it is a body.
    pub shown: String,
    pub versions: Vec<ArtifactVersion>,
}

/// One replacement in a page: `find` must be there exactly once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactEdit {
    pub find: String,
    pub replace: String,
}

/// How a page changes: by replacements, or whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactChange {
    Edits(Vec<ArtifactEdit>),
    Content(String),
}

const COLUMNS: &str = "SELECT id, path, chat_id, meta, created_at FROM assets WHERE kind = 'artifact'";

impl Artifact {
    fn read(row: &Row) -> rusqlite::Result<(Self, Option<String>)> {
        let artifact = Artifact {
            id: row.get(0)?,
            path: row.get(1)?,
            chat_id: row.get(2)?,
            facts: ArtifactFacts::default(),
            created_at: row.get(4)?,
        };
        Ok((artifact, row.get(3)?))
    }

    /// The row with its facts; a row whose facts can't be read is an error, never an empty artifact.
    fn with_facts((mut artifact, meta): (Self, Option<String>)) -> Result<Self> {
        artifact.facts = serde_json::from_str(meta.as_deref().unwrap_or_default())?;
        Ok(artifact)
    }
}

fn get_row(conn: &Connection, id: &AssetId) -> Result<Artifact> {
    let row = conn
        .query_row(&format!("{COLUMNS} AND id = ?1"), [id], Artifact::read)
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("artifact {id}")))?;
    Artifact::with_facts(row)
}

fn list_rows(conn: &Connection, filter: &str, key: &str) -> Result<Vec<Artifact>> {
    let rows = conn
        .prepare(&format!("{COLUMNS} AND {filter} ORDER BY created_at, id"))?
        .query_map([key], Artifact::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(Artifact::with_facts).collect()
}

fn list_versions(conn: &Connection, id: &AssetId) -> Result<Vec<ArtifactVersion>> {
    let versions = conn
        .prepare("SELECT version, created_at FROM artifact_versions WHERE asset_id = ?1 ORDER BY version DESC")?
        .query_map([id], |row| {
            Ok(ArtifactVersion {
                version: row.get(0)?,
                created_at: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(versions)
}

/// Sets one of an artifact's facts in place, so two writers never overwrite each other's.
fn set_fact(conn: &Connection, id: &AssetId, fact: &str, value: &serde_json::Value) -> Result<()> {
    let changed = conn.execute(
        &format!("UPDATE assets SET meta = json_set(meta, '$.{fact}', json(?2)) WHERE id = ?1 AND kind = ?3"),
        rusqlite::params![id, value.to_string(), ARTIFACT_KIND],
    )?;
    if changed == 0 {
        return Err(Error::NotFound(format!("artifact {id}")));
    }
    Ok(())
}

/// Keeps `page` as the row of `version`, moves the artifact to the next one, and drops rows past the cap.
fn keep_version(conn: &mut Connection, id: &AssetId, version: u32, page: &str) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO artifact_versions (asset_id, version, content, created_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![id, version, page, now_ms()],
    )?;
    set_fact(&tx, id, "version", &(version + 1).into())?;
    tx.execute(
        "DELETE FROM artifact_versions WHERE asset_id = ?1 AND version <= ?2",
        rusqlite::params![id, i64::from(version) - i64::from(MAX_ARTIFACT_VERSIONS)],
    )?;
    tx.commit()?;
    Ok(())
}

fn check_page(page: &str) -> Result<()> {
    if page.trim().is_empty() {
        return Err(Error::InvalidInput("The page is empty.".into()));
    }
    let chars = page.chars().count();
    if chars > MAX_ARTIFACT_CHARS {
        return Err(Error::InvalidInput(format!(
            "The page is {chars} characters; the most is {MAX_ARTIFACT_CHARS}."
        )));
    }
    Ok(())
}

fn check_title(title: &str) -> Result<String> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::InvalidInput("The title is empty.".into()));
    }
    Ok(title.to_owned())
}

/// `page` with each edit made in order; an edit whose `find` is not there exactly once stops it, named by its place.
pub fn apply_edits(page: &str, edits: &[ArtifactEdit]) -> Result<String> {
    let mut page = page.to_owned();
    for (index, edit) in edits.iter().enumerate() {
        let found = if edit.find.is_empty() {
            0
        } else {
            page.matches(&edit.find).count()
        };
        if found != 1 {
            return Err(Error::InvalidInput(format!(
                "Edit {} was not made: its find text is in the page {found} times, and must be there exactly once. Nothing changed.",
                index + 1
            )));
        }
        page = page.replacen(&edit.find, &edit.replace, 1);
    }
    Ok(page)
}

fn send_changed(store: &Store) {
    store.events().send_event(Event::AssetsChanged {
        kind: ARTIFACT_KIND.into(),
    });
}

fn locate_page(store: &Store, artifact: &Artifact) -> PathBuf {
    store.paths().app_data.join(&artifact.path)
}

/// Makes an artifact from a whole page: its file, its row, and version 1.
pub async fn create_artifact(store: &Store, title: &str, content: &str) -> Result<Artifact> {
    check_page(content)?;
    let facts = ArtifactFacts {
        title: check_title(title)?,
        tags: Vec::new(),
        version: 1,
    };
    let file = NewFile {
        kind: ARTIFACT_KIND,
        bytes: content.as_bytes(),
        media_type: ARTIFACT_MEDIA_TYPE,
        duration_seconds: None,
        meta: serde_json::to_string(&facts)?,
        kept: false,
    };
    let (id, _) = save_file(store, file).await?;
    get_artifact(store, id).await
}

/// The artifact with this id, without its page.
pub async fn get_artifact(store: &Store, id: AssetId) -> Result<Artifact> {
    store.read_blocking(move |conn| get_row(conn, &id)).await
}

/// The artifact at an app path, claimed by a chat or not yet; none when it is gone.
pub async fn find_artifact(store: &Store, path: String) -> Result<Option<Artifact>> {
    let found = store
        .read_blocking(move |conn| list_rows(conn, "path = ?1", &path))
        .await?;
    Ok(found.into_iter().next())
}

/// A chat's artifacts, oldest first.
pub async fn list_chat_artifacts(store: &Store, chat_id: SessionId) -> Result<Vec<Artifact>> {
    store
        .read_blocking(move |conn| list_rows(conn, "chat_id = ?1", chat_id.as_str()))
        .await
}

/// Every tag in use, in order.
pub async fn list_artifact_tags(store: &Store) -> Result<Vec<String>> {
    store
        .read_blocking(|conn| {
            let tags = conn
                .prepare(
                    "SELECT DISTINCT tag.value FROM assets, json_each(assets.meta, '$.tags') tag
                     WHERE assets.kind = 'artifact' ORDER BY tag.value COLLATE NOCASE",
                )?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            Ok(tags)
        })
        .await
}

/// The artifact, its page from its file, and the earlier pages it keeps.
pub async fn read_artifact(store: &Store, id: AssetId) -> Result<ArtifactPage> {
    let _held = PAGES.lock().await;
    let (artifact, versions) = store
        .read_blocking(move |conn| Ok((get_row(conn, &id)?, list_versions(conn, &id)?)))
        .await?;
    let content = tokio::fs::read_to_string(locate_page(store, &artifact)).await?;
    Ok(ArtifactPage {
        artifact,
        shown: runtime::frame_page(&content),
        content,
        versions,
    })
}

/// The one way a page changes: the page it replaces is kept as a row, then the new one is swapped in.
pub async fn change_artifact(
    store: &Store,
    id: AssetId,
    based_on: u32,
    change: ArtifactChange,
    title: Option<&str>,
) -> Result<Artifact> {
    let title = title.map(check_title).transpose()?;
    let _held = PAGES.lock().await;
    let artifact = get_artifact(store, id.clone()).await?;
    if artifact.facts.version != based_on {
        return Err(Error::ArtifactChanged {
            current: artifact.facts.version,
        });
    }
    let target = locate_page(store, &artifact);
    let old = tokio::fs::read_to_string(&target).await?;
    let new = match change {
        ArtifactChange::Edits(edits) => apply_edits(&old, &edits)?,
        ArtifactChange::Content(content) => content,
    };
    check_page(&new)?;
    let row = id.clone();
    store
        .write_blocking(move |conn| keep_version(conn, &row, based_on, &old))
        .await?;
    tokio::task::spawn_blocking(move || swap_file(&target, &new)).await??;
    // A new title goes with the page it names: only once that page has landed.
    if let Some(title) = title {
        let row = id.clone();
        store
            .write_blocking(move |conn| set_fact(conn, &row, "title", &title.into()))
            .await?;
    }
    send_changed(store);
    get_artifact(store, id).await
}

/// Makes an earlier page the current one; the page it replaces is kept like any other, so nothing is lost.
pub async fn restore_artifact(store: &Store, id: AssetId, based_on: u32, version: u32) -> Result<Artifact> {
    let row = id.clone();
    let content: Option<String> = store
        .read_blocking(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT content FROM artifact_versions WHERE asset_id = ?1 AND version = ?2",
                    rusqlite::params![row, version],
                    |r| r.get(0),
                )
                .optional()?)
        })
        .await?;
    let content = content.ok_or_else(|| Error::NotFound(format!("version {version} of artifact {id}")))?;
    change_artifact(store, id, based_on, ArtifactChange::Content(content), None).await
}

pub async fn set_artifact_title(store: &Store, id: AssetId, title: &str) -> Result<()> {
    let title = check_title(title)?;
    store
        .write_blocking(move |conn| set_fact(conn, &id, "title", &title.into()))
        .await?;
    send_changed(store);
    Ok(())
}

/// Sets its tags: trimmed, none empty or twice, in the order given.
pub async fn set_artifact_tags(store: &Store, id: AssetId, tags: Vec<String>) -> Result<()> {
    let mut kept: Vec<String> = Vec::new();
    for tag in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        let tag: String = tag.chars().take(MAX_TAG_CHARS).collect();
        if !kept.iter().any(|k| k.eq_ignore_ascii_case(&tag)) {
            kept.push(tag);
        }
    }
    kept.truncate(MAX_TAGS);
    store
        .write_blocking(move |conn| set_fact(conn, &id, "tags", &kept.into()))
        .await?;
    send_changed(store);
    Ok(())
}

/// The page as one standalone text: each runtime file it loads is written into it.
pub async fn export_artifact(store: &Store, id: AssetId) -> Result<String> {
    let page = read_artifact(store, id).await?;
    Ok(runtime::inline_runtime(&page.shown))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::delete_asset;
    use crate::search::testing::open_test_store_at;

    fn open_store(dir: &std::path::Path) -> Store {
        open_test_store_at(dir.to_path_buf())
    }

    fn edit(find: &str, replace: &str) -> ArtifactChange {
        ArtifactChange::Edits(vec![ArtifactEdit {
            find: find.into(),
            replace: replace.into(),
        }])
    }

    #[test]
    fn an_edit_must_match_exactly_once() {
        let one = |find: &str| ArtifactEdit {
            find: find.into(),
            replace: "x".into(),
        };
        assert_eq!(
            apply_edits("<p>a</p><p>b</p>", &[one("a")]).unwrap(),
            "<p>x</p><p>b</p>"
        );
        let twice = apply_edits("<p>a</p><p>b</p>", &[one("a"), one("<p>")]).unwrap_err();
        assert!(twice.to_string().contains("Edit 2") && twice.to_string().contains("2 times"));
        assert!(
            apply_edits("<p>a</p>", &[one("z")])
                .unwrap_err()
                .to_string()
                .contains("0 times")
        );
        assert!(apply_edits("<p>a</p>", &[one("")]).is_err());
    }

    #[tokio::test]
    async fn a_change_keeps_the_old_page_and_a_restore_keeps_the_one_it_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(dir.path());
        let made = create_artifact(&store, " Orbit ", "<p>one</p>").await.unwrap();
        assert_eq!((made.facts.title.as_str(), made.facts.version), ("Orbit", 1));

        let changed = change_artifact(&store, made.id.clone(), 1, edit("one", "two"), Some("Orbits"))
            .await
            .unwrap();
        assert_eq!((changed.facts.title.as_str(), changed.facts.version), ("Orbits", 2));
        let restored = restore_artifact(&store, made.id.clone(), 2, 1).await.unwrap();
        assert_eq!(restored.facts.version, 3);

        let page = read_artifact(&store, made.id.clone()).await.unwrap();
        assert_eq!(page.content, "<p>one</p>");
        let kept: Vec<u32> = page.versions.iter().map(|v| v.version).collect();
        assert_eq!(kept, vec![2, 1]);
    }

    #[tokio::test]
    async fn a_refused_change_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(dir.path());
        let made = create_artifact(&store, "Orbit", "<p>one</p>").await.unwrap();
        let id = || made.id.clone();

        let stale = change_artifact(&store, id(), 4, edit("one", "two"), None).await;
        assert!(matches!(stale, Err(Error::ArtifactChanged { current: 1 })));
        assert!(
            change_artifact(&store, id(), 1, edit("nine", "two"), None)
                .await
                .is_err()
        );
        let long = ArtifactChange::Content("x".repeat(MAX_ARTIFACT_CHARS + 1));
        assert!(change_artifact(&store, id(), 1, long, None).await.is_err());

        let page = read_artifact(&store, id()).await.unwrap();
        assert_eq!((page.content.as_str(), page.artifact.facts.version), ("<p>one</p>", 1));
        assert!(page.versions.is_empty());
    }

    #[tokio::test]
    async fn a_swap_that_fails_leaves_the_old_page_and_the_next_change_lands() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(dir.path());
        let made = create_artifact(&store, "Orbit", "<p>one</p>").await.unwrap();
        let id = || made.id.clone();
        // A folder where the draft is written makes the swap fail after the row is kept.
        let draft = dir.path().join(&made.path).with_extension("saving");
        std::fs::create_dir(&draft).unwrap();
        assert!(
            change_artifact(&store, id(), 1, edit("one", "two"), Some("Moon"))
                .await
                .is_err()
        );
        std::fs::remove_dir(&draft).unwrap();

        let page = read_artifact(&store, id()).await.unwrap();
        assert_eq!((page.content.as_str(), page.artifact.facts.version), ("<p>one</p>", 2));
        assert_eq!(page.artifact.facts.title, "Orbit", "a title goes only with its page");
        let stale = change_artifact(&store, id(), 1, edit("one", "two"), None).await;
        assert!(matches!(stale, Err(Error::ArtifactChanged { current: 2 })));
        change_artifact(&store, id(), 2, edit("one", "two"), None)
            .await
            .unwrap();
        let page = read_artifact(&store, id()).await.unwrap();
        assert_eq!((page.content.as_str(), page.artifact.facts.version), ("<p>two</p>", 3));
    }

    #[tokio::test]
    async fn only_the_newest_earlier_pages_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(dir.path());
        let made = create_artifact(&store, "Orbit", "<p>0</p>").await.unwrap();
        for version in 1..=MAX_ARTIFACT_VERSIONS + 2 {
            let page = ArtifactChange::Content(format!("<p>{version}</p>"));
            change_artifact(&store, made.id.clone(), version, page, None)
                .await
                .unwrap();
        }
        let page = read_artifact(&store, made.id.clone()).await.unwrap();
        assert_eq!(page.versions.len(), MAX_ARTIFACT_VERSIONS as usize);
        assert_eq!(page.versions.last().map(|v| v.version), Some(3));
    }

    #[tokio::test]
    async fn an_artifact_is_found_by_its_path_until_it_is_deleted_and_tags_are_tidied() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(dir.path());
        let made = create_artifact(&store, "Orbit", "<p>one</p>").await.unwrap();
        let tags = vec![" Physics ".into(), "physics".into(), String::new(), "Space".into()];
        set_artifact_tags(&store, made.id.clone(), tags).await.unwrap();

        let found = find_artifact(&store, made.path.clone()).await.unwrap().unwrap();
        assert_eq!((found.id.clone(), found.chat_id.clone()), (made.id.clone(), None));
        assert_eq!(found.facts.tags, vec!["Physics", "Space"]);
        assert_eq!(list_artifact_tags(&store).await.unwrap(), vec!["Physics", "Space"]);

        delete_asset(&store, made.id.clone()).await.unwrap();
        assert_eq!(find_artifact(&store, made.path).await.unwrap(), None);
        assert!(set_artifact_title(&store, made.id, "Gone").await.is_err());
    }
}
