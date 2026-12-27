//! The JSON file, in temporary folders only (R40 to R45, R69, SPEC.md 4.3 and 4.4).

use std::{
    fs::{self, OpenOptions},
    os::windows::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
};

use keycutter::{
    model::Binding,
    ports::{BindingStore, LoadOutcome, StoreError},
    sorting::SortOrder,
    storage::JsonStore,
};
use tempfile::TempDir;

use crate::support::{FIREFOX, NOTEPAD, binding, many, nth_keys};

/// The example of SPEC.md 4.3.
const EXAMPLE: &str = r#"{
  "version": 1,
  "sort": "oldest",
  "shortcuts": [
    {
      "id": 1,
      "name": "Notes",
      "keys": "Ctrl+Alt+N",
      "program": "C:\\Windows\\notepad.exe"
    },
    {
      "id": 2,
      "name": "Browser",
      "keys": "Ctrl+Alt+B",
      "program": "C:\\Users\\Public\\Desktop\\Firefox.lnk"
    }
  ]
}"#;

fn two() -> Vec<Binding> {
    vec![
        binding(1, "Notes", "Ctrl+Alt+N", NOTEPAD),
        binding(2, "Browser", "Ctrl+Alt+B", FIREFOX),
    ]
}

fn temp() -> TempDir {
    tempfile::tempdir().expect("a temporary folder")
}

fn file(folder: &TempDir) -> PathBuf {
    folder.path().join("shortcuts.json")
}

fn load(folder: &TempDir) -> LoadOutcome {
    JsonStore::new(folder.path().to_path_buf()).load()
}

fn load_text(text: &str) -> (TempDir, LoadOutcome) {
    let folder = temp();
    fs::write(file(&folder), text).unwrap();
    let outcome = load(&folder);
    (folder, outcome)
}

fn loaded(outcome: LoadOutcome) -> (Vec<Binding>, SortOrder) {
    match outcome {
        LoadOutcome::Loaded { bindings, sort } => (bindings, sort),
        other @ (LoadOutcome::Corrupt { .. } | LoadOutcome::Blocked { .. }) => {
            panic!("not loaded: {other:?}")
        }
    }
}

fn files_in(folder: &TempDir) -> Vec<String> {
    let entries = fs::read_dir(folder.path()).unwrap();
    let names = entries.map(|e| e.unwrap().file_name().to_string_lossy().into_owned());
    let mut names: Vec<_> = names.collect();
    names.sort();
    names
}

fn assert_corrupt(text: &str) {
    let (folder, outcome) = load_text(text);
    let LoadOutcome::Corrupt { kept_as } = outcome else {
        panic!("{outcome:?} for {text}");
    };
    assert_eq!(kept_as.parent(), Some(folder.path()));
    let name = kept_as.file_name().unwrap().to_str().unwrap().to_owned();
    let seconds = name
        .strip_prefix("shortcuts.corrupt-")
        .and_then(|rest| rest.strip_suffix(".json"))
        .expect("the name of R44");
    // Later than 2025, so it does count from 1970.
    assert!(seconds.parse::<u64>().unwrap() > 1_735_689_600, "{name}");
    assert_eq!(fs::read_to_string(&kept_as).unwrap(), text);
    assert_eq!(files_in(&folder), [name]);
}

fn assert_blocked(outcome: &LoadOutcome, path: &Path) {
    let LoadOutcome::Blocked { path: named } = outcome else {
        panic!("not blocked: {outcome:?}");
    };
    assert_eq!(named, path);
}

/// The example with one piece of its text replaced.
fn changed(from: &str, to: &str) -> String {
    assert!(EXAMPLE.contains(from), "{from}");
    EXAMPLE.replacen(from, to, 1)
}

#[test]
fn rule_40_and_4_3_the_file_text_is_exact() {
    let folder = temp();
    let mut store = JsonStore::new(folder.path().to_path_buf());
    store.save(&two(), SortOrder::OldestFirst).unwrap();
    let text = fs::read_to_string(file(&folder)).unwrap();
    assert_eq!(text.trim_end(), EXAMPLE);
    assert_eq!(files_in(&folder), ["shortcuts.json"]);
}

