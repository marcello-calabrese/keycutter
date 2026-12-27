//! The messages of 5.1, the guide of 3.9 and the labels, compared with SPEC.md itself,
//! so that neither can change without the other.

use std::path::PathBuf;

use keycutter::{
    guide::{GuideBlock, topics},
    messages::{self, Message},
    sorting::SortOrder,
};

use crate::support::{combo, name};

const SPEC: &str = include_str!("../../SPEC.md");

/// The part of the specification between two headings.
fn section(from: &str, to: &str) -> &'static str {
    let (_, rest) = SPEC.split_once(from).expect("the start of the section");
    let (part, _) = rest.split_once(to).expect("the end of the section");
    part
}

/// The text of a message, with its `{...}` parts filled in.
fn spec_message(number: usize, parts: &[(&str, &str)]) -> String {
    let table = section("### 5.1 Messages", "### 5.2 Edge cases");
    let start = format!("| M{number} | ");
    let line = table.lines().find_map(|line| line.strip_prefix(&start));
    let line = line.and_then(|line| line.strip_suffix(" |"));
    let mut text = line.expect("a row in the table").to_owned();
    for (part, value) in parts {
        assert!(text.contains(part), "M{number} has no {part}");
        text = text.replace(part, value);
    }
    assert!(!text.contains('{'), "M{number} is not filled in: {text}");
    text
}

/// A message by its number, and what fills its `{...}` parts.
type Sample = (Message, Vec<(&'static str, &'static str)>);

fn first_samples() -> Vec<Sample> {
    let keys = combo("Ctrl+Alt+N");
    let shown = ("{combination}", "Ctrl+Alt+N");
    let who = ("{name}", "Notes");
    let path = PathBuf::from(r"C:\a.exe");
    let where_ = ("{path}", r"C:\a.exe");
    vec![
        (Message::LimitReached, vec![]),
        (Message::NameInvalid, vec![]),
        (
            Message::NameTaken(name("Notes")),
            vec![("{existing name}", "Notes")],
        ),
        (Message::KeyNotAllowed, vec![]),
        (Message::NeedsCtrlOrAlt, vec![]),
        (Message::Reserved(keys), vec![shown]),
        (Message::CommonInPrograms(keys), vec![shown]),
        (
            Message::TypesCharacter {
                combo: keys,
                character: '\u{20ac}',
            },
            vec![shown, ("{character}", "\u{20ac}")],
        ),
        (
            Message::UsedBy {
                combo: keys,
                name: name("Notes"),
            },
            vec![shown, who],
        ),
        (Message::InUseElsewhere(keys), vec![shown]),
        (
            Message::RegisterFailed {
                combo: keys,
                code: 87,
            },
            vec![shown, ("{code}", "87")],
        ),
        (Message::NoKeyArrived, vec![]),
        (Message::ProgramUnusable, vec![]),
        (
            Message::ProgramNotFound {
                name: name("Notes"),
                path: path.clone(),
            },
            vec![who, where_],
        ),
        (
            Message::AccessDenied {
                name: name("Notes"),
                path: path.clone(),
            },
            vec![who, where_],
        ),
        (
            Message::OpenFailed {
                name: name("Notes"),
                code: 193,
                path,
            },
            vec![who, ("{code}", "193"), where_],
        ),
        (Message::SaveFailed, vec![]),
        (
            Message::ConfirmDelete {
                name: name("Notes"),
                combo: keys,
            },
            vec![who, shown],
        ),
    ]
}

