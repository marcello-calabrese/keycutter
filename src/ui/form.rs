//! The form for adding or editing a shortcut (SPEC.md 3.2).

use std::path::PathBuf;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window,
    component::input::{Input, InputEvent, InputState},
    component::scroll::ScrollableElement as _,
    div, px,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::{
    messages::{
        ADD_SHORTCUT, BROWSE, CANCEL, COMBINATION, EDIT_SHORTCUT, Message, NAME, NONE, PRESS_KEYS,
        PROGRAM, RECORD, SAVE, SAVE_AND_TEST, STOP, Severity,
    },
    model::{BindingId, Draft, KeyCombo},
    navigation::Task,
    platform::{
        keys,
        picker::{self, Picked},
    },
    ui::{
        main_window::MainView,
        shortcuts_page::heading,
        theme::{BUTTON, COMBO, FORM_ERROR, MONO_FONT, MUTED, TEXT, WARNING},
        widgets::{ButtonSpec, FocusKey, cut_text, keyboard_focus, outline},
    },
};

/// What the form holds. It is lost when the window closes (R47).
pub(crate) struct Form {
    pub(crate) editing: Option<BindingId>,
    name: Entity<InputState>,
    combo: Option<KeyCombo>,
    combo_message: Option<Message>,
    combo_blocked: bool,
    program: Option<PathBuf>,
    name_message: Option<Message>,
    program_message: Option<Message>,
    save_message: Option<Message>,
    /// The file window is open.
    picking: bool,
    _name_changes: Subscription,
}

impl Form {
    /// True while the file window is opening or open.
    pub(crate) fn is_picking(&self) -> bool {
        self.picking
    }

    /// Puts a message of Save under the field it is about.
    fn place(&mut self, message: Message) {
        let field = match &message {
            Message::NameInvalid | Message::NameTaken(_) => &mut self.name_message,
            Message::ProgramUnusable => &mut self.program_message,
            Message::NeedsCtrlOrAlt
            | Message::Reserved(_)
            | Message::UsedBy { .. }
            | Message::InUseElsewhere(_)
            | Message::RegisterFailed { .. } => &mut self.combo_message,
            _ => &mut self.save_message,
        };
        *field = Some(message);
    }
}

/// A message under a field: amber warnings, soft red errors, with the word first.
fn note(message: Option<&Message>) -> Option<gpui_kit::Div> {
    message.map(|message| {
        let colour = match message.severity() {
            Severity::Warning => WARNING,
            Severity::Error => FORM_ERROR,
        };
        div()
            .text_color(colour.color())
            .child(format!("{} {message}", message.prefix()))
    })
}

/// The window's Win32 handle, or 0 if it has none.
fn native_handle(window: &Window) -> isize {
    // `Window` has its own `window_handle`, so the trait's is named in full.
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
        _ => 0,
    }
}

