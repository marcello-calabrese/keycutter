//! The order in which shortcuts are shown (R68). The stored list never changes.

use std::cmp::Ordering;

use crate::model::Binding;

/// The choices of the sort dropdown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SortOrder {
    /// The stored order, which is the order of creation.
    #[default]
    OldestFirst,
    /// The stored order, reversed.
    NewestFirst,
    /// By name, with upper and lower case counted as the same.
    NameAToZ,
}

impl SortOrder {
    /// The choices in the order the dropdown lists them.
    pub const ALL: [SortOrder; 3] = [Self::OldestFirst, Self::NewestFirst, Self::NameAToZ];
}

/// Compares two names character by character in lower case, without creating text.
pub fn compare_names(a: &str, b: &str) -> Ordering {
    // `flat_map` is needed because one character can become several in lower case.
    a.chars()
        .flat_map(char::to_lowercase)
        .cmp(b.chars().flat_map(char::to_lowercase))
}

/// The chosen order, with the positions worked out for `Name A to Z`.
#[derive(Debug, Default)]
pub struct ViewOrder {
    choice: SortOrder,
    /// Positions in the stored list, in name order. Empty for the other choices.
    by_name: Vec<usize>,
}

impl ViewOrder {
    /// Starts with a choice and the stored list.
    pub fn new(choice: SortOrder, bindings: &[Binding]) -> Self {
        let mut view = Self {
            choice,
            by_name: Vec::new(),
        };
        view.refresh(bindings);
        view
    }

    /// The current choice.
    pub fn choice(&self) -> SortOrder {
        self.choice
    }

    /// Changes the choice and works out the positions again.
    pub fn set_choice(&mut self, choice: SortOrder, bindings: &[Binding]) {
        self.choice = choice;
        self.refresh(bindings);
    }

    /// Call after every add, edit or delete.
    pub fn refresh(&mut self, bindings: &[Binding]) {
        // `clear` keeps the memory, so the same buffer is used again.
        self.by_name.clear();
        if self.choice != SortOrder::NameAToZ {
            return;
        }
        self.by_name.extend(0..bindings.len());
        // Equal names fall back to the position, so the older shortcut comes first.
        self.by_name.sort_unstable_by(|&a, &b| {
            compare_names(bindings[a].name().as_str(), bindings[b].name().as_str()).then(a.cmp(&b))
        });
    }

    /// The place in the stored list of the shortcut shown on this row.
    ///
    /// # Arguments
    /// * `row` - the row on screen, counted from 0.
    /// * `count` - the number of stored shortcuts.
    ///
    /// # Returns
    /// The position, counted from 0, or `None` for a row past the end.
    pub fn stored_index(&self, row: usize, count: usize) -> Option<usize> {
        if row >= count {
            return None;
        }
        match self.choice {
            SortOrder::OldestFirst => Some(row),
            SortOrder::NewestFirst => Some(count - 1 - row),
            SortOrder::NameAToZ => self.by_name.get(row).copied(),
        }
    }
}
