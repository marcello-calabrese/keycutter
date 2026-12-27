//! The states and timing of a test (R33 to R39). Time is passed in, never read here.

use std::time::{Duration, Instant};

use crate::{
    messages::Message,
    model::BindingId,
    ports::{LaunchRequest, TestNumber},
};

/// How long a test waits for the keypress.
pub const TEST_LENGTH: Duration = Duration::from_secs(15);

/// The very large line of a finished test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// `Works`.
    Works,
    /// `Does not work`.
    DoesNotWork,
    /// `Not finished`.
    NotFinished,
}

/// Where a test is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestState {
    /// Waiting for the keypress until this moment.
    Waiting {
        /// The first moment that is too late.
        deadline: Instant,
    },
    /// The keypress arrived and the program is being opened.
    Opening {
        /// What was asked of the launcher.
        request: LaunchRequest,
    },
    /// Over.
    Finished {
        /// The very large line.
        verdict: Verdict,
        /// The text under it.
        message: Message,
    },
}

/// One running or finished test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestSession {
    id: BindingId,
    number: TestNumber,
    state: TestState,
}

impl TestSession {
    /// Starts waiting for the keypress.
    pub fn waiting(id: BindingId, number: TestNumber, now: Instant) -> Self {
        Self {
            id,
            number,
            state: TestState::Waiting {
                deadline: now + TEST_LENGTH,
            },
        }
    }

    /// A test that is over before it began (M19 or M11).
    pub fn failed(id: BindingId, number: TestNumber, message: Message) -> Self {
        Self {
            id,
            number,
            state: TestState::Finished {
                verdict: Verdict::DoesNotWork,
                message,
            },
        }
    }

    /// The shortcut being tested.
    pub fn id(&self) -> BindingId {
        self.id
    }

    /// Which test this is (R39).
    pub fn number(&self) -> TestNumber {
        self.number
    }

    /// Where the test is.
    pub fn state(&self) -> &TestState {
        &self.state
    }

    /// Finishes with a verdict.
    pub fn finish(&mut self, verdict: Verdict, message: Message) {
        self.state = TestState::Finished { verdict, message };
    }

    /// The tested combination arrived. Returns true if the program must be opened.
    ///
    /// # Arguments
    /// * `request` - what to open.
    /// * `now` - when the keypress arrived.
    pub fn keypress(&mut self, request: LaunchRequest, now: Instant) -> bool {
        let TestState::Waiting { deadline } = self.state else {
            return false;
        };
        if now >= deadline {
            self.finish(Verdict::DoesNotWork, Message::NoKeypress);
            return false;
        }
        self.state = TestState::Opening { request };
        true
    }

    /// Ends the wait if the time is up. Returns true if the test was waiting.
    pub fn tick(&mut self, now: Instant) -> bool {
        let TestState::Waiting { deadline } = self.state else {
            return false;
        };
        if now >= deadline {
            self.finish(Verdict::DoesNotWork, Message::NoKeypress);
        }
        true
    }

    /// The number on screen while waiting, from 15 down to 1.
    pub fn seconds_left(&self, now: Instant) -> Option<u64> {
        let TestState::Waiting { deadline } = self.state else {
            return None;
        };
        let left = deadline.saturating_duration_since(now);
        // Rounded up: 14.2 seconds left shows as 15.
        let seconds = left.as_secs() + u64::from(left.subsec_nanos() > 0);
        Some(seconds.max(1))
    }
}