fn other_samples() -> Vec<Sample> {
    let keys = combo("Ctrl+Alt+N");
    let shown = ("{combination}", "Ctrl+Alt+N");
    let folder = r"C:\Data";
    vec![
        (Message::TestCombinationInUse(keys), vec![shown]),
        (Message::PressNow(keys), vec![shown]),
        (Message::NoKeypress, vec![]),
        (
            Message::Opened("a.exe".to_owned()),
            vec![("{file name}", "a.exe")],
        ),
        (
            Message::KeypressButNotOpened(Box::new(Message::SaveFailed)),
            vec![(
                "{M14, M15, M16 or M35}",
                "Your change could not be saved to disk, so nothing was changed. Check that \
                 the disk is not full, then try again.",
            )],
        ),
        (Message::PromptDeclined, vec![]),
        (
            Message::FileCorrupt {
                file_name: "old.json".to_owned(),
                folder: folder.into(),
            },
            vec![("{file name}", "old.json"), ("{folder}", folder)],
        ),
        (
            Message::FileBlocked {
                path: folder.into(),
            },
            vec![("{path}", folder)],
        ),
        (Message::NoTray, vec![]),
        (
            Message::AutostartFailed("denied".to_owned()),
            vec![("{reason}", "denied")],
        ),
        (Message::NoShortcutsRegistered(5), vec![("{code}", "5")]),
        (Message::EmptyList, vec![]),
        (Message::NothingNeedsAttention, vec![]),
        (Message::NotOpened, vec![]),
        (Message::KeepsRunning, vec![]),
        (Message::SortNotSaved, vec![]),
        (
            Message::LinkTargetMissing {
                name: name("Notes"),
                file_name: "Draw.lnk".to_owned(),
                target: folder.into(),
            },
            vec![
                ("{name}", "Notes"),
                ("{file name}", "Draw.lnk"),
                ("{target path}", folder),
            ],
        ),
        (Message::FileWindowFailed, vec![]),
    ]
}

#[test]
fn messages_5_1_every_text_is_exact() {
    let samples = first_samples().into_iter().chain(other_samples());
    let mut count = 0;
    for (number, (message, parts)) in (1..).zip(samples) {
        assert_eq!(
            message.to_string(),
            spec_message(number, &parts),
            "M{number}"
        );
        count = number;
    }
    assert_eq!(count, 36);
}

#[test]
fn messages_3_2_and_3_10_errors_and_warnings() {
    let samples = first_samples().into_iter().chain(other_samples());
    let mut warnings = Vec::new();
    for (number, (message, _)) in (1..).zip(samples) {
        if message.prefix() == "Warning:" {
            warnings.push(number);
        } else {
            assert_eq!(message.prefix(), "Error:");
        }
    }
    // M7, M8 and M12 in the form; M25, M27 and M34 as banners.
    assert_eq!(warnings, [7, 8, 12, 25, 27, 34]);
}

/// A topic as SPEC.md writes it: number, title and blocks. A block is `p` for a
/// paragraph, `1` for a step or `-` for a point, with its text.
type SpecTopic = (u8, String, Vec<(char, String)>);

fn spec_guide() -> Vec<SpecTopic> {
    let part = section("The final text is between the two lines.", "### 3.10");
    let mut found: Vec<SpecTopic> = Vec::new();
    for line in part.lines().filter(|l| !l.is_empty() && *l != "---") {
        if let Some(title) = line.strip_prefix("**") {
            let title = title.strip_suffix("**").expect("a title");
            let (number, title) = title.split_once(". ").expect("a number");
            found.push((number.parse().unwrap(), title.to_owned(), Vec::new()));
            continue;
        }
        let numbered = line
            .split_once(". ")
            .filter(|(number, _)| number.parse::<u8>().is_ok());
        let block = if let Some(point) = line.strip_prefix("- ") {
            ('-', point.to_owned())
        } else if let Some((_, step)) = numbered {
            ('1', step.to_owned())
        } else {
            ('p', line.to_owned())
        };
        found.last_mut().expect("a topic first").2.push(block);
    }
    found
}

