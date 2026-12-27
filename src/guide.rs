//! The guide of SPEC.md 3.9 as plain data (R66, R67).

use GuideBlock::{Paragraph, Point, Step};

/// One piece of a topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideBlock {
    /// Plain text.
    Paragraph(&'static str),
    /// A numbered step. Steps that follow each other are numbered from 1.
    Step(&'static str),
    /// A point with a dash.
    Point(&'static str),
}

/// One numbered topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideTopic {
    /// Its number, from 1.
    pub number: u8,
    /// Its title, without the number.
    pub title: &'static str,
    /// Its text.
    pub blocks: &'static [GuideBlock],
}

/// The six topics, in order.
pub fn topics() -> &'static [GuideTopic] {
    TOPICS
}

const TOPICS: &[GuideTopic] = &[
    GuideTopic {
        number: 1,
        title: "Create your first shortcut",
        blocks: &[
            Paragraph(
                "A shortcut is a set of keys that opens a program. It works anywhere in \
                 Windows, even when the Key Cutter window is closed.",
            ),
            Step("Go to \"Shortcuts\" and select \"Add shortcut\"."),
            Step("Type a name, such as Notes."),
            Step(
                "Select \"Record\", then press the keys together. Ctrl+Alt and a letter is a \
                 good choice. To stop without choosing, press Esc.",
            ),
            Step(
                "Select \"Browse\" and choose the program. You can choose a program file (.exe) \
                 or a Windows shortcut file (.lnk), such as an icon on your desktop.",
            ),
            Step("Select \"Save\". To check it straight away, select \"Save and test\" instead."),
            Paragraph(
                "Your keys must include Ctrl or Alt. The Windows key cannot be used, because \
                 Windows keeps it for itself.",
            ),
        ],
    },
    GuideTopic {
        number: 2,
        title: "Test a shortcut",
        blocks: &[
            Step("Find the shortcut in the list and select \"Test\"."),
            Step("Press its keys within 15 seconds. The program really opens."),
            Step("Read the result."),
            Point(
                "\"Works\" means your keypress arrived and Windows agreed to open the program. \
                 Key Cutter cannot see the program's window, so check that it appeared.",
            ),
            Point("\"Does not work\" means something went wrong. The text under it says what."),
            Point(
                "\"Not finished\" means Windows asked for permission to open the program and \
                 the answer was No.",
            ),
            Paragraph("You can select \"Test again\" as often as you like."),
        ],
    },
    GuideTopic {
        number: 3,
        title: "Edit, rename, delete and sort",
        blocks: &[
            Point(
                "To change the name, the keys or the program, select \"Edit\", make the change, \
                 then select \"Save\".",
            ),
            Point("If a change cannot be saved, your old shortcut keeps working as before."),
            Point(
                "To remove a shortcut, select \"Delete\", then select \"Delete\" again to \
                 confirm. This cannot be undone. It removes only the shortcut, not the program.",
            ),
            Point(
                "To change the order of the list, open the box beside \"Add shortcut\" and \
                 choose \"Oldest first\", \"Newest first\" or \"Name A to Z\". Key Cutter \
                 remembers your choice.",
            ),
            Paragraph("Two shortcuts cannot have the same name or the same keys."),
        ],
    },
    GuideTopic {
        number: 4,
        title: "What the warnings mean",
        blocks: &[
            Paragraph(
                "These messages appear while you choose the keys. One that starts with \
                 \"Warning:\" is advice. The first two below do not stop you from saving.",
            ),
            Point(
                "Commonly used inside other programs: keys such as Ctrl+S already do something \
                 in many programs. If you save them here, they open your program instead, \
                 everywhere.",
            ),
            Point(
                "Types a character: on some keyboards, Ctrl+Alt and a key types a symbol or an \
                 accented letter. If you save those keys, you can no longer type that character \
                 this way.",
            ),
            Point(
                "No key reached Key Cutter: Windows or another program is probably using those \
                 keys already. Try others.",
            ),
            Paragraph(
                "A message that starts with \"Error:\" must be fixed before you can save. For \
                 example, the keys may already belong to another of your shortcuts.",
            ),
            Paragraph(
                "Key Cutter cannot always tell when keys are used inside another program. If \
                 something stops working in a program after you add a shortcut, choose \
                 different keys.",
            ),
        ],
    },
    GuideTopic {
        number: 5,
        title: "The tray, Quit and Start with Windows",
        blocks: &[
            Paragraph(
                "Closing the window does not stop Key Cutter. It keeps running in the tray, the \
                 small icons near the clock, so your shortcuts still work. If you cannot see \
                 its icon, select the small arrow there to show hidden icons.",
            ),
            Point("To open the window again, click the tray icon."),
            Point(
                "To stop Key Cutter, right-click the tray icon and select \"Quit\". Your \
                 shortcuts stop working until you start it again. They are not deleted.",
            ),
            Point(
                "To have Key Cutter start by itself when you sign in, go to \"Settings\" and \
                 turn on \"Start with Windows\". It starts quietly in the tray.",
            ),
        ],
    },
    GuideTopic {
        number: 6,
        title: "When a shortcut does not work",
        blocks: &[
            Paragraph(
                "Look at \"Needs attention\" first. It lists shortcuts with a known problem.",
            ),
            Point(
                "\"Unavailable: combination in use\" means Windows or another program is using \
                 the keys. Close the other program and select \"Test\", or select \"Edit\" and \
                 record different keys.",
            ),
            Point(
                "\"Program not found\" means the program was moved or removed. Select \"Edit\", \
                 then \"Browse\", and choose it again.",
            ),
            Paragraph("If the shortcut is not listed there:"),
            Point("Check that the Key Cutter icon is in the tray. If it is not, start Key Cutter."),
            Point("Select \"Test\" and follow the message."),
            Point(
                "Some programs need permission each time they open, and Windows asks you for \
                 it. Select Yes only if you recognise and trust the program.",
            ),
            Point("If the program was already open, look for its window on the taskbar."),
        ],
    },
];
