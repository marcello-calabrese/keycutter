//! Fakes for the traits in `ports.rs`. They share one `World`, which records every
//! call in order, so a test can check what happened, in which order, and what did not.

use std::{
    cell::{Ref, RefCell, RefMut},
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
    time::Instant,
};

use keycutter::{
    controller::{Controller, Ports, UiEffect},
    messages::Message,
    model::{Binding, BindingId, BindingName, Draft, KeyCombo, MainKey, Modifiers, ProgramPath},
    ports::{
        AppEvent, Autostart, AutostartError, BindingStore, CheckNumber, HotkeyRegistrar,
        HotkeyToken, KeyboardLayout, LaunchRequest, Launcher, LoadOutcome, ProgramFiles,
        RegisterError, StoreError,
    },
    sorting::SortOrder,
};

pub const NOTEPAD: &str = r"C:\Windows\notepad.exe";
pub const FIREFOX: &str = r"C:\Users\Public\Desktop\Firefox.lnk";
pub const DRAW: &str = r"C:\Apps\draw.exe";

/// One call from the controller to the outside world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Register(String),
    Unregister(String),
    /// The names in stored order, and the sort choice.
    Save(Vec<String>, SortOrder),
    Launch(String),
    IsFile(PathBuf),
    CheckAll(Vec<u32>),
    SetAutostart(bool),
}

/// What the fakes do and what they saw.
#[derive(Default)]
pub struct World {
    pub calls: Vec<Call>,
    pub refused: HashMap<String, RegisterError>,
    pub registered: HashMap<u32, String>,
    pub next_token: u32,
    pub unregister_fails: bool,
    pub save_fails: bool,
    /// What the last successful save wrote: "the file".
    pub file: Option<(Vec<Binding>, SortOrder)>,
    pub launches: Vec<LaunchRequest>,
    pub absent: HashSet<PathBuf>,
    pub autostart_on: bool,
    pub autostart_refusal: Option<String>,
    pub typed: HashMap<(MainKey, bool), char>,
    pub layout_reads: usize,
    /// The number of the newest file check.
    pub check: u64,
}

type Shared = Rc<RefCell<World>>;

struct FakeHotkeys(Shared);

impl HotkeyRegistrar for FakeHotkeys {
    fn register(&mut self, combo: KeyCombo) -> Result<HotkeyToken, RegisterError> {
        let mut world = self.0.borrow_mut();
        let text = combo.to_string();
        world.calls.push(Call::Register(text.clone()));
        if let Some(error) = world.refused.get(&text) {
            return Err(*error);
        }
        // Like Windows: a combination that is held cannot be registered again.
        if world.registered.values().any(|held| *held == text) {
            return Err(RegisterError::AlreadyInUse);
        }
        world.next_token += 1;
        let token = world.next_token;
        world.registered.insert(token, text);
        Ok(HotkeyToken(token))
    }

    fn unregister(&mut self, token: HotkeyToken) -> Result<(), RegisterError> {
        let mut world = self.0.borrow_mut();
        let text = world.registered.get(&token.0).cloned();
        let text = text.expect("only a registered token is released");
        world.calls.push(Call::Unregister(text));
        if world.unregister_fails {
            return Err(RegisterError::Other(1419));
        }
        world.registered.remove(&token.0);
        Ok(())
    }
}

struct FakeStore(Shared, Option<LoadOutcome>);

impl BindingStore for FakeStore {
    fn load(&mut self) -> LoadOutcome {
        self.1.take().expect("the file is loaded once")
    }

    fn save(&mut self, bindings: &[Binding], sort: SortOrder) -> Result<(), StoreError> {
        let mut world = self.0.borrow_mut();
        let names = bindings.iter().map(|b| b.name().to_string()).collect();
        world.calls.push(Call::Save(names, sort));
        if world.save_fails {
            return Err(StoreError::Io(std::io::Error::from_raw_os_error(112)));
        }
        world.file = Some((bindings.to_vec(), sort));
        Ok(())
    }
}

struct FakeLauncher(Shared);

impl Launcher for FakeLauncher {
    fn launch(&self, request: LaunchRequest) {
        let mut world = self.0.borrow_mut();
        world.calls.push(Call::Launch(request.name.to_string()));
        world.launches.push(request);
    }
}

