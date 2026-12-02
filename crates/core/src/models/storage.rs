//! Model storage in the model directory (Settings; default `<app data>/models`), checked by size and SHA-256. The app's
//! own layout keeps a model's files in `<dir>/<id>/`; a Hugging Face cache directory is read and written in its layout
//! (`models--org--repo/snapshots/<revision>/<file>` linked to `blobs/<sha256>`), so other apps share them. Only the
//! catalog's exact files count; nothing else in the directory is looked at.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use sha2::{Digest, Sha256};

use super::catalog::{LocalModel, ModelFile, Source};
use crate::{Error, Paths, Result};

/// The model directory the user chose; None: the app's own (`<app data>/models`).
static DIRECTORY: Mutex<Option<PathBuf>> = Mutex::new(None);

/// How files sit in the model directory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Layout {
    /// `<dir>/<id>/<file>`.
    Own,
    /// `<dir>/models--org--repo/snapshots/<revision>/<file>` → `blobs/<sha256>`.
    HuggingFace,
}

/// Characters a model path can't hold: the engine's preset file ends a value at `;` or `#`, and a line at a line break.
const UNWRITABLE: &[char] = &[';', '#', '\n', '\r'];

/// Uses `dir` as the model directory from now on (None: the app's own); true when that changed it. Refused when it can't
/// be read or written, or its path can't go into the engine's presets, so the one in use stays.
pub fn set_model_directory(dir: Option<PathBuf>) -> Result<bool> {
    if let Some(dir) = &dir {
        if dir.to_string_lossy().contains(UNWRITABLE) {
            return Err(Error::InvalidInput(format!(
                "a model folder's path can't contain ; # or a line break: {}",
                dir.display()
            )));
        }
        fs::create_dir_all(dir)?;
        fs::read_dir(dir)?;
    }
    let mut current = DIRECTORY.lock();
    let changed = *current != dir;
    *current = dir;
    Ok(changed)
}

/// The model directory in use.
pub fn get_model_root(paths: &Paths) -> PathBuf {
    DIRECTORY
        .lock()
        .clone()
        .unwrap_or_else(|| paths.app_data.join("models"))
}

/// A Hugging Face cache: named `…/huggingface/hub`, or already holding `models--…` folders.
pub(crate) fn read_layout(root: &Path) -> Layout {
    let named = root.ends_with("huggingface/hub");
    let holds = fs::read_dir(root).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("models--"))
    });
    if named || holds {
        Layout::HuggingFace
    } else {
        Layout::Own
    }
}

/// Where `file` of `model` lives (or will) in the model directory.
pub fn get_file_path(paths: &Paths, model: &LocalModel, file: &ModelFile) -> PathBuf {
    get_path_in(&get_model_root(paths), model, file)
}

pub(crate) fn get_path_in(root: &Path, model: &LocalModel, file: &ModelFile) -> PathBuf {
    match read_layout(root) {
        Layout::Own => root.join(model.id).join(file.name),
        Layout::HuggingFace => build_repo_dir(root, model.source_of(file))
            .join("snapshots")
            .join(model.source_of(file).revision)
            .join(file.name),
    }
}

/// `models--org--repo` for a repository, as the Hugging Face cache names it.
fn build_repo_dir(root: &Path, source: &Source) -> PathBuf {
    root.join(format!("models--{}", source.repository.replace('/', "--")))
}

/// Where an unfinished download of `file` grows: beside it (the app's own layout) or as the cache's
/// `blobs/<sha256>.incomplete`.
pub fn get_part_path(paths: &Paths, model: &LocalModel, file: &ModelFile) -> PathBuf {
    get_part_path_in(&get_model_root(paths), model, file)
}

pub(crate) fn get_part_path_in(root: &Path, model: &LocalModel, file: &ModelFile) -> PathBuf {
    match read_layout(root) {
        Layout::Own => root.join(model.id).join(format!("{}.part", file.name)),
        Layout::HuggingFace => build_repo_dir(root, model.source_of(file))
            .join("blobs")
            .join(format!("{}.incomplete", file.sha256)),
    }
}

