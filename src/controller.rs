//! Holds the list and the current mode, and applies the rules through the traits of
//! [`crate::ports`]. It knows nothing about the screen: its methods return
//! [`UiEffect`] values that say what the screen must do.

use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

use crate::{
    messages::{self, Message},
    model::{Binding, BindingId, BindingName, Draft, KeyCombo, ProgramPath, file_name},
    ports::{
        AppEvent, Autostart, BindingStore, CheckNumber, HotkeyRegistrar, HotkeyToken,
        KeyboardLayout, LaunchError, LaunchPurpose, LaunchRequest, Launcher, LoadOutcome,
        ProgramFiles, RegisterError, TestNumber,
    },
    rules::{ComboProblem, ComboWarning, MAX_BINDINGS, check_combo, combo_warning, same_name},
    sorting::{SortOrder, ViewOrder},
    test_session::{TestSession, TestState, Verdict},
};

/// One boxed value of each trait. `Box<dyn Trait>` holds any type with that trait.
pub struct Ports {
    /// Registers combinations.
    pub hotkeys: Box<dyn HotkeyRegistrar>,
    /// Loads and saves the list.
    pub store: Box<dyn BindingStore>,
    /// Opens programs.
    pub launcher: Box<dyn Launcher>,
    /// Looks for program files.
    pub files: Box<dyn ProgramFiles>,
    /// Start with Windows.
    pub autostart: Box<dyn Autostart>,
    /// The keyboard layout.
    pub layout: Box<dyn KeyboardLayout>,
}

/// What the screen side must do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEffect {
    /// Open the window or bring it to the front.
    ShowWindow,
    /// Add a banner.
    ShowBanner(Message),
    /// Change the tray tooltip.
    SetTooltip(String),
    /// Redraw.
    Refresh,
    /// Stop the app.
    Quit,
}

/// The keys found down at one moment while recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyScan {
    /// A key that R9 does not allow.
    NoAllowedKey,
    /// Exactly one allowed main key.
    One(KeyCombo),
    /// Two or more allowed main keys.
    Several,
}

/// The status of a shortcut (R4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Registered and the program is there.
    Active,
    /// Windows refused the combination.
    Unavailable,
    /// Registered, but the program file is not there.
    ProgramMissing,
}

/// A recording of a combination, running or ended with a result (R18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recording {
    editing: Option<BindingId>,
    active: bool,
    captured: Option<KeyCombo>,
    message: Option<Message>,
    blocks_save: bool,
    /// A key that counts for R17 arrived since the modifiers were last all up.
    key_arrived: bool,
}

impl Recording {
    /// True while keys are being listened for.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// The combination that ended the recording.
    pub fn captured(&self) -> Option<KeyCombo> {
        self.captured
    }

    /// The message to show under the combination.
    pub fn message(&self) -> Option<&Message> {
        self.message.as_ref()
    }

    /// True if the captured combination cannot be saved.
    pub fn blocks_save(&self) -> bool {
        self.blocks_save
    }
}

/// The app's decisions and state. It outlives every window.
pub struct Controller {
    ports: Ports,
    /// Stored order: oldest first (R2).
    bindings: Vec<Binding>,
    view: ViewOrder,
    /// Registered shortcuts. One that is absent here is Unavailable.
    tokens: HashMap<BindingId, HotkeyToken>,
    missing: HashSet<BindingId>,
    /// The number of the newest file check. Only its answer counts (R46).
    newest_check: u64,
    /// The number of the newest test (R39).
    newest_test: u64,
    blocked: bool,
    recording: Option<Recording>,
    test: Option<TestSession>,
    autostart_on: bool,
}

