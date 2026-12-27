//! Which page, form or test is showing (R59, R62, R63), and the stack of banners.

use crate::{messages::Message, model::BindingId};

/// The four sidebar items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Page {
    /// The list.
    #[default]
    Shortcuts,
    /// The list of shortcuts with a problem.
    NeedsAttention,
    /// The settings.
    Settings,
    /// The guide.
    Guide,
}

impl Page {
    /// True for the two pages that list shortcuts.
    pub fn is_list(self) -> bool {
        matches!(self, Self::Shortcuts | Self::NeedsAttention)
    }
}

/// A page that takes the place of the lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    /// Adding (`None`) or editing a shortcut.
    Form(Option<BindingId>),
    /// Testing a shortcut.
    Test(BindingId),
}

/// What the controller must stop after a sidebar click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leaving {
    /// A form is open, so any recording must end.
    pub stop_recording: bool,
    /// A test was open and is over.
    pub cancel_test: bool,
}

/// The page state of one window. A new window starts on Shortcuts.
#[derive(Debug, Default)]
pub struct Navigation {
    page: Page,
    task: Option<Task>,
}

impl Navigation {
    /// Starts on the Shortcuts page with no form or test.
    pub fn new() -> Self {
        Self::default()
    }

    /// The highlighted sidebar item.
    pub fn page(&self) -> Page {
        self.page
    }

    /// The form or test to draw. `None` on Settings and Guide.
    pub fn visible_task(&self) -> Option<&Task> {
        self.task.as_ref().filter(|_| self.page.is_list())
    }

    /// A sidebar click. Keeps a form, ends a test, and says what must be stopped.
    pub fn select(&mut self, page: Page) -> Leaving {
        let leaving = Leaving {
            stop_recording: matches!(self.task, Some(Task::Form(_))),
            cancel_test: matches!(self.task, Some(Task::Test(_))),
        };
        if leaving.cancel_test {
            self.task = None;
        }
        self.page = page;
        leaving
    }

    /// Shows a form or test. It replaces a form after "Save and test".
    pub fn open(&mut self, task: Task) {
        self.task = Some(task);
    }

    /// Ends the form or test.
    pub fn close_task(&mut self) {
        self.task = None;
    }
}

/// The messages at the top of the main area, oldest first (SPEC.md 3.1).
#[derive(Debug, Default)]
pub struct Banners(Vec<Message>);

impl Banners {
    /// The most banners shown at once.
    pub const MAX: usize = 3;

    /// Adds a message unless an identical one shows. A fourth removes the oldest
    /// that can be closed.
    pub fn push(&mut self, message: Message) {
        if self.0.contains(&message) {
            return;
        }
        self.0.push(message);
        if self.0.len() > Self::MAX
            && let Some(oldest) = self.0.iter().position(Message::can_be_closed)
        {
            self.0.remove(oldest);
        }
    }

    /// Removes the banner at this place, if it can be closed.
    pub fn close(&mut self, index: usize) {
        if self.0.get(index).is_some_and(Message::can_be_closed) {
            self.0.remove(index);
        }
    }

    /// What happens when the window closes: only M26 and M29 stay.
    pub fn window_closed(&mut self) {
        self.0.retain(|message| !message.can_be_closed());
    }

    /// The banners, oldest first.
    pub fn messages(&self) -> &[Message] {
        &self.0
    }
}
