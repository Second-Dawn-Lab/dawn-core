# Global hotkeys (`dawn-hotkeys`)

How the double-press shortcut (default Ctrl+C+C) is detected. How Owl-L uses it (popup, replace, smart target) is documented in the Owl-L repo, `docs/quick-access.md`.

## How it works

1. **`dawn-hotkeys`** installs a Windows low-level keyboard hook (`WH_KEYBOARD_LL`) on its own thread. The callback only copies the key event into a channel and calls `CallNextHookEx`; it never swallows a key, so a normal Ctrl+C keeps copying.
2. A **worker thread** runs one pure state machine per shortcut (`Detector`). It fires when the key is pressed twice inside the window (400 ms) with the modifiers held. Auto-repeat, another key in between, a late second press or the wrong modifiers start over; three quick presses fire once.

## Why a hook and the `windows` crate

Registering Ctrl+C with `RegisterHotKey` would take the key away from every other program. A low-level hook can observe keys instead. The official `windows` bindings are the smallest dependency that exposes it; the wrapper crates found either register hotkeys (taking the key) or do work inside the callback.

## Hook timeouts and safety

Windows waits for a low-level hook callback on every key press. If it takes longer than `LowLevelHooksTimeout` (a few hundred milliseconds at most) Windows skips it, and after repeated timeouts may drop the hook. The callback therefore does nothing but a channel send. If the process dies, Windows removes the hook by itself. On quit the hook is removed explicitly; with the shortcut disabled in Settings no hook is installed at all, and nothing runs until the shortcut is pressed.

## Keeping the shortcut alive (`health.rs`, issue #10)

A shortcut can die without any error in two ways. Both are handled, without the user doing anything.

**A modifier that stays "held".** The hook sees key events, not key states, and a release that happens where the hook does not reach is never delivered: the lock screen (Win+L itself), an administrator prompt, another desktop. The detector needs *exactly* the shortcut's modifiers, so a Win or Alt left over made every later Ctrl+C C a different combination, until the shortcuts were set again (turning one off and on in Settings did that). Now, with each press of a normal key, the hook reads which modifiers are really down, and remembered ones that are not are forgotten (`Detector::release_up`). Sleep, unlock and session changes reset the detectors as well.

**A removed hook.** Windows removes a low-level hook that answered too slowly and does not say so. Against that:

* the hook thread does nothing but the hook, and runs at highest priority;
* a hidden window on that thread also gets the keyboard as raw input, a second way in; keys arriving there while the hook is silent mean it is gone, and it is installed again after three key presses (only the arrival is counted, not which key). Keys typed into the app's own windows are not counted: Windows does not call a process's own hook for them while it reads raw input, and the page handles those shortcuts itself;
* the hook is put back after sleep, unlock, a session change, a display change and an Explorer restart, and every 45 s in any case (the new one first, then the old one removed).

`Hotkeys::start_with_log` reports installs, losses, re-installs and stuck keys as lines of text, never what was typed; the quiet 45 s refresh is not logged. Tests: `health.rs` and `detector.rs` (no Windows needed), and `a_removed_hook_is_noticed_and_put_back` (ignored; removes the hook behind the detector's back and types F23 and F24).

## Limits

- Windows only. `dawn-hotkeys` has the same public functions as stubs on other systems.
- Running as administrator in the foreground app can stop a normal-privilege hook from seeing keys.


The app decides what to do after the second press (reading the clipboard, ignoring blocked programs, showing a popup); the crate only reports that the shortcut fired and which program was in the foreground.

## Every shortcut is a single or a double press

Owl-L's shortcuts (quick access, area capture, live captions) all go through the same engine: one `Detector` per shortcut, fed by the one keyboard hook.
Any of them can be a single press (`Ctrl+Shift+L`) or the same key twice within 400 ms with the modifiers held (`Ctrl+L L`). Tests: the detector, the engine, the
settings round trip for all three names (`quick.rs`), and `real_hook_*` in `dawn-hotkeys` (ignored; types real keys with `SendInput` into the foreground window and
checks that the hook reports a double press of a letter, a single press, and no double press when the second one is too slow).

The editor accepts a letter, a digit, F1 to F12 or Space with Ctrl, Alt, Shift or Win; anything else is refused with a message. It warns about
well-known shortcuts of other programs (`known_shortcut`: Ctrl+L address bar, Ctrl+P print, Ctrl+S save, Ctrl+F find, Win+L, ...) because the hook only *observes*
keys: the program in front still reacts to the same keys. The settings page shows "Shortcut detected" when a shortcut fires, so a new one can be tried at once.

When a shortcut seems to do nothing: set `DAWN_TRACE=1` (the app prints `hotkeys: listening for [...]` and `hotkey: <name> <FirstPress|Fired>`) and
`DAWN_TRACE_KEYS=1` (every key event the hook delivers). No `[hotkeys] key` lines at all means the keys never reach the hook (another low-level hook, a remote
session, a program running as administrator in front); key lines without `hotkey:` lines mean the sequence did not match (a modifier missing on the second press,
the second press later than 400 ms).

## Inside the app's own windows

The hook is not enough where the app's own web views have the focus: a focused text box (or the web view's built-in browser shortcuts) can use a key before the app does. Apps therefore also match their shortcuts in the page and report them to the backend, which runs each key press once (`Quick::claim_fire` in Owl-L). The page-side router handles single and double presses with the same 400 ms window, leaves normal editing keys alone and ignores AltGr. See Owl-L's `docs/quick-access.md`.