impl Controller {
    /// Loads the list, registers every combination and starts the file check.
    ///
    /// # Arguments
    /// * `ports` - the outside world.
    /// * `hidden` - true if the app was started with `--hidden`.
    ///
    /// # Returns
    /// The controller and what the screen must do first (R56).
    pub fn start(mut ports: Ports, hidden: bool) -> (Self, Vec<UiEffect>) {
        let mut effects = Vec::new();
        let mut blocked = false;
        let (bindings, sort) = match ports.store.load() {
            LoadOutcome::Loaded { bindings, sort } => (bindings, sort),
            LoadOutcome::Corrupt { kept_as } => {
                effects.push(UiEffect::ShowBanner(Message::FileCorrupt {
                    file_name: file_name(&kept_as),
                    folder: kept_as.parent().map(Into::into).unwrap_or_default(),
                }));
                (Vec::new(), SortOrder::OldestFirst)
            }
            LoadOutcome::Blocked { path } => {
                blocked = true;
                effects.push(UiEffect::ShowBanner(Message::FileBlocked { path }));
                (Vec::new(), SortOrder::OldestFirst)
            }
        };
        // Both failures open the window even with `--hidden`.
        if !hidden || !effects.is_empty() {
            effects.push(UiEffect::ShowWindow);
        }
        let view = ViewOrder::new(sort, &bindings);
        let mut controller = Self {
            ports,
            bindings,
            view,
            tokens: HashMap::new(),
            missing: HashSet::new(),
            newest_check: 0,
            newest_test: 0,
            blocked,
            recording: None,
            test: None,
            autostart_on: false,
        };
        controller.register_unavailable();
        controller.read_autostart();
        controller.check_programs();
        effects.push(controller.tooltip_effect());
        (controller, effects)
    }

    /// Takes in one event.
    pub fn handle(&mut self, event: AppEvent, now: Instant) -> Vec<UiEffect> {
        match event {
            AppEvent::HotkeyPressed(token) => self.hotkey_pressed(token, now),
            AppEvent::LaunchFinished { request, result } => self.launch_finished(request, result),
            AppEvent::ProgramsChecked { number, found } => self.programs_checked(number, found),
            AppEvent::ShowWindow => vec![UiEffect::ShowWindow],
            AppEvent::Quit => {
                for (_, token) in self.tokens.drain() {
                    release(self.ports.hotkeys.as_mut(), token);
                }
                vec![UiEffect::Quit]
            }
        }
    }

    /// Moves the test countdown on.
    pub fn tick(&mut self, now: Instant) -> Vec<UiEffect> {
        if self.test.as_mut().is_some_and(|test| test.tick(now)) {
            vec![UiEffect::Refresh]
        } else {
            Vec::new()
        }
    }

    /// Call each time the main window opens (R46, R55).
    pub fn window_opened(&mut self) -> Vec<UiEffect> {
        self.register_unavailable();
        self.read_autostart();
        self.check_programs();
        self.changed()
    }

    /// Checks and saves a new or edited shortcut (R27 to R30).
    ///
    /// # Arguments
    /// * `editing` - the shortcut being edited, or `None` for a new one.
    /// * `draft` - what the form holds.
    ///
    /// # Returns
    /// The shortcut's id and what the screen must do.
    ///
    /// # Errors
    /// The message to show in the form. Nothing has changed then.
    pub fn save(
        &mut self,
        editing: Option<BindingId>,
        draft: Draft,
    ) -> Result<(BindingId, Vec<UiEffect>), Message> {
        if self.blocked {
            return Err(Message::SaveFailed);
        }
        let old = editing.and_then(|id| self.binding(id)).cloned();
        if editing.is_some() && old.is_none() {
            return Err(Message::SaveFailed);
        }
        if old.is_none() && self.is_full() {
            return Err(Message::LimitReached);
        }
        let binding = self.check_draft(old.as_ref(), &draft)?;
        let id = binding.id();
        let combo = binding.combo();
        let same_combo = old.as_ref().is_some_and(|old| old.combo() == combo);

        // Register first, so that a refusal writes nothing.
        let new_token = if !same_combo {
            let token = self.ports.hotkeys.register(combo);
            Some(token.map_err(|error| register_message(combo, error))?)
        } else if !self.tokens.contains_key(&id) {
            // R30: try once more, and save either way.
            self.ports.hotkeys.register(combo).ok()
        } else {
            None
        };

        let mut updated = self.bindings.clone();
        match updated.iter_mut().find(|b| b.id() == id) {
            Some(place) => *place = binding.clone(),
            None => updated.push(binding.clone()),
        }
        if let Err(error) = self.ports.store.save(&updated, self.view.choice()) {
            tracing::error!(id = id.get(), code = error.code(), "saving failed");
            if let Some(token) = new_token {
                release(self.ports.hotkeys.as_mut(), token);
            }
            return Err(Message::SaveFailed);
        }

        let program_changed = old.is_none_or(|old| old.program() != binding.program());
        self.bindings = updated;
        self.view.refresh(&self.bindings);
        if let Some(token) = new_token
            && let Some(previous) = self.tokens.insert(id, token)
        {
            release(self.ports.hotkeys.as_mut(), previous);
        }
        if program_changed {
            // R61: the new program has just been checked.
            self.missing.remove(&id);
        }
        // R46: every save of a shortcut starts a new check, which outdates older ones.
        self.check_programs();
        self.recording = None;
        Ok((id, self.changed()))
    }

