//! What outlives the window: the controller, the banners and the tray. It carries
//! out the controller's effects, opens the window and starts the app (SPEC.md 6.7).

use std::time::{Duration, Instant};

use async_channel::Sender;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, Task, TitlebarOptions,
    WindowBounds, WindowOptions, component::TitleBar, px, size,
};

use crate::{
    controller::{Controller, Ports, UiEffect},
    messages::{APP_NAME, Message},
    navigation::Banners,
    platform::{
        autostart::RunKey,
        files::DiskProgramFiles,
        hotkeys::{self, GlobalHotkeys, RefusingHotkeys},
        instance::ShowEvent,
        keys::WindowsLayout,
        launcher::ThreadLauncher,
        tray::Tray,
    },
    ports::{AppEvent, Autostart as _, HotkeyRegistrar},
    storage::JsonStore,
    test_session::TestState,
    ui::{main_window::MainView, theme},
};

/// How often the countdown of a test is looked at.
const TICK: Duration = Duration::from_millis(200);

/// The state shared by every window the app ever opens.
pub(crate) struct AppState {
    pub(crate) controller: Controller,
    pub(crate) banners: Banners,
    tray: Option<Tray>,
    window: Option<AnyWindowHandle>,
    opening: bool,
    /// Runs only while a test waits for its keypress.
    ticker: Option<Task<()>>,
    switch_shown_on: bool,
}

impl AppState {
    /// The state without a tray or a window, for the screen tests.
    #[cfg(test)]
    pub(crate) fn for_test(controller: Controller) -> Self {
        Self {
            controller,
            banners: Banners::default(),
            tray: None,
            window: None,
            opening: false,
            ticker: None,
            switch_shown_on: false,
        }
    }

    /// False if the tray icon could not be created (R52).
    pub(crate) fn has_tray(&self) -> bool {
        self.tray.is_some()
    }

    /// Does what the controller asks.
    pub(crate) fn apply(&mut self, effects: Vec<UiEffect>, cx: &mut Context<Self>) {
        for effect in effects {
            match effect {
                UiEffect::ShowWindow => {
                    // Opening a window reads this state, so it must wait until this
                    // update is over.
                    let app = cx.entity();
                    cx.defer(move |cx| show_window(&app, cx));
                }
                UiEffect::ShowBanner(message) => {
                    self.banners.push(message);
                    cx.notify();
                }
                UiEffect::SetTooltip(text) => {
                    if let Some(tray) = &self.tray {
                        tray.set_tooltip(&text);
                    }
                }
                UiEffect::Refresh => {
                    self.sync_switch(cx);
                    self.sync_ticker(cx);
                    cx.notify();
                }
                UiEffect::Quit => {
                    // Dropping the tray removes its icon.
                    self.tray = None;
                    cx.quit();
                }
            }
        }
    }

    fn sync_switch(&mut self, cx: &mut Context<Self>) {
        let on = self.controller.autostart_on();
        if on != self.switch_shown_on {
            self.switch_shown_on = on;
            theme::set_switch_knob(on, cx);
        }
    }

    fn test_is_waiting(&self) -> bool {
        self.controller
            .test()
            .is_some_and(|test| matches!(test.state(), TestState::Waiting { .. }))
    }

    fn sync_ticker(&mut self, cx: &mut Context<Self>) {
        if !self.test_is_waiting() {
            self.ticker = None;
        } else if self.ticker.is_none() {
            self.ticker = Some(cx.spawn(async move |app, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    let updated = app.update(cx, |app, cx| {
                        let effects = app.controller.tick(Instant::now());
                        app.apply(effects, cx);
                    });
                    if updated.is_err() {
                        break;
                    }
                }
            }));
        }
    }
}

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(980.), px(620.)),
            cx,
        ))),
        window_min_size: Some(size(px(760.), px(480.))),
        titlebar: Some(TitlebarOptions {
            // The control's own options leave the title empty.
            title: Some(APP_NAME.into()),
            ..TitleBar::title_bar_options()
        }),
        ..Default::default()
    }
}

