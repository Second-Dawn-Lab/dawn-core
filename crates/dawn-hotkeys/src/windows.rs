//! Windows: a low-level keyboard hook, the foreground app and the clipboard change counter.
//!
//! The hook only observes. `WH_KEYBOARD_LL` callbacks run on the thread that installed the hook,
//! inside the system's input path: every key press waits for the callback. Windows gives a slow
//! callback a limited time (`LowLevelHooksTimeout`, a few hundred milliseconds at most) and then
//! skips it, and after repeated timeouts may remove the hook. So the callback here only copies
//! the event into a channel and calls `CallNextHookEx`; the detector, the clipboard and the UI run
//! on other threads. The hook is removed when `Hotkeys` is dropped, and Windows removes it by
//! itself if the process dies, so a crash cannot leave input slowed down.
//!
//! The hook thread does nothing else, runs at a raised priority and owns a hidden window, which puts the hook back when it
//! is lost or may have been (see [`crate::health`]). It also reads the keyboard as raw input, only to count that keys
//! arrive: which keys is not read there.

use std::cell::{Cell, RefCell};
use std::io;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::core::{w, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    SetThreadPriority, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY,
};
use windows::Win32::UI::Input::{
    RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, IsWindow, KillTimer,
    PostThreadMessageW, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetTimer,
    SetWindowsHookExW, ShowWindow, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG, SW_RESTORE,
    WH_KEYBOARD_LL, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_INPUT, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WNDCLASSW,
};

use crate::detector::{KeyEvent, Modifiers, Outcome, DEFAULT_WINDOW_MS};
use crate::engine::Engine;
use crate::health::{reason_for, Reason, Watch, REFRESH_MS};
use crate::shortcut::Shortcut;

enum Msg {
    /// A key event, and for a key press that is not a modifier the modifiers that were down at that moment.
    Key(KeyEvent, Option<Modifiers>),
    Configure(Vec<(String, Shortcut)>),
    Reset,
    Quit,
}

/// Where lines for the log go.
type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// Thread message: forget the hook without telling anyone, as Windows does (for tests).
const SIMULATE_LOST: u32 = WM_APP + 1;

/// What the hook thread knows. Only that thread touches it.
struct HookThread {
    hook: Option<HHOOK>,
    tx: Sender<Msg>,
    log: Log,
    watch: Watch,
    /// When the hook was last found silent: not again right away, so that nothing can make it loop.
    silent_at: Option<Instant>,
    taskbar_created: u32,
}

thread_local! {
    /// Where the hook callback sends events. Only the hook thread's callback uses it.
    static SINK: RefCell<Option<Sender<Msg>>> = const { RefCell::new(None) };
    /// Counted up by the callback, taken by the window: the hook is alive.
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static STATE: RefCell<Option<HookThread>> = const { RefCell::new(None) };
}

fn is_down(vk: i32) -> bool {
    (unsafe { GetAsyncKeyState(vk) } as u16) & 0x8000 != 0
}

fn modifiers_down() -> Modifiers {
    // Ctrl, Alt, Shift (either side), left and right Windows key.
    Modifiers {
        ctrl: is_down(0x11),
        alt: is_down(0x12),
        shift: is_down(0x10),
        win: is_down(0x5B) || is_down(0x5C),
    }
}

fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // HC_ACTION == 0. Anything else must be passed on untouched.
    if code == 0 {
        // SAFETY: for WH_KEYBOARD_LL with HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let down = match wparam.0 as u32 {
            WM_KEYDOWN | WM_SYSKEYDOWN => Some(true),
            WM_KEYUP | WM_SYSKEYUP => Some(false),
            _ => None,
        };
        if let Some(down) = down {
            // try_with: never panic inside a system callback.
            let _ = CALLS.try_with(|c| c.set(c.get().saturating_add(1)));
            let _ = SINK.try_with(|sink| {
                if let Some(tx) = sink.borrow().as_ref() {
                    let event = KeyEvent {
                        vk: info.vkCode,
                        down,
                        time_ms: info.time as u64,
                    };
                    // Reading the key state is a table lookup, cheap enough for here.
                    let modifiers = (down && !is_modifier(info.vkCode)).then(modifiers_down);
                    let _ = tx.send(Msg::Key(event, modifiers));
                }
            });
        }
    }
    // Never swallow a key: Ctrl+C must keep copying.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn set_hook() -> windows::core::Result<HHOOK> {
    // SAFETY: the callback lives as long as the program; the hook is removed before the thread ends.
    unsafe {
        let module = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).ok();
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), module, 0)
    }
}