    /// Deletes a shortcut: writes the file, then releases the combination (R31).
    pub fn delete(&mut self, id: BindingId) -> Vec<UiEffect> {
        let mut updated = self.bindings.clone();
        updated.retain(|b| b.id() != id);
        if updated.len() == self.bindings.len() {
            return Vec::new();
        }
        if let Err(error) = self.ports.store.save(&updated, self.view.choice()) {
            tracing::error!(id = id.get(), code = error.code(), "deleting failed");
            return vec![UiEffect::ShowBanner(Message::SaveFailed)];
        }
        self.bindings = updated;
        self.view.refresh(&self.bindings);
        if let Some(token) = self.tokens.remove(&id) {
            release(self.ports.hotkeys.as_mut(), token);
        }
        self.missing.remove(&id);
        if self.test.as_ref().is_some_and(|test| test.id() == id) {
            self.test = None;
        }
        self.changed()
    }

    /// Starts listening for a combination (R18).
    pub fn start_recording(&mut self, editing: Option<BindingId>) {
        self.recording = Some(Recording {
            editing,
            active: true,
            captured: None,
            message: None,
            blocks_save: false,
            key_arrived: false,
        });
    }

    /// Takes in the keys found down while recording.
    pub fn key_scanned(&mut self, scan: KeyScan) -> Vec<UiEffect> {
        let Some(recording) = self.recording.as_mut().filter(|r| r.active) else {
            return Vec::new();
        };
        // R17: a combination pressed without Ctrl or Alt says nothing about the next
        // press of them. The other scans carry no modifiers, so they count here, and
        // the screen calls `modifiers_released` at once if neither was held.
        recording.key_arrived |= match scan {
            KeyScan::One(combo) => combo.modifiers().ctrl || combo.modifiers().alt,
            KeyScan::Several | KeyScan::NoAllowedKey => true,
        };
        let combo = match scan {
            KeyScan::One(combo) => combo,
            KeyScan::Several => return Vec::new(),
            KeyScan::NoAllowedKey => {
                recording.message = Some(Message::KeyNotAllowed);
                return vec![UiEffect::Refresh];
            }
        };
        match check_combo(combo, &self.bindings, recording.editing) {
            // R18: recording continues.
            Err(ComboProblem::NeedsCtrlOrAlt) => {
                recording.message = Some(Message::NeedsCtrlOrAlt);
            }
            Err(ComboProblem::Reserved) => {
                end_recording(recording, combo, Some(Message::Reserved(combo)), true);
            }
            Err(ComboProblem::UsedBy(name)) => {
                let message = Message::UsedBy { combo, name };
                end_recording(recording, combo, Some(message), true);
            }
            Ok(()) => {
                // The layout is read once, here (R12).
                let held = combo.modifiers();
                let typed = (held.ctrl && held.alt && combo.key().is_letter_or_digit())
                    .then(|| self.ports.layout.altgr_character(combo.key(), held.shift))
                    .flatten();
                let message = combo_warning(combo, typed).map(|warning| match warning {
                    ComboWarning::CommonInPrograms => Message::CommonInPrograms(combo),
                    ComboWarning::TypesCharacter(character) => {
                        Message::TypesCharacter { combo, character }
                    }
                });
                end_recording(recording, combo, message, false);
            }
        }
        vec![UiEffect::Refresh]
    }