/// Brings the window to the front, creating it if there is none (R49).
fn show_window(app: &Entity<AppState>, cx: &mut App) {
    if let Some(handle) = app.read(cx).window
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    if app.read(cx).opening {
        return;
    }
    app.update(cx, |app, _| app.opening = true);
    let options = window_options(cx);
    let state = app.clone();
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| MainView::new(state, window, cx))
    });
    let app = app.clone();
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            app.update(cx, |app, _| app.opening = false);
            match result {
                Ok((handle, _)) => {
                    app.update(cx, |app, _| app.window = Some(handle));
                    if let Err(error) = handle.update(cx, |_, window, _| window.activate_window()) {
                        tracing::warn!(%error, "the window could not be activated");
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "the window could not be opened");
                }
            }
        });
    })
    .detach();
}

/// The window is gone: forget what belonged to it (R39, R47, R52).
fn window_closed(app: &Entity<AppState>, cx: &mut App) {
    let quit = app.update(cx, |app, cx| {
        app.window = None;
        app.banners.window_closed();
        app.controller.stop_recording();
        app.controller.cancel_test();
        app.sync_ticker(cx);
        !app.has_tray()
    });
    if quit {
        cx.quit();
    }
}

/// Steps 3 to 6 of the startup order (SPEC.md 6.7).
///
/// # Arguments
/// * `hidden` - true if started with `--hidden`.
/// * `show_event` - signalled by a second copy.
/// * `cx` - GPUI, already initialised.
pub fn start(hidden: bool, show_event: Option<ShowEvent>, cx: &mut App) {
    let (events, received) = async_channel::unbounded::<AppEvent>();
    let (ports, refusal) = ports(&events, cx);
    let tray = Tray::new(APP_NAME, events.clone())
        .inspect_err(|error| tracing::error!(%error, "no tray icon"))
        .ok();

    let (controller, mut effects) = Controller::start(ports, hidden);
    // R57: repair the entry after the program was moved. Not for developer builds.
    if !cfg!(debug_assertions)
        && controller.autostart_on()
        && let Err(error) = RunKey::new().set_enabled(true)
    {
        tracing::warn!(%error, "the start-with-Windows entry could not be rewritten");
    }
    if tray.is_none() {
        effects.push(UiEffect::ShowBanner(Message::NoTray));
        effects.push(UiEffect::ShowWindow);
    }
    if let Some(code) = refusal {
        let message = Message::NoShortcutsRegistered(code);
        effects.push(UiEffect::ShowBanner(message));
        effects.push(UiEffect::ShowWindow);
    }

    let app = cx.new(|_| AppState {
        controller,
        banners: Banners::default(),
        tray,
        window: None,
        opening: false,
        ticker: None,
        switch_shown_on: false,
    });
    cx.on_window_closed({
        let app = app.clone();
        move |cx, id| {
            if app.read(cx).window.is_some_and(|w| w.window_id() == id) {
                window_closed(&app, cx);
            }
        }
    })
    .detach();
    app.update(cx, |app, cx| {
        app.sync_switch(cx);
        app.apply(effects, cx);
    });

    if let Some(event) = show_event {
        event.forward(events);
    }
    // This task holds the state for as long as the app runs.
    cx.spawn(async move |cx| {
        while let Ok(event) = received.recv().await {
            cx.update(|cx| {
                app.update(cx, |app, cx| {
                    let effects = app.controller.handle(event, Instant::now());
                    app.apply(effects, cx);
                });
            });
        }
    })
    .detach();
}

/// The real ports, and the Windows error if no combination can be registered.
fn ports(events: &Sender<AppEvent>, cx: &App) -> (Ports, Option<i32>) {
    let mut refusal = None;
    let registrar: Box<dyn HotkeyRegistrar> = match GlobalHotkeys::new() {
        Ok(registrar) => {
            hotkeys::forward_presses(events.clone());
            Box::new(registrar)
        }
        Err(code) => {
            tracing::error!(code, "no combination can be registered");
            refusal = Some(code);
            Box::new(RefusingHotkeys(code))
        }
    };
    let store = JsonStore::default_folder().map_or_else(JsonStore::unavailable, JsonStore::new);
    let ports = Ports {
        hotkeys: registrar,
        store: Box::new(store),
        launcher: Box::new(ThreadLauncher::new(events.clone())),
        files: Box::new(DiskProgramFiles::new(
            cx.background_executor().clone(),
            events.clone(),
        )),
        autostart: Box::new(RunKey::new()),
        layout: Box::new(WindowsLayout),
    };
    (ports, refusal)
}
