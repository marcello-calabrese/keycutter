//! The JSON file: load, check and safe write (R40 to R45, R69, SPEC.md 4.3 and 4.4).

use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{
    model::{Binding, BindingId, BindingName, KeyCombo, ProgramPath},
    ports::{BindingStore, LoadOutcome, StoreError},
    rules::{MAX_BINDINGS, check_combo, same_name},
    sorting::SortOrder,
};

const FILE: &str = "shortcuts.json";
const TEMPORARY: &str = "shortcuts.json.tmp";
const VERSION: u64 = 1;

// `serde` fills these structs from JSON. `deny_unknown_fields` rejects extra fields.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileData {
    version: u64,
    // Any JSON value is accepted here: a bad choice must not cost the list.
    #[serde(default)]
    sort: Option<serde_json::Value>,
    shortcuts: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: u32,
    name: String,
    keys: String,
    program: String,
}

fn sort_name(sort: SortOrder) -> &'static str {
    match sort {
        SortOrder::OldestFirst => "oldest",
        SortOrder::NewestFirst => "newest",
        SortOrder::NameAToZ => "name",
    }
}

fn read_sort(value: Option<&serde_json::Value>) -> SortOrder {
    let text = value.and_then(serde_json::Value::as_str);
    SortOrder::ALL
        .into_iter()
        .find(|&sort| text == Some(sort_name(sort)))
        .unwrap_or_else(|| {
            tracing::warn!("the sort value is missing or unknown; using oldest first");
            SortOrder::OldestFirst
        })
}

/// Why the content cannot be used.
enum Rejected {
    /// R44.
    Invalid,
    /// R45: written by a newer version.
    Newer,
}

/// Turns one entry into a shortcut, checking it against those before it.
fn check_entry(entry: Entry, before: &[Binding]) -> Option<Binding> {
    let id = BindingId::new(entry.id)?;
    let name = BindingName::parse(&entry.name).ok()?;
    let combo: KeyCombo = entry.keys.parse().ok()?;
    let program = ProgramPath::parse(Path::new(&entry.program)).ok()?;
    let valid = name.as_str() == entry.name
        && before.iter().all(|b| b.id() != id)
        && same_name(&name, before, None).is_none()
        && check_combo(combo, before, None).is_ok();
    valid.then(|| Binding::new(id, name, combo, program))
}

fn parse(bytes: &[u8]) -> Result<(Vec<Binding>, SortOrder), Rejected> {
    // The version is read first: a newer file may have any other shape.
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| Rejected::Invalid)?;
    match value.get("version").and_then(serde_json::Value::as_u64) {
        Some(VERSION) => {}
        Some(newer) if newer > VERSION => return Err(Rejected::Newer),
        _ => return Err(Rejected::Invalid),
    }
    // Read again from the bytes, so that a repeated field is noticed.
    let data: FileData = serde_json::from_slice(bytes).map_err(|_| Rejected::Invalid)?;
    if data.shortcuts.len() > MAX_BINDINGS {
        return Err(Rejected::Invalid);
    }
    let mut bindings = Vec::with_capacity(data.shortcuts.len());
    for entry in data.shortcuts {
        let binding = check_entry(entry, &bindings).ok_or(Rejected::Invalid)?;
        bindings.push(binding);
    }
    Ok((bindings, read_sort(data.sort.as_ref())))
}

/// The list in `shortcuts.json`.
#[derive(Debug)]
pub struct JsonStore {
    folder: PathBuf,
    blocked: bool,
}

impl JsonStore {
    /// Uses the file in this folder, which is created at the first save.
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            blocked: false,
        }
    }

    /// A store for when the local app data folder cannot be found (SPEC.md 5.2).
    pub fn unavailable() -> Self {
        Self {
            folder: PathBuf::from(r"%LOCALAPPDATA%\KeyCutter"),
            blocked: true,
        }
    }

    /// `%LOCALAPPDATA%\KeyCutter`, if Windows says where that is.
    pub fn default_folder() -> Option<PathBuf> {
        directories::BaseDirs::new().map(|dirs| dirs.data_local_dir().join("KeyCutter"))
    }

    fn path(&self) -> PathBuf {
        self.folder.join(FILE)
    }

    fn block(&mut self) -> LoadOutcome {
        self.blocked = true;
        LoadOutcome::Blocked { path: self.path() }
    }

    /// R44: keeps the damaged file under another name.
    fn set_aside(&mut self) -> LoadOutcome {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        let kept_as = self
            .folder
            .join(format!("shortcuts.corrupt-{seconds}.json"));
        // Renaming would replace an earlier copy of the same second, so refuse.
        if kept_as.exists() {
            tracing::error!(kind = "name taken", "the damaged file could not be renamed");
            return self.block();
        }
        if let Err(error) = fs::rename(self.path(), &kept_as) {
            tracing::error!(
                code = error.raw_os_error(),
                "the damaged file could not be renamed"
            );
            return self.block();
        }
        LoadOutcome::Corrupt { kept_as }
    }
}

impl BindingStore for JsonStore {
    fn load(&mut self) -> LoadOutcome {
        if self.blocked {
            return self.block();
        }
        let bytes = match fs::read(self.path()) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return LoadOutcome::Loaded {
                    bindings: Vec::new(),
                    sort: SortOrder::OldestFirst,
                };
            }
            Err(error) => {
                tracing::error!(code = error.raw_os_error(), "the file cannot be read");
                return self.block();
            }
        };
        match parse(&bytes) {
            Ok((bindings, sort)) => LoadOutcome::Loaded { bindings, sort },
            // Only the kind is logged: the parser's text may quote the file.
            Err(Rejected::Newer) => {
                tracing::error!(kind = "newer version", "the file is left alone");
                self.block()
            }
            Err(Rejected::Invalid) => {
                tracing::warn!(kind = "invalid content", "the file is damaged");
                self.set_aside()
            }
        }
    }

    fn save(&mut self, bindings: &[Binding], sort: SortOrder) -> Result<(), StoreError> {
        if self.blocked {
            return Err(StoreError::Blocked);
        }
        let data = FileData {
            version: VERSION,
            sort: Some(sort_name(sort).into()),
            shortcuts: bindings
                .iter()
                .map(|b| Entry {
                    id: b.id().get(),
                    name: b.name().to_string(),
                    keys: b.combo().to_string(),
                    program: b.program().as_path().to_string_lossy().into_owned(),
                })
                .collect(),
        };
        let text = serde_json::to_string_pretty(&data)?;
        fs::create_dir_all(&self.folder)?;
        let temporary = self.folder.join(TEMPORARY);
        // R42: the old file stays complete until the rename.
        let mut file = File::create(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        // Close the file before renaming it.
        drop(file);
        fs::rename(&temporary, self.path())?;
        Ok(())
    }
}