/// Put the hook back: the new one is installed before the old one goes, so no key is missed.
fn reinstall(state: &mut HookThread, reason: Reason) {
    if let Some(line) = reason.log() {
        (state.log)(line);
    }
    match set_hook() {
        Ok(new) => {
            if let Some(old) = state.hook.replace(new) {
                // Fails when Windows had removed it already.
                if unsafe { UnhookWindowsHookEx(old) }.is_err() && reason == Reason::Timer {
                    (state.log)("the keyboard hook had been removed by Windows: re-installed");
                }
            }
            if reason.log().is_some() {
                (state.log)("keyboard hook installed");
            }
        }
        // The old one is kept; the next refresh tries again.
        Err(e) => (state.log)(&format!("the keyboard hook could not be installed: {e}")),
    }
    if reason.resets_keys() {
        let _ = state.tx.send(Msg::Reset);
    }
    state.watch = Watch::default();
}

fn own_window_in_front() -> bool {
    let mut pid = 0u32;
    // SAFETY: plain Win32 queries; a null window leaves `pid` at 0.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid == std::process::id()
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let _ = STATE.try_with(|state| {
        // try_borrow: a call made below may send this window another message.
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let Some(state) = state.as_mut() else { return };
        let reason = if message == WM_INPUT && own_window_in_front() {
            // Windows does not call a process's own low-level hook for keys typed into its own windows once it also reads
            // raw input: that silence says nothing about the hook.
            CALLS.with(|c| c.set(0));
            state.watch = Watch::default();
            None
        } else if message == WM_INPUT {
            state.watch.hook_called(CALLS.with(|c| c.replace(0)));
            let lost = state.watch.raw_key()
                && state
                    .silent_at
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(10));
            if lost {
                state.silent_at = Some(Instant::now());
            }
            lost.then_some(Reason::HookSilent)
        } else if message == WM_TIMER {
            Some(Reason::Timer)
        } else {
            reason_for(message, wparam.0, state.taskbar_created)
        };
        if let Some(reason) = reason {
            reinstall(state, reason);
        }
    });
    // Also for WM_INPUT: the system frees the input data there.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

/// The hidden window that hears about sleep, sessions, displays, Explorer, and raw keyboard input. A top-level window, not
/// a message-only one: those get no broadcasts.
fn health_window(log: &Log) -> Option<HWND> {
    // SAFETY: plain Win32 calls; the window is destroyed by the same thread.
    unsafe {
        let module = GetModuleHandleW(None).ok()?;
        let class = w!("DawnHotkeysHealth");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: HINSTANCE(module.0),
            lpszClassName: class,
            ..Default::default()
        };
        // Fails when the class exists already (a second `Hotkeys`): that is fine.
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Owl keyboard health"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
        .ok()?;
        if WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION).is_err() {
            log("no notice of locking and unlocking is available");
        }
        let keyboard = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        if RegisterRawInputDevices(&[keyboard], std::mem::size_of::<RAWINPUTDEVICE>() as u32)
            .is_err()
        {
            log("raw keyboard input is not available: a lost hook is only noticed by the regular refresh");
        }
        SetTimer(Some(hwnd), 1, REFRESH_MS, None);
        Some(hwnd)
    }
}