impl MainView {
    /// Opens the form, empty or with a saved shortcut (R26).
    pub(crate) fn open_form(
        &mut self,
        editing: Option<BindingId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop_recording(cx);
        let saved = editing
            .and_then(|id| self.controller(cx).binding(id))
            .cloned();
        let text = saved.as_ref().map(|b| b.name().to_string());
        let name = cx.new(|cx| {
            let state = InputState::new(window, cx);
            match text {
                Some(text) => state.default_value(text),
                None => state,
            }
        });
        let changes = cx.subscribe(&name, |view, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(form) = &mut view.form
            {
                form.name_message = None;
                cx.notify();
            }
        });
        name.update(cx, |state, cx| state.focus(window, cx));
        self.form_scroll.set_offset(Default::default());
        self.form = Some(Form {
            editing,
            name,
            combo: saved.as_ref().map(|b| b.combo()),
            combo_message: None,
            combo_blocked: false,
            program: saved.map(|b| b.program().as_path().to_path_buf()),
            name_message: None,
            program_message: None,
            save_message: None,
            picking: false,
            _name_changes: changes,
        });
        self.nav.open(Task::Form(editing));
        cx.notify();
    }

    /// Moves a captured combination from the controller into the form. It is taken
    /// only once, so that it cannot later replace a message of Save.
    pub(crate) fn take_recording(&mut self, cx: &mut App) {
        let app = self.app.clone();
        let Some(form) = &mut self.form else {
            return;
        };
        app.update(cx, |app, _| {
            let Some(recording) = app.controller.recording() else {
                return;
            };
            let Some(combo) = recording.captured() else {
                return;
            };
            form.combo = Some(combo);
            form.combo_message = recording.message().cloned();
            form.combo_blocked = recording.blocks_save();
            app.controller.stop_recording();
        });
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &mut self.form else {
            return;
        };
        form.picking = true;
        // M36 stays until Browse is pressed again.
        form.program_message
            .take_if(|message| *message == Message::FileWindowFailed);
        let chosen = picker::choose_program(native_handle(window));
        cx.spawn_in(window, async move |view, cx| {
            // An error means the file window's thread ended without an answer.
            let choice = chosen.recv().await.unwrap_or_else(|_| {
                tracing::error!("the file window gave no answer");
                Picked::Failed
            });
            let _ = view.update_in(cx, |view, window, cx| {
                // R18: an Esc that closed the file window must do nothing more.
                view.swallow_escape = keys::escape_is_down();
                if let Some(form) = &mut view.form {
                    form.picking = false;
                    match choice {
                        Picked::Chosen(path) => {
                            form.program = Some(path);
                            form.program_message = None;
                        }
                        Picked::Cancelled => {}
                        Picked::Failed => {
                            form.program_message = Some(Message::FileWindowFailed);
                        }
                    }
                    // The focus must be inside the window for Esc's release to arrive.
                    view.focus_on(FocusKey::Browse, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn save(&mut self, then_test: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &mut self.form else {
            return;
        };
        let (Some(combo), Some(program)) = (form.combo, form.program.clone()) else {
            return;
        };
        let draft = Draft {
            name: form.name.read(cx).value().to_string(),
            combo,
            program,
        };
        let editing = form.editing;
        form.name_message = None;
        // M36 is about Browse, which Save does not touch.
        form.program_message
            .take_if(|message| *message != Message::FileWindowFailed);
        form.save_message = None;
        let saved = self.app.update(cx, |app, cx| {
            app.controller.save(editing, draft).map(|(id, effects)| {
                app.apply(effects, cx);
                id
            })
        });
        match saved {
            Ok(id) => {
                self.reveal = Some(id);
                if then_test {
                    self.start_test(id, window, cx);
                } else {
                    self.close_task(window, cx);
                }
            }
            Err(message) => {
                if let Some(form) = &mut self.form {
                    form.place(message);
                }
                cx.notify();
            }
        }
    }

    pub(crate) fn form_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let recording = self.controller(cx).recording().filter(|r| r.is_active());
        let is_recording = recording.is_some();
        let recording_message = recording.and_then(|r| r.message().cloned());
        let Some(form) = &self.form else {
            return div().into_any_element();
        };
        let title = if form.editing.is_some() {
            EDIT_SHORTCUT
        } else {
            ADD_SHORTCUT
        };
        let idle = !is_recording && !form.picking;
        let can_save = idle
            && !form.name.read(cx).value().is_empty()
            && form.combo.is_some()
            && form.program.is_some()
            && !form.combo_blocked;

        let name_handle = form.name.focus_handle(cx);
        let name = outline(
            keyboard_focus(&name_handle, window),
            Input::new(&form.name)
                .aria_label(NAME)
                .bg(BUTTON.color())
                .disabled(!idle),
        );
        let (combo_text, combo_colour) = match form.combo {
            _ if is_recording => (PRESS_KEYS.to_owned(), TEXT),
            Some(combo) => (combo.to_string(), COMBO),
            None => (NONE.to_owned(), MUTED),
        };
        let program_text = form
            .program
            .as_ref()
            .map_or_else(|| NONE.to_owned(), |path| path.display().to_string());
        let program_colour = if form.program.is_some() { TEXT } else { MUTED };

        // While recording, only the recording's own message shows.
        let combo_note = note(if is_recording {
            recording_message.as_ref()
        } else {
            form.combo_message.as_ref()
        });
        let name_note = note(form.name_message.as_ref());
        let program_note = note(form.program_message.as_ref());
        let save_note = note(form.save_message.as_ref());
        let picking = form.picking;

        let record_label = if is_recording { STOP } else { RECORD };
        let record = self.view_button(
            ButtonSpec::new(FocusKey::Record, record_label).enabled(!picking),
            window,
            cx,
            |view, window, cx| {
                if view.is_recording(cx) {
                    view.stop_recording(cx);
                } else {
                    view.start_recording(window, cx);
                }
            },
        );
        let browse = self.view_button(
            ButtonSpec::new(FocusKey::Browse, BROWSE).enabled(idle),
            window,
            cx,
            Self::browse,
        );
        let cancel = self.view_button(
            ButtonSpec::new(FocusKey::FormCancel, CANCEL).enabled(!picking),
            window,
            cx,
            Self::close_task,
        );
        let save_and_test = self.view_button(
            ButtonSpec::new(FocusKey::SaveAndTest, SAVE_AND_TEST).enabled(can_save),
            window,
            cx,
            |view, window, cx| view.save(true, window, cx),
        );
        let save = self.view_button(
            ButtonSpec::new(FocusKey::Save, SAVE).enabled(can_save),
            window,
            cx,
            |view, window, cx| view.save(false, window, cx),
        );

        let field = |text: String, id: &'static str| {
            div()
                .flex_1()
                .min_w_0()
                .px(px(10.))
                .py(px(5.))
                .rounded(px(6.))
                .border_1()
                .border_color(MUTED.color())
                .bg(BUTTON.color())
                .child(cut_text(id, text.clone(), text))
        };
        let row = |label: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().w(px(100.)).flex_shrink_0().child(label))
        };
        let under = |note: Option<gpui_kit::Div>| note.map(|note| note.pl(px(108.)));

        // The padding is on the content, not on the scrolling element: the library
        // counts the scrollbar's own layer plus that padding as content to scroll to.
        let content = div()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(div().flex().child(heading(title)))
            .child(row(NAME).child(div().flex_1().child(name.w_full())))
            .children(under(name_note))
            .child(
                row(COMBINATION)
                    .child(
                        field(combo_text, "combination")
                            .font_family(MONO_FONT)
                            .text_color(combo_colour.color()),
                    )
                    .child(record),
            )
            .children(under(combo_note))
            .child(
                row(PROGRAM)
                    .child(field(program_text, "program").text_color(program_colour.color()))
                    .child(browse),
            )
            .children(under(program_note))
            .children(save_note)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(cancel)
                    .child(save_and_test)
                    .child(save),
            );
        div()
            .id("form")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.form_scroll)
            .child(content)
            .vertical_scrollbar(&self.form_scroll)
            .into_any_element()
    }
}