    /// Call when Ctrl or Alt was held and now no modifier is (R17).
    pub fn modifiers_released(&mut self) -> Vec<UiEffect> {
        let Some(recording) = self.recording.as_mut().filter(|r| r.active) else {
            return Vec::new();
        };
        // Take the flag: it counts for this press of the modifiers only.
        if std::mem::take(&mut recording.key_arrived) {
            return Vec::new();
        }
        recording.message = Some(Message::NoKeyArrived);
        vec![UiEffect::Refresh]
    }

    /// Ends and forgets any recording.
    pub fn stop_recording(&mut self) {
        self.recording = None;
    }

    /// Starts a test of a shortcut (R33).
    pub fn start_test(&mut self, id: BindingId, now: Instant) -> Vec<UiEffect> {
        self.recording = None;
        let Some(combo) = self.binding(id).map(Binding::combo) else {
            return Vec::new();
        };
        self.newest_test += 1;
        let number = TestNumber(self.newest_test);
        let mut test = TestSession::waiting(id, number, now);
        if !self.tokens.contains_key(&id) {
            match self.ports.hotkeys.register(combo) {
                Ok(token) => {
                    self.tokens.insert(id, token);
                }
                Err(RegisterError::AlreadyInUse) => {
                    test = TestSession::failed(id, number, Message::TestCombinationInUse(combo));
                }
                Err(RegisterError::Other(code)) => {
                    let message = Message::RegisterFailed { combo, code };
                    test = TestSession::failed(id, number, message);
                }
            }
        }
        self.test = Some(test);
        self.changed()
    }

    /// Ends a test with no result (R39).
    pub fn cancel_test(&mut self) {
        self.test = None;
    }