pub(crate) fn has_file(paths: &Paths, model: &LocalModel, file: &ModelFile) -> bool {
    fs::metadata(get_file_path(paths, model, file)).is_ok_and(|m| m.len() == file.bytes)
}

pub fn is_installed(paths: &Paths, model: &LocalModel) -> bool {
    model.files.iter().all(|f| has_file(paths, model, f))
}

/// What the old app's system downloads kept of a stopped transfer, beside its part file. Nothing writes it now; it is
/// only cleaned up with the model.
fn get_resume_path(part: &Path) -> PathBuf {
    PathBuf::from(format!("{}.resume", part.display()))
}

/// Some of the model is here: a whole file, or part of one to resume.
pub fn is_started(paths: &Paths, model: &LocalModel) -> bool {
    model
        .files
        .iter()
        .any(|f| has_file(paths, model, f) || get_part_path(paths, model, f).exists())
}

/// The path of `file` once every file of `model` is in place; `NotFound` until then.
pub fn get_installed_path(paths: &Paths, model: &LocalModel, file: &ModelFile) -> Result<PathBuf> {
    if !is_installed(paths, model) {
        return Err(Error::NotFound(format!("the model {} isn't downloaded", model.id)));
    }
    Ok(get_file_path(paths, model, file))
}

/// What the system can free for a download the user asked for (purgeable space included).
#[cfg(target_os = "macos")]
pub fn get_free_space(paths: &Paths) -> Result<u64> {
    use objc2_foundation::{NSArray, NSNumber, NSString, NSURL, NSURLVolumeAvailableCapacityForImportantUsageKey};

    let url = NSURL::fileURLWithPath(&NSString::from_str(&paths.app_data.to_string_lossy()));
    // SAFETY: the key is a Foundation constant.
    let key = unsafe { NSURLVolumeAvailableCapacityForImportantUsageKey };
    let values = url
        .resourceValuesForKeys_error(&NSArray::from_slice(&[key]))
        .map_err(|e| Error::Io(std::io::Error::other(e.localizedDescription().to_string())))?;
    values
        .objectForKey(key)
        .and_then(|value| value.downcast::<NSNumber>().ok())
        .map(|bytes| bytes.unsignedLongLongValue())
        .ok_or_else(|| Error::Io(std::io::Error::other("free space is unknown")))
}

/// What the system can free for a download: macOS only.
#[cfg(not(target_os = "macos"))]
pub fn get_free_space(_paths: &Paths) -> Result<u64> {
    Err(Error::Unavailable("free space is read on macOS only".into()))
}

/// Deletes the model's files and partial downloads (in a Hugging Face cache, each file's snapshot link and blob).
pub fn remove_model_files(paths: &Paths, model: &LocalModel) -> Result<()> {
    let root = get_model_root(paths);
    for file in model.files {
        let path = get_path_in(&root, model, file);
        let blob = fs::canonicalize(&path).ok();
        remove_file_if_present(&path)?;
        let part = get_part_path_in(&root, model, file);
        remove_file_if_present(&get_resume_path(&part))?;
        remove_file_if_present(&part)?;
        if let Some(blob) = blob.filter(|b| *b != path) {
            remove_file_if_present(&blob)?;
        }
    }
    let own = root.join(model.id);
    if own.exists() && read_layout(&root) == Layout::Own {
        fs::remove_dir_all(own)?;
    }
    Ok(())
}

