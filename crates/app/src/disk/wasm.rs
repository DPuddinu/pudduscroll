use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use super::indexed_db::{load_library, save_library};

struct Store {
    files: BTreeMap<String, Vec<u8>>,
    dirs: BTreeSet<String>,
}

static STORE: Mutex<Store> = Mutex::new(Store {
    files: BTreeMap::new(),
    dirs: BTreeSet::new(),
});

thread_local! {
    static READY: Cell<bool> = const { Cell::new(false) };
    static DIRTY: Cell<bool> = const { Cell::new(false) };
    static WRITING: Cell<bool> = const { Cell::new(false) };
    static ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn store() -> std::sync::MutexGuard<'static, Store> {
    STORE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn note_error(error: String) {
    ERROR.with(|slot| *slot.borrow_mut() = Some(error));
}

pub(super) fn take_error() -> Option<String> {
    ERROR.with(|slot| slot.borrow_mut().take())
}

fn key(path: &Path) -> String {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop();
            }
            Component::RootDir => {}
            Component::Prefix(prefix) => {
                parts.push(prefix.as_os_str().to_string_lossy().replace('\\', ""));
            }
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
        }
    }
    parts.join("/")
}

fn missing(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("missing {}", path.display()),
    )
}

fn library_root() -> String {
    key(&crate::library::library_directory())
}

pub(super) fn in_library(key: &str) -> bool {
    let root = library_root();
    key == root || key.starts_with(&format!("{root}/"))
}

pub(super) fn read(path: &Path) -> io::Result<Vec<u8>> {
    store()
        .files
        .get(&key(path))
        .cloned()
        .ok_or_else(|| missing(path))
}

pub(super) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let file_key = key(path);
    let mut parents = PathBuf::new();
    if let Some(parent) = path.parent() {
        parents = parent.to_path_buf();
    }
    if parents.as_os_str().is_empty() {
        remember_dirs(path);
    } else {
        create_dir_all(&parents);
    }
    let mut store = store();
    store.files.insert(file_key, bytes.to_vec());
    drop(store);
    Ok(())
}

fn remember_dirs(path: &Path) {
    let mut built = String::new();
    for component in path.components() {
        let Component::Normal(part) = component else {
            continue;
        };
        if !built.is_empty() {
            built.push('/');
        }
        built.push_str(&part.to_string_lossy());
        store().dirs.insert(built.clone());
    }
}

pub(super) fn create_dir_all(path: &Path) {
    remember_dirs(path);
}

pub(super) fn remove_file(path: &Path) -> io::Result<()> {
    let file_key = key(path);
    let mut store = store();
    if store.files.remove(&file_key).is_none() {
        return Err(missing(path));
    }
    Ok(())
}

pub(super) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let bytes = read(from)?;
    write(to, &bytes)?;
    let _ = remove_file(from);
    Ok(())
}

pub(super) fn remove_dir_all(path: &Path) -> io::Result<()> {
    let dir_key = key(path);
    if !exists(path) {
        return Err(missing(path));
    }
    let prefix = format!("{dir_key}/");
    let mut store = store();
    store
        .files
        .retain(|key, _| key != &dir_key && !key.starts_with(&prefix));
    store
        .dirs
        .retain(|key| key != &dir_key && !key.starts_with(&prefix));
    Ok(())
}

pub(super) fn exists(path: &Path) -> bool {
    let file_key = key(path);
    let prefix = format!("{file_key}/");
    let store = store();
    store.files.contains_key(&file_key)
        || store.dirs.contains(&file_key)
        || store.files.keys().any(|key| key.starts_with(&prefix))
        || store.dirs.iter().any(|key| key.starts_with(&prefix))
}

pub(super) fn list(path: &Path) -> io::Result<Vec<PathBuf>> {
    if !exists(path) {
        return Err(missing(path));
    }
    let dir_key = key(path);
    let prefix = format!("{dir_key}/");
    let store = store();
    let mut names = BTreeSet::new();
    for key in store
        .files
        .keys()
        .chain(store.dirs.iter())
        .filter(|key| key.starts_with(&prefix))
    {
        let rest = &key[prefix.len()..];
        let Some(name) = rest.split('/').next() else {
            continue;
        };
        if !name.is_empty() {
            names.insert(format!("{prefix}{name}"));
        }
    }
    Ok(names.into_iter().map(PathBuf::from).collect())
}

pub(super) fn sync() {
    if !READY.with(Cell::get) {
        return;
    }
    DIRTY.with(|dirty| dirty.set(true));
    if WRITING.with(Cell::get) {
        return;
    }
    WRITING.with(|writing| writing.set(true));
    wasm_bindgen_futures::spawn_local(async move {
        loop {
            let dirty = DIRTY.with(|dirty| {
                let value = dirty.get();
                dirty.set(false);
                value
            });
            if !dirty {
                break;
            }
            let files = library_files();
            if let Err(error) = save_library(&files).await {
                note_error(error);
                break;
            }
        }
        WRITING.with(|writing| writing.set(false));
        if DIRTY.with(Cell::get) {
            sync();
        }
    });
}

fn library_files() -> Vec<(String, Vec<u8>)> {
    store()
        .files
        .iter()
        .filter(|(key, _)| in_library(key))
        .map(|(key, bytes)| (key.clone(), bytes.clone()))
        .collect()
}

pub(super) async fn hydrate() -> Result<(), String> {
    let files = load_library().await?;
    for (file_key, bytes) in files {
        let path = PathBuf::from(&file_key);
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            create_dir_all(parent);
        }
        store().files.insert(file_key, bytes);
    }
    READY.with(|ready| ready.set(true));
    Ok(())
}