#[test]
fn rule_40_and_69_saving_then_loading_returns_the_same() {
    for (sort, text) in [
        (SortOrder::OldestFirst, "\"sort\": \"oldest\""),
        (SortOrder::NewestFirst, "\"sort\": \"newest\""),
        (SortOrder::NameAToZ, "\"sort\": \"name\""),
    ] {
        for list in [Vec::new(), two(), many(100)] {
            let folder = temp();
            let mut store = JsonStore::new(folder.path().to_path_buf());
            store.save(&list, sort).unwrap();
            assert!(fs::read_to_string(file(&folder)).unwrap().contains(text));
            assert_eq!(loaded(load(&folder)), (list, sort));
        }
    }
}

#[test]
fn rule_40_unusual_names_survive() {
    let list = vec![
        binding(1, "\u{1F511} \"key\" \\ caf\u{e9}", "Ctrl+Alt+N", NOTEPAD),
        binding(1_000_000, "b", "Alt+Left", r"\\server\share\a b.EXE"),
    ];
    let folder = temp();
    let mut store = JsonStore::new(folder.path().to_path_buf());
    store.save(&list, SortOrder::NameAToZ).unwrap();
    assert_eq!(loaded(load(&folder)), (list, SortOrder::NameAToZ));
}

#[test]
fn rule_42_a_leftover_temporary_file_is_ignored_then_overwritten() {
    let folder = temp();
    let temporary = folder.path().join("shortcuts.json.tmp");
    fs::write(&temporary, "half a fi").unwrap();
    assert_eq!(loaded(load(&folder)), (Vec::new(), SortOrder::OldestFirst));
    fs::write(file(&folder), EXAMPLE).unwrap();
    let mut store = JsonStore::new(folder.path().to_path_buf());
    assert_eq!(loaded(store.load()).0, two());
    assert_eq!(fs::read_to_string(&temporary).unwrap(), "half a fi");
    store.save(&two()[..1], SortOrder::OldestFirst).unwrap();
    assert_eq!(loaded(load(&folder)).0, two()[..1]);
    assert_eq!(files_in(&folder), ["shortcuts.json"]);
}

#[test]
fn rule_42_the_old_file_is_complete_when_a_save_fails() {
    let folder = temp();
    let mut store = JsonStore::new(folder.path().to_path_buf());
    store.save(&two(), SortOrder::OldestFirst).unwrap();
    // A folder in the place of the temporary file makes writing it impossible.
    fs::create_dir(folder.path().join("shortcuts.json.tmp")).unwrap();
    let result = store.save(&[], SortOrder::NewestFirst);
    assert!(matches!(result, Err(StoreError::Io(_))));
    assert_eq!(fs::read_to_string(file(&folder)).unwrap(), EXAMPLE);
}

#[test]
fn rule_42_the_old_file_is_complete_when_the_rename_fails() {
    let folder = temp();
    fs::write(file(&folder), EXAMPLE).unwrap();
    // Share mode 1 lets others read the file, but not replace it.
    let held = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(file(&folder))
        .unwrap();
    let mut store = JsonStore::new(folder.path().to_path_buf());
    let result = store.save(&[], SortOrder::NewestFirst);
    assert!(matches!(result, Err(StoreError::Io(_))));
    drop(held);
    assert_eq!(fs::read_to_string(file(&folder)).unwrap(), EXAMPLE);
}

#[test]
fn rule_43_no_file_is_an_empty_list_and_nothing_is_written_yet() {
    let parent = temp();
    let folder = parent.path().join("KeyCutter");
    let mut store = JsonStore::new(folder.clone());
    assert_eq!(loaded(store.load()), (Vec::new(), SortOrder::OldestFirst));
    assert!(!folder.exists());
    // The first save makes the folder too.
    store.save(&two(), SortOrder::OldestFirst).unwrap();
    assert!(folder.join("shortcuts.json").is_file());
}