struct FakeFiles(Shared);

impl ProgramFiles for FakeFiles {
    fn is_file(&self, program: &ProgramPath) -> bool {
        let mut world = self.0.borrow_mut();
        let path = program.as_path().to_path_buf();
        let present = !world.absent.contains(&path);
        world.calls.push(Call::IsFile(path));
        present
    }

    fn check_all(&self, number: CheckNumber, programs: Vec<(BindingId, ProgramPath)>) {
        let ids = programs.iter().map(|(id, _)| id.get()).collect();
        let mut world = self.0.borrow_mut();
        world.check = number.0;
        world.calls.push(Call::CheckAll(ids));
    }
}

struct FakeAutostart(Shared);

impl Autostart for FakeAutostart {
    fn is_enabled(&self) -> Result<bool, AutostartError> {
        Ok(self.0.borrow().autostart_on)
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), AutostartError> {
        let mut world = self.0.borrow_mut();
        world.calls.push(Call::SetAutostart(enabled));
        if let Some(reason) = &world.autostart_refusal {
            return Err(AutostartError::new(reason.clone()));
        }
        world.autostart_on = enabled;
        Ok(())
    }
}

struct FakeLayout(Shared);

impl KeyboardLayout for FakeLayout {
    fn altgr_character(&self, key: MainKey, shift: bool) -> Option<char> {
        let mut world = self.0.borrow_mut();
        world.layout_reads += 1;
        world.typed.get(&(key, shift)).copied()
    }
}

/// A controller with its fakes.
pub struct App {
    pub controller: Controller,
    pub first_effects: Vec<UiEffect>,
    world: Shared,
}

impl App {
    /// Starts without `--hidden` on a list that loads, and forgets the start's calls.
    pub fn with(bindings: Vec<Binding>) -> Self {
        Self::with_sort(bindings, SortOrder::OldestFirst)
    }

    pub fn with_sort(bindings: Vec<Binding>, sort: SortOrder) -> Self {
        let outcome = LoadOutcome::Loaded { bindings, sort };
        let app = Self::start(outcome, false, World::default());
        app.forget_calls();
        app
    }

    pub fn start(outcome: LoadOutcome, hidden: bool, world: World) -> Self {
        let world = Rc::new(RefCell::new(world));
        let ports = Ports {
            hotkeys: Box::new(FakeHotkeys(world.clone())),
            store: Box::new(FakeStore(world.clone(), Some(outcome))),
            launcher: Box::new(FakeLauncher(world.clone())),
            files: Box::new(FakeFiles(world.clone())),
            autostart: Box::new(FakeAutostart(world.clone())),
            layout: Box::new(FakeLayout(world.clone())),
        };
        let (controller, first_effects) = Controller::start(ports, hidden);
        Self {
            controller,
            first_effects,
            world,
        }
    }

    pub fn world(&self) -> Ref<'_, World> {
        self.world.borrow()
    }

    pub fn world_mut(&self) -> RefMut<'_, World> {
        self.world.borrow_mut()
    }

    pub fn calls(&self) -> Vec<Call> {
        self.world().calls.clone()
    }

    pub fn forget_calls(&self) {
        self.world_mut().calls.clear();
    }

    pub fn refuse(&self, keys: &str, error: RegisterError) {
        self.world_mut().refused.insert(keys.to_owned(), error);
    }

    pub fn add(&mut self, name: &str, keys: &str, program: &str) -> Result<u32, Message> {
        let saved = self.controller.save(None, draft(name, keys, program));
        saved.map(|(id, _)| id.get())
    }

    pub fn edit(&mut self, id: u32, name: &str, keys: &str, program: &str) -> Result<u32, Message> {
        let draft = draft(name, keys, program);
        let saved = self.controller.save(Some(self::id(id)), draft);
        saved.map(|(id, _)| id.get())
    }

    /// Sends the event Windows would send, if the combination is registered.
    pub fn press(&mut self, keys: &str, now: Instant) -> Vec<UiEffect> {
        let token = self.token(keys).expect("the combination is registered");
        self.controller
            .handle(AppEvent::HotkeyPressed(HotkeyToken(token)), now)
    }

    pub fn token(&self, keys: &str) -> Option<u32> {
        let world = self.world();
        let mut held = world.registered.iter();
        held.find(|(_, text)| *text == keys)
            .map(|(&token, _)| token)
    }

    pub fn programs_checked(&mut self, found: &[(u32, bool)]) -> Vec<UiEffect> {
        // Answers the newest check.
        let newest = self.world().check;
        self.programs_checked_as(newest, found)
    }

    /// Answers the check with this number, which may be an old one.
    pub fn programs_checked_as(&mut self, number: u64, found: &[(u32, bool)]) -> Vec<UiEffect> {
        let found = found.iter().map(|&(n, there)| (id(n), there)).collect();
        let number = CheckNumber(number);
        self.controller
            .handle(AppEvent::ProgramsChecked { number, found }, Instant::now())
    }

    pub fn shown(&self) -> Vec<String> {
        let shown = self.controller.shown();
        shown.map(|b| b.name().to_string()).collect()
    }

    pub fn stored(&self) -> Vec<String> {
        let stored = self.controller.bindings().iter();
        stored.map(|b| b.name().to_string()).collect()
    }
}

