//! Names, combinations and program paths (R5 to R14, R20, SPEC.md 4.2 and 6.6).

use std::{
    cell::Cell,
    collections::HashSet,
    ffi::OsString,
    os::windows::ffi::OsStringExt as _,
    path::{Path, PathBuf},
};

use keycutter::{
    model::{BindingName, KeyCombo, MainKey, Modifiers, NameError, ProgramPath},
    ports::LaunchError,
    rules::{
        ComboProblem, ComboWarning, TargetState, check_combo, combo_warning, launch_error,
        missing_link_target, target_state_from_error,
    },
};

use crate::support::{combo, id, name, three, win_combo};

const MODIFIER_TEXTS: [&str; 8] = [
    "",
    "Ctrl+",
    "Alt+",
    "Shift+",
    "Ctrl+Alt+",
    "Ctrl+Shift+",
    "Alt+Shift+",
    "Ctrl+Alt+Shift+",
];

#[test]
fn rule_5_accepted_names() {
    let sixty = "a".repeat(60);
    let sixty_wide = "\u{1F511}".repeat(60);
    for (typed, kept) in [
        ("a", "a"),
        (sixty.as_str(), sixty.as_str()),
        (sixty_wide.as_str(), sixty_wide.as_str()),
        ("  Notes  ", "Notes"),
        ("My  notes", "My  notes"),
    ] {
        assert_eq!(BindingName::parse(typed).unwrap().as_str(), kept);
    }
    // The spaces are removed before the length is checked.
    assert!(BindingName::parse(&format!("  {sixty}  ")).is_ok());
}

#[test]
fn rule_5_refused_names() {
    assert_eq!(BindingName::parse(""), Err(NameError::Empty));
    assert_eq!(BindingName::parse("   "), Err(NameError::Empty));
    let long = "a".repeat(61);
    assert_eq!(BindingName::parse(&long), Err(NameError::TooLong));
    for text in ["a\nb", "a\tb", "Notes\n", "\tNotes", "a\u{7f}b", "a\u{85}b"] {
        let result = BindingName::parse(text);
        assert_eq!(result, Err(NameError::ControlCharacter), "{text:?}");
    }
}

#[test]
fn rule_9_exactly_the_70_keys() {
    let mut expected: Vec<String> = ('A'..='Z').map(String::from).collect();
    expected.extend(('0'..='9').map(String::from));
    expected.extend((1..=24).filter(|n| *n != 12).map(|n| format!("F{n}")));
    expected.extend(
        [
            "Space", "Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Left", "Right",
            "Up", "Down",
        ]
        .map(String::from),
    );
    let names: Vec<_> = MainKey::ALL.iter().map(|key| key.name()).collect();
    assert_eq!(names.len(), 70);
    assert_eq!(names, expected);
}

#[test]
fn rule_7_to_9_every_key_and_modifier_set_converts_both_ways() {
    let mut seen = HashSet::new();
    for modifiers in MODIFIER_TEXTS {
        for key in MainKey::ALL {
            let text = format!("{modifiers}{}", key.name());
            let parsed: KeyCombo = text.parse().unwrap();
            assert_eq!(parsed.key(), *key);
            assert_eq!(parsed.modifiers().ctrl, modifiers.contains("Ctrl"));
            assert_eq!(parsed.modifiers().alt, modifiers.contains("Alt"));
            assert_eq!(parsed.modifiers().shift, modifiers.contains("Shift"));
            assert!(!parsed.modifiers().win);
            assert_eq!(parsed.to_string(), text);
            assert!(seen.insert(parsed));
        }
    }
    assert_eq!(seen.len(), 560);
}

#[test]
fn rule_9_and_4_2_strict_reading() {
    for text in [
        "ctrl+alt+n",
        "Alt+Ctrl+N",
        "Ctrl+Ctrl+N",
        "Win+N",
        "Ctrl+Alt+n",
        "Shift+Ctrl+N",
        "Ctrl + Alt + N",
        " Ctrl+N",
        "Ctrl+N ",
        "Ctrl+",
        "Ctrl",
        "",
        "+N",
        "Ctrl+N+",
        "Ctrl+N+M",
        "Ctrl+F12",
        "Ctrl+Esc",
        "Ctrl+Tab",
        "Ctrl+Enter",
        "Ctrl+Backspace",
        "Ctrl+Page Up",
        "Ctrl+Numpad1",
        "Ctrl+;",
        "Ctrl+F25",
        "Control+N",
    ] {
        assert!(text.parse::<KeyCombo>().is_err(), "{text:?} was accepted");
    }
}