pub(crate) fn remove_file_if_present(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Checks a finished download against its catalog SHA-256, then moves it into place. A mismatch deletes it, so nothing
/// uses an unchecked file (blocking: it reads the whole file).
pub(crate) fn verify_and_place(name: &str, sha256: &str, part: &Path, target: &Path) -> Result<()> {
    let digest = hash_file_sha256(part)?;
    if digest != sha256 {
        fs::remove_file(part)?;
        return Err(Error::ChecksumMismatch(format!(
            "{name} didn't match its checksum; download it again"
        )));
    }
    place_file(part, target)
}

/// Moves a checked download into place: beside its name (the app's own layout), or as its blob with the snapshot linked
/// to it (a Hugging Face cache, where the part is `blobs/<sha256>.incomplete`).
fn place_file(part: &Path, target: &Path) -> Result<()> {
    let Some(blob) = part
        .to_str()
        .and_then(|p| p.strip_suffix(".incomplete"))
        .map(PathBuf::from)
    else {
        fs::rename(part, target)?;
        return Ok(());
    };
    fs::rename(part, &blob)?;
    remove_file_if_present(target)?;
    std::os::unix::fs::symlink(build_relative_blob(target, &blob), target)?;
    Ok(())
}

/// The blob as the cache links it from a snapshot: `../../blobs/<sha256>`.
fn build_relative_blob(target: &Path, blob: &Path) -> PathBuf {
    let depth = target.parent().map_or(0, |snapshot| {
        snapshot
            .strip_prefix(blob.parent().and_then(Path::parent).unwrap_or(snapshot))
            .map_or(0, |p| p.components().count())
    });
    let mut path = PathBuf::new();
    (0..depth).for_each(|_| path.push(".."));
    path.join("blobs").join(blob.file_name().unwrap_or_default())
}

pub(crate) fn hash_file_sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::catalog;

    #[test]
    fn sha256_of_known_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("models-sha-test");
        fs::write(&path, b"abc").unwrap();
        assert_eq!(
            hash_file_sha256(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_file_sits_where_the_directory_s_layout_puts_it() {
        let model = catalog::find_model("nemotron-3.5-bolt-e4b").unwrap();
        let draft = model.files.iter().find(|f| f.name.contains("DFlash")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let own = dir.path().join("own");
        fs::create_dir_all(&own).unwrap();
        assert_eq!(
            get_path_in(&own, model, draft),
            own.join("nemotron-3.5-bolt-e4b").join(draft.name)
        );
        let hub = dir.path().join("store-layout/huggingface/hub");
        let path = get_path_in(&hub, model, draft);
        assert!(path.starts_with(hub.join("models--nvidia--NVIDIA-Nemotron-3.5-Bolt-E4B-4GB-DFlash/snapshots")));
        assert!(path.ends_with(draft.name));
    }

    #[test]
    fn a_snapshot_links_to_its_blob_two_levels_up() {
        let repo = Path::new("/hub/models--org--repo");
        let blob = repo.join("blobs/abc");
        assert_eq!(
            build_relative_blob(&repo.join("snapshots/rev1/model.gguf"), &blob),
            PathBuf::from("../../blobs/abc")
        );
    }

    /// Which catalog models a real directory holds, by exact file and size: `MODEL_DIR` (e.g. a Hugging Face cache).
    #[test]
    #[ignore = "reads a real model directory"]
    fn a_real_directory_s_models() {
        let root = PathBuf::from(std::env::var("MODEL_DIR").unwrap());
        println!("LAYOUT {:?}", read_layout(&root));
        for model in catalog::MODELS {
            let have = model
                .files
                .iter()
                .filter(|f| fs::metadata(get_path_in(&root, model, f)).is_ok_and(|m| m.len() == f.bytes))
                .count();
            println!("MODEL {:<24} {have}/{} files", model.id, model.files.len());
        }
    }

    #[test]
    fn a_folder_the_presets_cant_hold_is_refused() {
        let base = tempfile::tempdir().unwrap();
        for name in ["a;b", "a#b", "a\nb", "a\rb"] {
            let dir = base.path().join(name);
            assert!(
                matches!(set_model_directory(Some(dir.clone())), Err(Error::InvalidInput(_))),
                "{name:?}"
            );
            assert!(!dir.exists());
        }
    }
}