    /// The switch was clicked (R54, R55).
    pub fn set_autostart(&mut self, enabled: bool) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        if let Err(error) = self.ports.autostart.set_enabled(enabled) {
            tracing::error!(%error, "start with Windows could not be changed");
            let message = Message::AutostartFailed(error.to_string());
            effects.push(UiEffect::ShowBanner(message));
        }
        self.read_autostart();
        effects.push(UiEffect::Refresh);
        effects
    }

    /// Call each time the Settings page is shown (R55).
    pub fn settings_opened(&mut self) -> Vec<UiEffect> {
        self.read_autostart();
        vec![UiEffect::Refresh]
    }

    /// How many shortcuts are Unavailable or have a missing program (R50, R60).
    pub fn attention_count(&self) -> usize {
        self.bindings
            .iter()
            .filter(|b| self.status(b.id()) != Status::Active)
            .count()
    }

    /// Changes the sort order and saves it (R69).
    pub fn set_sort(&mut self, choice: SortOrder) -> Vec<UiEffect> {
        if self.blocked || choice == self.view.choice() {
            return Vec::new();
        }
        self.view.set_choice(choice, &self.bindings);
        let mut effects = vec![UiEffect::Refresh];
        if let Err(error) = self.ports.store.save(&self.bindings, choice) {
            tracing::error!(code = error.code(), "the sort choice could not be saved");
            effects.push(UiEffect::ShowBanner(Message::SortNotSaved));
        }
        effects
    }

    /// The current sort choice.
    pub fn sort(&self) -> SortOrder {
        self.view.choice()
    }

    /// The shortcuts in the chosen order. Needs attention skips the Active ones.
    pub fn shown(&self) -> impl Iterator<Item = &Binding> {
        let count = self.bindings.len();
        (0..count)
            .filter_map(move |row| self.view.stored_index(row, count))
            .filter_map(|index| self.bindings.get(index))
    }

    /// The shortcuts in stored order.
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// The shortcut with this id.
    pub fn binding(&self, id: BindingId) -> Option<&Binding> {
        self.bindings.iter().find(|b| b.id() == id)
    }

    /// The status of a shortcut. Unavailable wins over a missing program (R4).
    pub fn status(&self, id: BindingId) -> Status {
        if !self.tokens.contains_key(&id) {
            Status::Unavailable
        } else if self.missing.contains(&id) {
            Status::ProgramMissing
        } else {
            Status::Active
        }
    }

    /// True if no further shortcut can be added (R3).
    pub fn is_full(&self) -> bool {
        self.bindings.len() >= MAX_BINDINGS
    }

    /// True if the file must not be touched (R45).
    pub fn is_blocked(&self) -> bool {
        self.blocked
    }

    /// The recording, if one was started and not yet forgotten.
    pub fn recording(&self) -> Option<&Recording> {
        self.recording.as_ref()
    }

    /// The test, running or finished.
    pub fn test(&self) -> Option<&TestSession> {
        self.test.as_ref()
    }

    /// What the switch shows.
    pub fn autostart_on(&self) -> bool {
        self.autostart_on
    }

    /// The name, combination and program checks of Save, in the order of R27.
    fn check_draft(&self, old: Option<&Binding>, draft: &Draft) -> Result<Binding, Message> {
        let editing = old.map(Binding::id);
        let name = BindingName::parse(&draft.name).map_err(|_| Message::NameInvalid)?;
        if let Some(other) = same_name(&name, &self.bindings, editing) {
            return Err(Message::NameTaken(other.name().clone()));
        }
        let program = match old {
            // R21: an unchanged program is not checked again.
            Some(old) if old.program().as_path() == draft.program => old.program().clone(),
            _ => ProgramPath::parse(&draft.program)
                .ok()
                .filter(|program| self.ports.files.is_file(program))
                .ok_or(Message::ProgramUnusable)?,
        };
        let combo = draft.combo;
        check_combo(combo, &self.bindings, editing).map_err(|problem| match problem {
            ComboProblem::NeedsCtrlOrAlt => Message::NeedsCtrlOrAlt,
            ComboProblem::Reserved => Message::Reserved(combo),
            ComboProblem::UsedBy(name) => Message::UsedBy { combo, name },
        })?;
        let id = editing.map_or_else(|| self.next_id(), Some);
        let id = id.ok_or(Message::LimitReached)?;
        Ok(Binding::new(id, name, combo, program))
    }

    /// The highest id plus 1. If a hand-edited file used the largest id allowed,
    /// the first free one, so that the file stays valid.
    fn next_id(&self) -> Option<BindingId> {
        let highest = self.bindings.iter().map(|b| b.id().get()).max();
        BindingId::new(highest.unwrap_or(0) + 1).or_else(|| {
            (1..=BindingId::MAX)
                .filter_map(BindingId::new)
                .find(|&id| self.binding(id).is_none())
        })
    }

    /// Registers, in stored order, each shortcut that is not registered (R46).
    fn register_unavailable(&mut self) {
        for binding in &self.bindings {
            if self.tokens.contains_key(&binding.id()) {
                continue;
            }
            match self.ports.hotkeys.register(binding.combo()) {
                Ok(token) => {
                    self.tokens.insert(binding.id(), token);
                }
                Err(error) => {
                    tracing::warn!(id = binding.id().get(), %error, "registering failed");
                }
            }
        }
    }

    /// Asks whether the program files are there.
    fn check_programs(&mut self) {
        if self.bindings.is_empty() {
            return;
        }
        let programs = self
            .bindings
            .iter()
            .map(|b| (b.id(), b.program().clone()))
            .collect();
        self.newest_check += 1;
        let number = CheckNumber(self.newest_check);
        self.ports.files.check_all(number, programs);
    }

    /// Takes in the answer of a file check. Only the newest check counts (R46).
    fn programs_checked(
        &mut self,
        number: CheckNumber,
        found: Vec<(BindingId, bool)>,
    ) -> Vec<UiEffect> {
        if number.0 != self.newest_check {
            return Vec::new();
        }
        for (id, present) in found {
            if present {
                self.missing.remove(&id);
            } else if self.binding(id).is_some() {
                self.missing.insert(id);
            }
        }
        self.changed()
    }

    fn read_autostart(&mut self) {
        self.autostart_on = self.ports.autostart.is_enabled().unwrap_or_else(|error| {
            tracing::warn!(%error, "start with Windows could not be read");
            false
        });
    }

    fn tooltip_effect(&self) -> UiEffect {
        UiEffect::SetTooltip(messages::tooltip(self.attention_count()))
    }

    /// The effects after anything that may change the list or a status.
    fn changed(&self) -> Vec<UiEffect> {
        vec![UiEffect::Refresh, self.tooltip_effect()]
    }

    fn hotkey_pressed(&mut self, token: HotkeyToken, now: Instant) -> Vec<UiEffect> {
        let found = self
            .bindings
            .iter()
            .find(|b| self.tokens.get(&b.id()) == Some(&token));
        let Some(binding) = found else {
            tracing::warn!("a keypress matched no shortcut");
            return Vec::new();
        };
        let (id, combo) = (binding.id(), binding.combo());
        let mut request = LaunchRequest {
            name: binding.name().clone(),
            program: binding.program().clone(),
            purpose: LaunchPurpose::Normal,
        };
        // R19: while recording, the keypress counts as the captured combination.
        if self.recording.as_ref().is_some_and(Recording::is_active) {
            return self.key_scanned(KeyScan::One(combo));
        }
        if let Some(test) = self.test.as_mut()
            && !matches!(test.state(), TestState::Finished { .. })
        {
            // R38: other shortcuts do nothing during a test.
            if test.id() != id {
                return Vec::new();
            }
            request.purpose = LaunchPurpose::Test(test.number());
            if test.keypress(request.clone(), now) {
                self.ports.launcher.launch(request);
            }
            return vec![UiEffect::Refresh];
        }
        self.ports.launcher.launch(request);
        Vec::new()
    }

    fn launch_finished(
        &mut self,
        request: LaunchRequest,
        result: Result<(), LaunchError>,
    ) -> Vec<UiEffect> {
        let failure = result.err();
        if let Some(error) = &failure {
            // Only the error code is logged, never the name or path.
            tracing::warn!(code = error.code(), "a program could not be opened");
        }
        let message = failure
            .as_ref()
            .and_then(|error| launch_message(&request, error));
        // R39: only the test that asked for this launch is finished by it.
        let tested = self.test.as_mut().filter(|test| {
            matches!(test.state(), TestState::Opening { .. })
                && request.purpose == LaunchPurpose::Test(test.number())
        });
        if let Some(test) = tested {
            match (failure, message) {
                (None, _) => {
                    let file = request.program.file_name();
                    test.finish(Verdict::Works, Message::Opened(file));
                }
                (Some(_), Some(cause)) => {
                    let message = Message::KeypressButNotOpened(Box::new(cause));
                    test.finish(Verdict::DoesNotWork, message);
                }
                (Some(_), None) => {
                    test.finish(Verdict::NotFinished, Message::PromptDeclined);
                }
            }
            return vec![UiEffect::Refresh];
        }
        // R24: outside a test, a failure opens the window with a banner.
        match message {
            Some(message) => vec![UiEffect::ShowWindow, UiEffect::ShowBanner(message)],
            None => Vec::new(),
        }
    }
}