#[test]
fn rule_10_ctrl_or_alt_is_needed_for_every_key() {
    for key in MainKey::ALL {
        for modifiers in ["", "Shift+"] {
            let result = check_combo(combo(&format!("{modifiers}{}", key.name())), &[], None);
            assert_eq!(result, Err(ComboProblem::NeedsCtrlOrAlt));
        }
    }
}

#[test]
fn rule_11_only_the_listed_combinations_are_reserved() {
    let mut reserved = Vec::new();
    for modifiers in MODIFIER_TEXTS {
        for key in MainKey::ALL {
            let text = format!("{modifiers}{}", key.name());
            if check_combo(combo(&text), &[], None) == Err(ComboProblem::Reserved) {
                reserved.push(text);
            }
        }
    }
    let expected = ["Alt+F4", "Ctrl+Alt+Delete", "Ctrl+Alt+Shift+Delete"];
    assert_eq!(reserved, expected);
}

#[test]
fn rule_11_and_14_the_windows_key_is_reserved_with_any_modifiers() {
    for bits in 0..8 {
        let held = win_combo(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, MainKey::A);
        // Win+A alone gives M6, not M5.
        assert_eq!(check_combo(held, &[], None), Err(ComboProblem::Reserved));
    }
    assert_eq!(
        win_combo(false, false, false, MainKey::E).to_string(),
        "Win+E"
    );
    let all = win_combo(true, true, true, MainKey::E);
    assert_eq!(all.to_string(), "Win+Ctrl+Alt+Shift+E");
}

#[test]
fn rule_12_common_combinations_for_every_key() {
    let common = [
        "C", "F", "I", "N", "P", "S", "T", "V", "Z", "0", "Left", "Right", "Up", "Down", "Home",
        "End",
    ];
    for key in MainKey::ALL {
        let warned = |modifiers: &str| {
            combo_warning(combo(&format!("{modifiers}{}", key.name())), None)
                == Some(ComboWarning::CommonInPrograms)
        };
        let key_name = key.name();
        assert!(warned("Ctrl+"), "Ctrl+{key_name}");
        assert_eq!(warned("Alt+"), key_name != "F4", "Alt+{key_name}");
        let listed = common.contains(&key_name);
        assert_eq!(warned("Ctrl+Shift+"), listed, "Ctrl+Shift+{key_name}");
        assert!(!warned("Alt+Shift+"));
        assert!(!warned("Ctrl+Alt+"));
        assert!(!warned("Ctrl+Alt+Shift+"));
    }
}

#[test]
fn rule_12_typed_characters_and_no_warning() {
    let euro = Some(ComboWarning::TypesCharacter('\u{20ac}'));
    assert_eq!(combo_warning(combo("Ctrl+Alt+4"), Some('\u{20ac}')), euro);
    assert_eq!(
        combo_warning(combo("Ctrl+Alt+Shift+E"), Some('\u{20ac}')),
        euro
    );
    // M8 is only for letters and digits.
    assert_eq!(combo_warning(combo("Ctrl+Alt+Space"), Some(' ')), None);
    for text in [
        "Ctrl+Alt+N",
        "Ctrl+Shift+K",
        "Alt+Shift+N",
        "Ctrl+Alt+Shift+F5",
        "Alt+Shift+F4",
        "Ctrl+Alt+F4",
    ] {
        assert_eq!(combo_warning(combo(text), None), None, "{text}");
        assert_eq!(check_combo(combo(text), &[], None), Ok(()), "{text}");
    }
}

#[test]
fn rule_13_a_duplicate_names_its_owner_and_skips_itself() {
    let list = three();
    let taken = check_combo(combo("Ctrl+Alt+B"), &list, None);
    assert_eq!(taken, Err(ComboProblem::UsedBy(name("Browser"))));
    let by_other = check_combo(combo("Ctrl+Alt+B"), &list, Some(id(1)));
    assert_eq!(by_other, Err(ComboProblem::UsedBy(name("Browser"))));
    assert_eq!(check_combo(combo("Ctrl+Alt+B"), &list, Some(id(2))), Ok(()));
    assert_eq!(check_combo(combo("Ctrl+Alt+Shift+B"), &list, None), Ok(()));
}