#[test]
fn rule_44_damaged_text_is_set_aside() {
    // The first one is example 14.
    for text in [r#"{"version": 1, "short"#, "", "null", "[]", "hello", "{}"] {
        assert_corrupt(text);
    }
}

#[test]
fn rule_44_bad_version_or_fields() {
    let version = "\"version\": 1";
    for bad in ["0", "-1", "1.5", "\"1\"", "null", "true"] {
        assert_corrupt(&changed(version, &format!("\"version\": {bad}")));
    }
    assert_corrupt(&changed("\"version\": 1,", ""));
    for (from, to) in [
        ("\"version\": 1", "\"version\": 1, \"extra\": 0"),
        ("\"shortcuts\"", "\"bindings\""),
        ("\"id\": 1,", ""),
        ("\"name\": \"Notes\",", ""),
        ("\"keys\": \"Ctrl+Alt+N\",", ""),
        ("\"id\": 1", "\"id\": \"1\""),
        ("\"id\": 1", "\"id\": 1.5"),
        ("\"id\": 1", "\"id\": 1, \"note\": \"\""),
        ("\"name\": \"Notes\"", "\"name\": 5"),
        ("\"keys\": \"Ctrl+Alt+N\"", "\"keys\": null"),
        (
            "\"program\": \"C:\\\\Windows\\\\notepad.exe\"",
            "\"program\": 1",
        ),
    ] {
        assert_corrupt(&changed(from, to));
    }
    assert_corrupt(r#"{"version": 1, "sort": "oldest"}"#);
    assert_corrupt(r#"{"version": 1, "sort": "oldest", "shortcuts": {}}"#);
}

#[test]
fn rule_44_bad_ids() {
    for id in ["0", "-1", "1000001", "4294967296", "2"] {
        // The last one repeats the id of Browser.
        assert_corrupt(&changed("\"id\": 1", &format!("\"id\": {id}")));
    }
}

#[test]
fn rule_44_bad_names() {
    let long = "a".repeat(61);
    for name in [
        "", "   ", " Notes", "Notes ", "a\\nb", "a\\tb", "browser", "BROWSER", &long,
    ] {
        assert_corrupt(&changed("\"Notes\"", &format!("\"{name}\"")));
    }
}

#[test]
fn rule_44_bad_keys() {
    for keys in [
        "",
        "N",
        "Shift+N",
        "ctrl+alt+n",
        "Alt+Ctrl+N",
        "Ctrl+Ctrl+N",
        "Win+N",
        "Ctrl+F12",
        "Alt+F4",
        "Ctrl+Alt+Delete",
        "Ctrl+Alt+Shift+Delete",
        "Ctrl+Alt+B",
    ] {
        assert_corrupt(&changed("Ctrl+Alt+N", keys));
    }
}

#[test]
fn rule_44_bad_programs() {
    for path in [
        "",
        "notepad.exe",
        r"\\Windows\\notepad.exe",
        r"C:\\a.bat",
        r"C:\\a",
    ] {
        assert_corrupt(&changed(r"C:\\Windows\\notepad.exe", path));
    }
}

#[test]
fn rule_20_and_44_control_characters_in_a_program() {
    // Written the way JSON writes them, so the file itself is valid text.
    for path in [
        r"C:\\a.bat\u0000.exe",
        r"C:\\a\u0000.exe",
        r"C:\\a.exe\u0000",
        r"C:\\a\n.exe",
        r"C:\\a\r.lnk",
        r"C:\\a\tb.exe",
        r"C:\\a\u001b.exe",
        r"C:\\a\u007f.exe",
        r"C:\\a\u0085.exe",
    ] {
        assert_corrupt(&changed(r"C:\\Windows\\notepad.exe", path));
    }
}

#[test]
fn rule_44_more_than_100_shortcuts() {
    let entry = |index: usize| {
        let (id, keys) = (index + 1, nth_keys(index));
        format!(r#"{{"id":{id},"name":"n{id}","keys":"{keys}","program":"C:\\a.exe"}}"#)
    };
    let text = |count: usize| {
        let entries: Vec<_> = (0..count).map(entry).collect();
        let entries = entries.join(",");
        format!(r#"{{"version":1,"sort":"oldest","shortcuts":[{entries}]}}"#)
    };
    assert_eq!(loaded(load_text(&text(100)).1).0.len(), 100);
    assert_corrupt(&text(101));
}

#[test]
fn rule_44_missing_programs_and_warned_combinations_are_not_errors() {
    let text = changed(r"C:\\Windows\\notepad.exe", r"C:\\nowhere\\gone.exe")
        .replace("Ctrl+Alt+N", "Ctrl+S");
    assert_eq!(loaded(load_text(&text).1).0.len(), 2);
}

#[test]
fn rule_69_and_4_4_an_unknown_sort_never_costs_the_list() {
    let sort = "\"sort\": \"oldest\",";
    let mut texts = vec![changed(sort, "")];
    for value in [
        "\"newset\"",
        "\"Newest\"",
        "\"\"",
        "3",
        "null",
        "[1]",
        "{\"a\":1}",
    ] {
        texts.push(changed(sort, &format!("\"sort\": {value},")));
    }
    for text in texts {
        let (folder, outcome) = load_text(&text);
        assert_eq!(loaded(outcome), (two(), SortOrder::OldestFirst), "{text}");
        assert_eq!(fs::read_to_string(file(&folder)).unwrap(), text);
    }
}

#[test]
fn rule_45_a_newer_version_is_left_untouched() {
    for text in [
        r#"{"version": 2}"#,
        r#"{"version": 2, "anything": [1, 2]}"#,
        &changed("\"version\": 1", "\"version\": 999"),
    ] {
        let (folder, outcome) = load_text(text);
        assert_blocked(&outcome, &file(&folder));
        assert_eq!(files_in(&folder), ["shortcuts.json"]);
        assert_eq!(fs::read_to_string(file(&folder)).unwrap(), text);
    }
}

#[test]
fn rule_45_an_unreadable_file_is_never_written_to() {
    let folder = temp();
    fs::write(file(&folder), EXAMPLE).unwrap();
    // Share mode 0 lets nobody else open the file.
    let held = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(file(&folder))
        .unwrap();
    let mut store = JsonStore::new(folder.path().to_path_buf());
    assert_blocked(&store.load(), &file(&folder));
    drop(held);
    // It stays blocked although the file could be written now.
    let result = store.save(&[], SortOrder::NameAToZ);
    assert!(matches!(result, Err(StoreError::Blocked)));
    assert_eq!(files_in(&folder), ["shortcuts.json"]);
    assert_eq!(fs::read_to_string(file(&folder)).unwrap(), EXAMPLE);
}

#[test]
fn rule_45_a_damaged_file_that_cannot_be_renamed_is_left_untouched() {
    let folder = temp();
    fs::write(file(&folder), "damaged").unwrap();
    let held = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(file(&folder))
        .unwrap();
    let mut store = JsonStore::new(folder.path().to_path_buf());
    assert_blocked(&store.load(), &file(&folder));
    drop(held);
    let result = store.save(&[], SortOrder::OldestFirst);
    assert!(matches!(result, Err(StoreError::Blocked)));
    assert_eq!(fs::read_to_string(file(&folder)).unwrap(), "damaged");
    assert_eq!(files_in(&folder), ["shortcuts.json"]);
}

#[test]
fn rule_45_no_local_app_data_folder() {
    let mut store = JsonStore::unavailable();
    let path = Path::new(r"%LOCALAPPDATA%\KeyCutter\shortcuts.json");
    assert_blocked(&store.load(), path);
    let result = store.save(&[], SortOrder::OldestFirst);
    assert!(matches!(result, Err(StoreError::Blocked)));
}