fn end_recording(
    recording: &mut Recording,
    combo: KeyCombo,
    message: Option<Message>,
    blocks_save: bool,
) {
    recording.active = false;
    recording.captured = Some(combo);
    recording.message = message;
    recording.blocks_save = blocks_save;
}

/// Releases a combination. A failure is only logged (SPEC.md 5.2).
fn release(hotkeys: &mut dyn HotkeyRegistrar, token: HotkeyToken) {
    if let Err(error) = hotkeys.unregister(token) {
        tracing::warn!(%error, "releasing a combination failed");
    }
}

fn register_message(combo: KeyCombo, error: RegisterError) -> Message {
    match error {
        RegisterError::AlreadyInUse => Message::InUseElsewhere(combo),
        RegisterError::Other(code) => Message::RegisterFailed { combo, code },
    }
}

/// The message for a failed launch. `None` for a declined prompt.
fn launch_message(request: &LaunchRequest, error: &LaunchError) -> Option<Message> {
    let name = request.name.clone();
    let path = request.program.as_path().to_path_buf();
    Some(match error {
        LaunchError::NotFound => Message::ProgramNotFound { name, path },
        LaunchError::AccessDenied => Message::AccessDenied { name, path },
        LaunchError::Other(code) => Message::OpenFailed {
            name,
            code: *code,
            path,
        },
        LaunchError::LinkTargetMissing(target) => Message::LinkTargetMissing {
            name,
            file_name: request.program.file_name(),
            target: target.clone(),
        },
        LaunchError::Declined => return None,
    })
}