#[test]
fn rule_66_and_67_the_guide_is_exactly_the_text_of_3_9() {
    let expected = spec_guide();
    assert_eq!(expected.len(), 6);
    assert_eq!(topics().len(), 6);
    for ((topic, number), (spec_number, title, blocks)) in topics().iter().zip(1..).zip(expected) {
        assert_eq!((topic.number, spec_number), (number, number));
        assert_eq!(topic.title, title);
        let shown: Vec<_> = topic
            .blocks
            .iter()
            .map(|block| match *block {
                GuideBlock::Paragraph(text) => ('p', text.to_owned()),
                GuideBlock::Step(text) => ('1', text.to_owned()),
                GuideBlock::Point(text) => ('-', text.to_owned()),
            })
            .collect();
        assert_eq!(shown, blocks, "topic {number}");
    }
}

#[test]
fn rule_67_every_quoted_phrase_is_a_label() {
    let labels = [
        messages::SHORTCUTS,
        messages::NEEDS_ATTENTION,
        messages::SETTINGS,
        messages::ADD_SHORTCUT,
        messages::RECORD,
        messages::BROWSE,
        messages::SAVE,
        messages::SAVE_AND_TEST,
        messages::TEST,
        messages::TEST_AGAIN,
        messages::EDIT,
        messages::DELETE,
        messages::WORKS,
        messages::DOES_NOT_WORK,
        messages::NOT_FINISHED,
        messages::OLDEST_FIRST,
        messages::NEWEST_FIRST,
        messages::NAME_A_TO_Z,
        messages::ERROR_PREFIX,
        messages::WARNING_PREFIX,
        messages::QUIT,
        messages::START_WITH_WINDOWS,
        messages::UNAVAILABLE,
        messages::PROGRAM_NOT_FOUND,
    ];
    let mut quoted = 0;
    for block in topics().iter().flat_map(|topic| topic.blocks) {
        let (GuideBlock::Paragraph(text) | GuideBlock::Step(text) | GuideBlock::Point(text)) =
            *block;
        // The odd pieces are the ones between quotes.
        for phrase in text.split('"').skip(1).step_by(2) {
            assert!(labels.contains(&phrase), "{phrase:?} is not a label");
            quoted += 1;
        }
    }
    assert!(quoted > 30);
}

#[test]
fn labels_of_section_3() {
    for (label, text) in [
        (messages::APP_NAME, "Key Cutter"),
        (messages::SHORTCUTS, "Shortcuts"),
        (messages::NEEDS_ATTENTION, "Needs attention"),
        (messages::APP_HEADING, "App"),
        (messages::SETTINGS, "Settings"),
        (messages::GUIDE, "Guide"),
        (messages::ADD_SHORTCUT, "Add shortcut"),
        (messages::EDIT_SHORTCUT, "Edit shortcut"),
        (messages::READ_THE_GUIDE, "Read the guide"),
        (messages::TEST, "Test"),
        (messages::EDIT, "Edit"),
        (messages::DELETE, "Delete"),
        (messages::DELETE_TITLE, "Delete shortcut"),
        (messages::CANCEL, "Cancel"),
        (messages::CLOSE, "Close"),
        (messages::TEST_AGAIN, "Test again"),
        (messages::SAVE, "Save"),
        (messages::SAVE_AND_TEST, "Save and test"),
        (messages::RECORD, "Record"),
        (messages::STOP, "Stop"),
        (messages::BROWSE, "Browse"),
        (messages::NAME, "Name"),
        (messages::COMBINATION, "Combination"),
        (messages::PROGRAM, "Program"),
        (messages::NONE, "None"),
        (messages::PRESS_KEYS, "Press the keys now. Esc cancels."),
        (messages::START_WITH_WINDOWS, "Start with Windows"),
        (messages::ON, "on"),
        (messages::OFF, "off"),
        (messages::OPEN_APP, "Open Key Cutter"),
        (messages::QUIT, "Quit"),
        (messages::SORT, "Sort"),
    ] {
        assert_eq!(label, text);
    }
    let closed = SortOrder::ALL.map(|sort| format!("{}{}", messages::SORT_PREFIX, sort.label()));
    let expected = [
        "Sort: Oldest first",
        "Sort: Newest first",
        "Sort: Name A to Z",
    ];
    assert_eq!(closed, expected);
}