pub fn id(number: u32) -> BindingId {
    BindingId::new(number).expect("a valid id")
}

pub fn name(text: &str) -> BindingName {
    BindingName::parse(text).expect("a valid name")
}

pub fn combo(text: &str) -> KeyCombo {
    text.parse().expect("a valid combination")
}

/// A combination held with the Windows key, which text cannot express.
pub fn win_combo(ctrl: bool, alt: bool, shift: bool, key: MainKey) -> KeyCombo {
    let win = true;
    KeyCombo::new(
        Modifiers {
            ctrl,
            alt,
            shift,
            win,
        },
        key,
    )
}

pub fn program(path: &str) -> ProgramPath {
    ProgramPath::parse(Path::new(path)).expect("a valid program")
}

pub fn binding(number: u32, text: &str, keys: &str, path: &str) -> Binding {
    Binding::new(id(number), name(text), combo(keys), program(path))
}

pub fn draft(name: &str, keys: &str, program: &str) -> Draft {
    Draft {
        name: name.to_owned(),
        combo: combo(keys),
        program: program.into(),
    }
}

/// Notes, Browser and Drawing, as in the drawing of SPEC.md 3.1.
pub fn three() -> Vec<Binding> {
    vec![
        binding(1, "Notes", "Ctrl+Alt+N", NOTEPAD),
        binding(2, "Browser", "Ctrl+Alt+B", FIREFOX),
        binding(3, "Drawing", "Ctrl+Alt+D", DRAW),
    ]
}

/// A different valid combination for each number below 104.
pub fn nth_keys(number: usize) -> String {
    let modifiers = ["Ctrl+Alt+", "Ctrl+Alt+Shift+", "Ctrl+Shift+", "Alt+Shift+"];
    format!(
        "{}{}",
        modifiers[number / 26],
        MainKey::ALL[number % 26].name()
    )
}

/// This many shortcuts, named so that the alphabet and the age disagree.
pub fn many(count: usize) -> Vec<Binding> {
    let numbers = (0..count).zip(1..);
    numbers
        .map(|(index, id)| {
            let name = format!("Item {:03}", (index * 37) % 101);
            binding(id, &name, &nth_keys(index), NOTEPAD)
        })
        .collect()
}

pub fn banners(effects: &[UiEffect]) -> Vec<Message> {
    let found = effects.iter().filter_map(|effect| match effect {
        UiEffect::ShowBanner(message) => Some(message.clone()),
        UiEffect::ShowWindow | UiEffect::SetTooltip(_) | UiEffect::Refresh | UiEffect::Quit => None,
    });
    found.collect()
}

pub fn tooltips(effects: &[UiEffect]) -> Vec<String> {
    let found = effects.iter().filter_map(|effect| match effect {
        UiEffect::SetTooltip(text) => Some(text.clone()),
        UiEffect::ShowWindow | UiEffect::ShowBanner(_) | UiEffect::Refresh | UiEffect::Quit => None,
    });
    found.collect()
}
