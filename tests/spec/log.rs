//! What reaches the diagnostics log (SPEC.md 4.5): the kind of trouble, never names,
//! paths or combinations.

use std::{
    cell::RefCell,
    fs::{self, OpenOptions},
    io,
    os::windows::fs::OpenOptionsExt as _,
    path::PathBuf,
    sync::Once,
    time::Instant,
};

use keycutter::{
    ports::{AppEvent, BindingStore as _, LaunchError, LoadOutcome, RegisterError},
    sorting::SortOrder,
    storage::JsonStore,
};

use crate::support::{App, NOTEPAD, World, id, three};

thread_local! {
    /// Each test runs on its own thread, so each has its own log.
    static LOG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

struct ToThisThread;

impl io::Write for ToThisThread {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        LOG.with_borrow_mut(|log| log.extend_from_slice(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Runs something and returns the lines it logged.
fn logged(action: impl FnOnce()) -> Vec<String> {
    static START: Once = Once::new();
    START.call_once(|| {
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_writer(|| ToThisThread)
            .finish();
        tracing::subscriber::set_global_default(subscriber).expect("the only subscriber");
        // Other tests may have passed these places before there was a subscriber.
        tracing::callsite::rebuild_interest_cache();
    });
    LOG.with_borrow_mut(Vec::clear);
    action();
    let text = LOG.with_borrow(|log| String::from_utf8_lossy(log).into_owned());
    text.lines().map(str::to_owned).collect()
}

fn assert_private(lines: &[String], secrets: &[&str]) {
    for line in lines {
        for secret in secrets {
            assert!(!line.contains(secret), "{secret:?} is in {line:?}");
        }
    }
}

/// Loads a file with this text and returns the log and the outcome.
fn load(text: &str) -> (Vec<String>, LoadOutcome) {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("shortcuts.json"), text).unwrap();
    let mut outcome = None;
    let lines = logged(|| {
        outcome = Some(JsonStore::new(folder.path().to_path_buf()).load());
    });
    let path = folder.path().to_string_lossy().into_owned();
    assert_private(&lines, &[&path, "shortcuts.", "Secret", "Ctrl"]);
    (lines, outcome.expect("an outcome"))
}

#[test]
fn log_4_5_damaged_and_newer_files_give_one_line_without_content() {
    let damaged = r#"{"version": 1, "Secret": "Ctrl+Alt+N"}"#;
    let (lines, outcome) = load(damaged);
    assert!(matches!(outcome, LoadOutcome::Corrupt { .. }));
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (lines, outcome) = load(r#"{"version": 2, "Secret": "Ctrl+Alt+N"}"#);
    assert!(matches!(outcome, LoadOutcome::Blocked { .. }));
    assert_eq!(lines.len(), 1, "{lines:?}");
    // The unknown sort choice of 4.4 is logged, but not quoted.
    let (lines, outcome) = load(r#"{"version": 1, "sort": "Secret", "shortcuts": []}"#);
    assert!(matches!(outcome, LoadOutcome::Loaded { .. }));
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (lines, _) = load(r#"{"version": 1, "sort": "name", "shortcuts": []}"#);
    assert_eq!(lines, Vec::<String>::new());
}

#[test]
fn log_4_5_an_unreadable_file_gives_the_windows_code() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("shortcuts.json");
    fs::write(&file, "{}").unwrap();
    let mut options = OpenOptions::new();
    let held = options.read(true).share_mode(0).open(&file).unwrap();
    let lines = logged(|| {
        JsonStore::new(folder.path().to_path_buf()).load();
    });
    drop(held);
    assert_eq!(lines.len(), 1, "{lines:?}");
    // 32 is "used by another process".
    assert!(lines[0].contains("32"), "{lines:?}");
    assert_private(&lines, &["shortcuts.", &folder.path().to_string_lossy()]);
}

#[test]
fn log_4_5_the_controller_logs_no_names_paths_or_combinations() {
    let lines = logged(|| {
        let mut world = World::default();
        let refusal = RegisterError::AlreadyInUse;
        world.refused.insert("Ctrl+Alt+B".to_owned(), refusal);
        let outcome = LoadOutcome::Loaded {
            bindings: three(),
            sort: SortOrder::OldestFirst,
        };
        let mut app = App::start(outcome, true, world);
        app.press("Ctrl+Alt+N", Instant::now());
        let request = app.world().launches[0].clone();
        let target = PathBuf::from(r"C:\Apps\Secret.exe");
        let result = Err(LaunchError::LinkTargetMissing(target));
        let finished = AppEvent::LaunchFinished { request, result };
        app.controller.handle(finished, Instant::now());
        app.world_mut().save_fails = true;
        app.world_mut().unregister_fails = true;
        app.add("Secret", "Ctrl+Alt+K", NOTEPAD).unwrap_err();
        app.controller.delete(id(1));
        app.controller.set_sort(SortOrder::NameAToZ);
    });
    // Refused, failed launch, failed save, failed release, failed delete, failed sort.
    assert_eq!(lines.len(), 6, "{lines:#?}");
    assert_private(
        &lines,
        &[
            "Notes", "Browser", "Drawing", "Secret", "Ctrl", "C:", "notepad", ".exe",
        ],
    );
}
