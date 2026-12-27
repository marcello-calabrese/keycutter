//! Starts Key Cutter: arguments, the one-copy check, the diagnostics log and GPUI.

// No console window.
#![windows_subsystem = "windows"]

use std::{fs, fs::File, sync::Mutex};

use anyhow::{Context as _, Result};
use gpui_kit::QuitMode;
use keycutter::{
    platform::instance::{self, Instance},
    storage::JsonStore,
    ui::{app, assets::AppAssets, theme},
};
use tracing::Level;
use tracing_subscriber::{filter::Targets, fmt, layer::SubscriberExt as _};

fn main() {
    let hidden = std::env::args_os().skip(1).any(|arg| arg == "--hidden");

    let show_event = match instance::claim() {
        Instance::Second(event) => {
            if let Some(event) = event.filter(|_| !hidden) {
                event.signal();
            }
            return;
        }
        Instance::First(event) => event,
    };

    // Without a log the app still runs (SPEC.md 4.5).
    let _ = start_logging();
    let show_event = show_event
        .inspect_err(|code| tracing::warn!(code, "the one-copy check failed"))
        .ok();

    gpui_kit::application()
        .with_assets(AppAssets)
        // Closing the last window must not end the app (R47).
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::apply(cx);
            app::start(hidden, show_event, cx);
        });
}

/// Empties `diagnostics.log` and sends this app's warnings and errors to it.
/// Messages of other libraries are left out, as they may hold paths.
fn start_logging() -> Result<()> {
    let folder = JsonStore::default_folder().context("finding the app data folder")?;
    fs::create_dir_all(&folder).context("creating the app data folder")?;
    let file = File::create(folder.join("diagnostics.log")).context("creating the log")?;
    let subscriber = tracing_subscriber::registry()
        .with(fmt::layer().with_ansi(false).with_writer(Mutex::new(file)))
        .with(Targets::new().with_target("keycutter", Level::INFO));
    tracing::subscriber::set_global_default(subscriber).context("starting the log")?;
    Ok(())
}
