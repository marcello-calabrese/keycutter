# Key Cutter

Key Cutter is a small Windows 11 desktop app for giving programs their own keyboard
shortcuts. Press a combination such as `Ctrl+Alt+N` anywhere in Windows and your program
opens. Key Cutter keeps a list of your shortcuts, warns you when a combination is already
taken, and can test a shortcut right after you set it.

Built with Rust and [GPUI](https://www.gpui.rs/) (through `gpui-kit`).

## Features

- Add, edit, rename, reassign and delete shortcuts.
- Record a combination by pressing the keys. Shortcuts must use `Ctrl` or `Alt`.
- Choose a program with `Browse`: `.exe` files and Windows shortcut files (`.lnk`).
- Warnings when a combination is in use, reserved by Windows, or typed by a character key.
- Test a shortcut straight after saving, or from the list.
- Needs attention page for shortcuts whose program is missing or whose combination is taken.
- Sort the list by newest, oldest or A to Z.
- System tray icon. Closing the window keeps Key Cutter running in the tray.
- Optional start with Windows.
- Built-in guide.

## Install

Download `KeyCutter-Setup.exe` from the [latest release](https://github.com/marcello-calabrese/keycutter/releases/latest) and run it. It asks for administrator permission and installs to Program Files.

Windows may show "Windows protected your PC" because the installer is not signed. Click **More info**, then **Run anyway**.

## Requirements

- Windows 11
- Rust (stable) with the MSVC toolchain, for building from source

## Build and run

```powershell
cargo build --release
.\target\release\keycutter.exe
```

Run the tests:

```powershell
cargo test --workspace
```

The build output goes to the `target` folder inside the project.

## Where data is stored

- Shortcuts: `%LOCALAPPDATA%\KeyCutter\shortcuts.json`
- Diagnostics log: `%LOCALAPPDATA%\KeyCutter\diagnostics.log` (warnings and errors only;
  it never contains program paths, names or key presses)

If `shortcuts.json` cannot be read, Key Cutter keeps the damaged file under a new name and
starts with an empty list.

## Licence

Released under the MIT licence. See [LICENSE](LICENSE).

## Known limits

- Windows keys (`Win+...`) cannot be used, because Windows keeps them.
- A screen reader can press a button on a row that has scrolled out of view. It can reach
  another control, but cannot delete a shortcut that way.