fn close_health_window(hwnd: HWND) {
    // SAFETY: called on the thread that created the window.
    unsafe {
        let _ = KillTimer(Some(hwnd), 1);
        let remove = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: RIDEV_REMOVE,
            hwndTarget: HWND::default(),
        };
        let _ = RegisterRawInputDevices(&[remove], std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        let _ = WTSUnRegisterSessionNotification(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}

fn hook_thread(tx: Sender<Msg>, log: Log, ready: Sender<io::Result<u32>>) {
    SINK.with(|s| *s.borrow_mut() = Some(tx.clone()));
    // SAFETY: plain Win32 calls.
    unsafe {
        // A busy computer must not make the callback miss its time limit.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    let hook = match set_hook() {
        Ok(h) => h,
        Err(e) => {
            log(&format!("the keyboard hook could not be installed: {e}"));
            let _ = ready.send(Err(io::Error::other(e.to_string())));
            return;
        }
    };
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    STATE.with(|s| {
        *s.borrow_mut() = Some(HookThread {
            hook: Some(hook),
            tx,
            log: log.clone(),
            watch: Watch::default(),
            silent_at: None,
            taskbar_created,
        })
    });
    let window = health_window(&log);
    log("keyboard hook installed");
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    // The message loop keeps the hook callbacks and the window's messages coming; WM_QUIT ends it.
    let mut msg = MSG::default();
    loop {
        let got = unsafe { GetMessageW(&mut msg, None, 0, 0) }.0;
        if got <= 0 {
            if got < 0 {
                log("the keyboard hook's message loop failed");
            }
            break;
        }
        if msg.hwnd.0.is_null() && msg.message == SIMULATE_LOST {
            STATE.with(|s| {
                if let Some(hook) = s.borrow_mut().as_mut().and_then(|st| st.hook.take()) {
                    let _ = unsafe { UnhookWindowsHookEx(hook) };
                }
            });
            continue;
        }
        unsafe { DispatchMessageW(&msg) };
    }
    if let Some(window) = window {
        close_health_window(window);
    }
    if let Some(hook) = STATE.with(|s| s.borrow_mut().take()).and_then(|st| st.hook) {
        let _ = unsafe { UnhookWindowsHookEx(hook) };
    }
    SINK.with(|s| *s.borrow_mut() = None);
}

/// The running keyboard hook. Dropping it removes the hook and stops the threads.
pub struct Hotkeys {
    tx: Sender<Msg>,
    hook_thread_id: u32,
    hook_thread: Option<JoinHandle<()>>,
    worker: Option<JoinHandle<()>>,
}

impl Hotkeys {
    /// Install the hook. `on_event` runs on a worker thread with the shortcut's name and whether it
    /// fired or only saw the first press of a double shortcut.
    pub fn start(
        shortcuts: Vec<(String, Shortcut)>,
        on_event: impl Fn(&str, Outcome) + Send + 'static,
    ) -> io::Result<Self> {
        Self::start_with_log(shortcuts, on_event, |_| {})
    }

    /// Like [`Self::start`]; `log` receives a line when the hook is installed, lost or put back, and when a key was found
    /// stuck. The lines never say what was typed.
    pub fn start_with_log(
        shortcuts: Vec<(String, Shortcut)>,
        on_event: impl Fn(&str, Outcome) + Send + 'static,
        log: impl Fn(&str) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let log: Log = Arc::new(log);
        let (tx, rx) = mpsc::channel::<Msg>();

        let worker_log = log.clone();
        let worker = thread::Builder::new()
            .name("dawn-hotkeys-worker".into())
            .spawn(move || worker_loop(rx, on_event, worker_log))?;

        // The hook thread reports whether the hook could be installed.
        let (ready_tx, ready_rx) = mpsc::channel::<io::Result<u32>>();
        let hook_tx = tx.clone();
        let hook_thread = thread::Builder::new()
            .name("dawn-hotkeys-hook".into())
            .spawn(move || hook_thread(hook_tx, log, ready_tx))?;

        let hook_thread_id = match ready_rx.recv() {
            Ok(Ok(id)) => id,
            Ok(Err(e)) => {
                let _ = tx.send(Msg::Quit);
                return Err(e);
            }
            Err(_) => {
                return Err(io::Error::other(
                    "the keyboard hook thread stopped unexpectedly",
                ))
            }
        };
        let _ = tx.send(Msg::Configure(shortcuts));
        Ok(Self {
            tx,
            hook_thread_id,
            hook_thread: Some(hook_thread),
            worker: Some(worker),
        })
    }

    /// Replace the shortcuts without reinstalling the hook.
    pub fn set_shortcuts(&self, shortcuts: Vec<(String, Shortcut)>) {
        let _ = self.tx.send(Msg::Configure(shortcuts));
    }

    /// Remove the hook the way Windows does when it gives up on a slow one: without telling anyone. For tests of the
    /// recovery.
    #[doc(hidden)]
    pub fn simulate_lost_hook(&self) {
        let _ =
            unsafe { PostThreadMessageW(self.hook_thread_id, SIMULATE_LOST, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        // Ask the hook thread's message loop to end; it unhooks itself.
        let _ = unsafe { PostThreadMessageW(self.hook_thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(t) = self.hook_thread.take() {
            let _ = t.join();
        }
        let _ = self.tx.send(Msg::Quit);
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}

fn worker_loop(rx: Receiver<Msg>, on_event: impl Fn(&str, Outcome), log: Log) {
    let mut engine = Engine::new(DEFAULT_WINDOW_MS);
    // `DAWN_TRACE_KEYS=1` prints every key event the hook delivers (to find out why a shortcut does nothing).
    let trace_keys = std::env::var_os("DAWN_TRACE_KEYS").is_some();
    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Key(ev, modifiers) => {
                if trace_keys {
                    eprintln!(
                        "[hotkeys] key vk=0x{:02X} {} t={}",
                        ev.vk,
                        if ev.down { "down" } else { "up" },
                        ev.time_ms
                    );
                }
                if let Some(down) = modifiers {
                    let stuck = engine.release_up(down);
                    if !stuck.is_empty() {
                        log(&format!("{} counted as held but is not: its release was never delivered (lock screen, administrator prompt); forgotten", stuck.join(" and ")));
                    }
                }
                for (name, outcome) in engine.on_event(ev) {
                    on_event(&name, outcome);
                }
            }
            Msg::Configure(list) => engine.set_shortcuts(list),
            Msg::Reset => engine.reset(),
            Msg::Quit => break,
        }
    }
}

/// File name of the program that owns the foreground window, lower-cased ("chrome.exe").
pub fn foreground_process_name() -> Option<String> {
    // SAFETY: plain Win32 queries; the process handle is closed before returning.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let name = path.rsplit(['\\', '/']).next().unwrap_or(&path);
        Some(name.to_lowercase())
    }
}

/// Windows bumps this number whenever the clipboard content changes.
pub fn clipboard_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Mouse pointer position in physical screen pixels.
pub fn cursor_position() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok().map(|_| (p.x, p.y))
}

/// The foreground window as a plain number, to bring it back to the front later.
pub fn foreground_window() -> Option<isize> {
    let hwnd = unsafe { GetForegroundWindow() };
    (!hwnd.0.is_null()).then_some(hwnd.0 as isize)
}

/// The window still exists.
pub fn window_exists(hwnd: isize) -> bool {
    unsafe { IsWindow(Some(HWND(hwnd as *mut _))) }.as_bool()
}

/// Bring a window to the front and wait (briefly) until it is there.
pub fn focus_window(hwnd: isize) -> bool {
    let handle = HWND(hwnd as *mut _);
    if !unsafe { IsWindow(Some(handle)) }.as_bool() {
        return false;
    }
    unsafe {
        let _ = ShowWindow(handle, SW_RESTORE);
        let _ = SetForegroundWindow(handle);
    }
    for _ in 0..30 {
        if foreground_window() == Some(hwnd) {
            return true;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    false
}

/// Type Ctrl+V into the foreground window.
pub fn send_paste() {
    let key = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        key(0x11, false),
        key(0x56, false),
        key(0x56, true),
        key(0x11, true),
    ];
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
}

/// The left mouse button is held down right now (any window).
pub fn left_button_down() -> bool {
    (unsafe { GetAsyncKeyState(0x01) } as u16) & 0x8000 != 0
}

/// The keyboard hook sees keys typed by a program (`SendInput`) the same way as keys from the keyboard, so the whole chain
/// (hook, channel, engine, callback) can be checked without hands. It types real keys into the foreground window, so it is
/// ignored by default:
///
/// ```text
/// cargo test -p dawn-hotkeys real_hook -- --ignored --nocapture
/// ```
#[cfg(test)]
mod hook_tests {
    use super::*;
    use crate::shortcut::Key;
    use std::sync::Mutex;

    fn type_keys(keys: &[(u16, bool)]) {
        for (vk, up) in keys {
            let input = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(*vk),
                        wScan: 0,
                        dwFlags: if *up {
                            KEYEVENTF_KEYUP
                        } else {
                            KEYBD_EVENT_FLAGS(0)
                        },
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
            thread::sleep(Duration::from_millis(40));
        }
    }

    #[test]
    #[ignore = "types real keys into the foreground window"]
    fn real_hook_fires_a_double_press_of_any_letter_and_a_single_press() {
        let seen: Arc<Mutex<Vec<(String, Outcome)>>> = Arc::default();
        let sink = seen.clone();
        let hooks = Hotkeys::start(
            vec![
                ("live".into(), "Ctrl+Alt+L L".parse().unwrap()),
                ("capture".into(), "Ctrl+Alt+F9".parse().unwrap()),
                ("translate".into(), "Ctrl+Alt+K K".parse().unwrap()),
            ],
            move |name, outcome| sink.lock().unwrap().push((name.to_string(), outcome)),
        )
        .expect("the hook");
        let (ctrl, alt, l, k, f9) = (0x11u16, 0x12u16, 0x4Cu16, 0x4Bu16, 0x78u16);
        // Ctrl+Alt+L L, a slow Ctrl+Alt+K ... K (too late), and Ctrl+Alt+F9.
        type_keys(&[
            (ctrl, false),
            (alt, false),
            (l, false),
            (l, true),
            (l, false),
            (l, true),
            (alt, true),
            (ctrl, true),
        ]);
        thread::sleep(Duration::from_millis(600));
        type_keys(&[(ctrl, false), (alt, false), (k, false), (k, true)]);
        thread::sleep(Duration::from_millis(700));
        type_keys(&[(k, false), (k, true), (alt, true), (ctrl, true)]);
        type_keys(&[
            (ctrl, false),
            (alt, false),
            (f9, false),
            (f9, true),
            (alt, true),
            (ctrl, true),
        ]);
        thread::sleep(Duration::from_millis(300));
        drop(hooks);
        let got = seen.lock().unwrap().clone();
        println!("{got:?}");
        assert!(
            got.contains(&("live".to_string(), Outcome::Fired)),
            "a double press of L must fire: {got:?}"
        );
        assert!(
            got.contains(&("capture".to_string(), Outcome::Fired)),
            "a single press must fire: {got:?}"
        );
        assert!(
            !got.contains(&("translate".to_string(), Outcome::Fired)),
            "a too slow second press must not fire: {got:?}"
        );
    }

    /// F24 does nothing in any program, so this can run while working.
    #[test]
    #[ignore = "types F23 and F24 into the foreground window"]
    fn a_removed_hook_is_noticed_and_put_back() {
        let seen: Arc<Mutex<Vec<Outcome>>> = Arc::default();
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        let (sink, log) = (seen.clone(), lines.clone());
        let f24 = Shortcut {
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            key: Key(0x87),
            double: false,
        };
        let hooks = Hotkeys::start_with_log(
            vec![("test".into(), f24)],
            move |_, outcome| sink.lock().unwrap().push(outcome),
            move |line| {
                println!("log: {line}");
                log.lock().unwrap().push(line.to_string());
            },
        )
        .expect("the hook");
        let press = |vk: u16| type_keys(&[(vk, false), (vk, true)]);
        press(0x87);
        thread::sleep(Duration::from_millis(200));
        assert_eq!(seen.lock().unwrap().len(), 1, "the hook works");

        hooks.simulate_lost_hook();
        thread::sleep(Duration::from_millis(200));
        // Three presses of another key: raw input sees them, the hook does not.
        for _ in 0..3 {
            press(0x86);
        }
        thread::sleep(Duration::from_millis(300));
        press(0x87);
        thread::sleep(Duration::from_millis(300));
        drop(hooks);
        assert!(
            lines
                .lock()
                .unwrap()
                .iter()
                .any(|l| l.contains("hook lost")),
            "the loss is logged"
        );
        assert_eq!(seen.lock().unwrap().len(), 2, "the shortcut works again");
    }

    #[test]
    #[ignore = "waits eight seconds for keys typed by another program"]
    fn real_hook_listens_for_keys_typed_by_another_program() {
        let seen: Arc<Mutex<Vec<(String, Outcome)>>> = Arc::default();
        let sink = seen.clone();
        let hooks = Hotkeys::start(
            vec![("live".into(), "Ctrl+Alt+L L".parse().unwrap())],
            move |name, outcome| sink.lock().unwrap().push((name.to_string(), outcome)),
        )
        .expect("the hook");
        thread::sleep(Duration::from_secs(12));
        drop(hooks);
        println!("seen: {:?}", seen.lock().unwrap());
    }
}