#[test]
fn rule_20_program_paths() {
    for text in [
        r"C:\a\b.exe",
        r"C:\a\B.EXE",
        r"C:\a\b.Lnk",
        r"\\server\share\b.exe",
    ] {
        let parsed = ProgramPath::parse(Path::new(text)).unwrap();
        assert_eq!(parsed.as_path(), Path::new(text));
    }
    for text in [
        r"C:\a\b.bat",
        r"C:\a\b.cmd",
        r"C:\a\b.ps1",
        r"C:\a\b.msc",
        r"C:\a\b.url",
        r"C:\a\b",
        r"C:\a\exe",
        "notepad.exe",
        r"a\b.exe",
        r"\a\b.exe",
        "C:b.exe",
        r"C:\a\b.exe.txt",
        "",
    ] {
        assert!(ProgramPath::parse(Path::new(text)).is_err(), "{text:?}");
    }
}

#[test]
fn rule_20_a_path_that_is_not_unicode_is_refused() {
    // 0xD800 is half of a surrogate pair, which Windows allows in file names.
    let mut units: Vec<u16> = r"C:\a".encode_utf16().collect();
    units.push(0xD800);
    units.extend(".exe".encode_utf16());
    let path = PathBuf::from(OsString::from_wide(&units));
    assert!(ProgramPath::parse(&path).is_err());
}

#[test]
fn rule_24_error_codes_of_6_6() {
    assert_eq!(launch_error(2), LaunchError::NotFound);
    assert_eq!(launch_error(3), LaunchError::NotFound);
    assert_eq!(launch_error(5), LaunchError::AccessDenied);
    assert_eq!(launch_error(1223), LaunchError::Declined);
    assert_eq!(launch_error(193), LaunchError::Other(193));
    assert_eq!(launch_error(0), LaunchError::Other(0));
}

#[test]
fn rule_24_a_missing_link_target_is_reported() {
    for text in [
        r"C:\Apps\draw.exe",
        r"\\server\share\draw.exe",
        r"\\server\share",
    ] {
        let path = Path::new(text);
        let found = missing_link_target(Some(path), |asked| {
            assert_eq!(asked, path);
            TargetState::Missing
        });
        assert_eq!(found, Some(path.to_path_buf()));
        for state in [TargetState::Exists, TargetState::Unknown] {
            assert_eq!(missing_link_target(Some(path), |_| state), None);
        }
    }
}

#[test]
fn rule_24_an_unusable_link_target_is_never_looked_at() {
    let asked = Cell::new(false);
    let state = |_: &Path| {
        asked.set(true);
        TargetState::Missing
    };
    assert_eq!(missing_link_target(None, state), None);
    for text in [
        "",
        "draw.exe",
        r"Apps\draw.exe",
        r"\Apps\draw.exe",
        "C:draw.exe",
        r"\\server",
        r"%Nowhere%\draw.exe",
        r"C:\%Nowhere%\draw.exe",
    ] {
        assert_eq!(
            missing_link_target(Some(Path::new(text)), state),
            None,
            "{text:?}"
        );
    }
    assert!(!asked.get());
}

#[test]
fn rule_24_codes_that_mean_the_target_is_missing() {
    for code in [2, 3, 15, 53, 67] {
        assert_eq!(
            target_state_from_error(code),
            TargetState::Missing,
            "{code}"
        );
    }
    for code in [0, 5, 21, 32, 65, 1223] {
        assert_eq!(
            target_state_from_error(code),
            TargetState::Unknown,
            "{code}"
        );
    }
}

#[test]
fn rule_8_modifiers_are_written_in_one_order() {
    let all = Modifiers {
        ctrl: true,
        alt: true,
        shift: true,
        win: false,
    };
    assert_eq!(
        KeyCombo::new(all, MainKey::PageUp).to_string(),
        "Ctrl+Alt+Shift+PageUp"
    );
}
