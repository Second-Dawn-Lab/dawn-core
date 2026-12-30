//! Keeping the keyboard hook alive: when to put it back, and what to write in the log. Pure, so it is tested without
//! Windows; `windows.rs` feeds it.
//!
//! Windows removes a low-level hook whose thread answered too slowly and does not say so. The hook thread therefore also
//! reads the keyboard through raw input, a second and independent way: keys that arrive there and not at the hook mean the
//! hook is gone. Besides that the hook is put back quietly every [`REFRESH_MS`] and after the events in [`Reason`].

/// How often the hook is put back without any sign of trouble.
pub const REFRESH_MS: u32 = 45_000;

/// Raw key events (downs and ups) without one hook call before the hook counts as lost: three key presses.
pub const LOST_AFTER: u32 = 6;

/// How many hook calls may be waiting for their raw twin. Also the most that can delay noticing a lost hook.
const MAX_AHEAD: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Keys arrive, the hook is not called.
    HookSilent,
    /// The regular refresh.
    Timer,
    Resume,
    Unlock,
    /// Another user session or a remote desktop connection took over, or came back.
    SessionChange,
    DisplayChange,
    /// The taskbar was created again: Explorer restarted.
    ExplorerRestart,
}

impl Reason {
    /// The log line; `None` for the regular refresh, which would fill the log with nothing.
    pub fn log(self) -> Option<&'static str> {
        Some(match self {
            Self::HookSilent => {
                "keyboard hook lost (keys arrive but the hook is not called): re-installing"
            }
            Self::Timer => return None,
            Self::Resume => "woke from sleep: re-installing the keyboard hook",
            Self::Unlock => "session unlocked: re-installing the keyboard hook",
            Self::SessionChange => "session changed: re-installing the keyboard hook",
            Self::DisplayChange => "displays changed: re-installing the keyboard hook",
            Self::ExplorerRestart => "Explorer restarted: re-installing the keyboard hook",
        })
    }

    /// Keys may have gone down or up unseen: half-finished presses and held keys are forgotten.
    pub fn resets_keys(self) -> bool {
        !matches!(self, Self::Timer | Self::DisplayChange)
    }
}

const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const PBT_APMRESUMESUSPEND: usize = 0x07;
const PBT_APMRESUMEAUTOMATIC: usize = 0x12;
const WTS_CONSOLE_CONNECT: usize = 0x1;
const WTS_REMOTE_CONNECT: usize = 0x3;
const WTS_SESSION_LOGON: usize = 0x5;
const WTS_SESSION_UNLOCK: usize = 0x8;

/// What a window message means for the hook. `taskbar_created` is the number Windows gave the "TaskbarCreated" message.
pub fn reason_for(message: u32, wparam: usize, taskbar_created: u32) -> Option<Reason> {
    match (message, wparam) {
        (WM_POWERBROADCAST, PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC) => Some(Reason::Resume),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => Some(Reason::Unlock),
        (WM_WTSSESSION_CHANGE, WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT | WTS_SESSION_LOGON) => {
            Some(Reason::SessionChange)
        }
        (WM_DISPLAYCHANGE, _) => Some(Reason::DisplayChange),
        _ if taskbar_created != 0 && message == taskbar_created => Some(Reason::ExplorerRestart),
        _ => None,
    }
}

/// Matches what arrives through raw input against the hook's calls. The hook is called first, and the raw events may queue
/// up behind several calls, so calls are remembered.
#[derive(Debug, Default)]
pub struct Watch {
    ahead: u32,
    unseen: u32,
}

impl Watch {
    /// The hook was called this many times since the last look.
    pub fn hook_called(&mut self, times: u32) {
        if times > 0 {
            self.ahead = self.ahead.saturating_add(times).min(MAX_AHEAD);
            self.unseen = 0;
        }
    }

    /// A key arrived through raw input. True when the hook has to be taken for lost (then counting starts again).
    pub fn raw_key(&mut self) -> bool {
        if self.ahead > 0 {
            self.ahead -= 1;
            return false;
        }
        self.unseen += 1;
        let lost = self.unseen >= LOST_AFTER;
        if lost {
            self.unseen = 0;
        }
        lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hook_that_is_called_is_never_taken_for_lost() {
        let mut w = Watch::default();
        for _ in 0..100 {
            w.hook_called(1);
            assert!(!w.raw_key());
        }
        // A burst: every call first, the raw events afterwards.
        w.hook_called(20);
        assert!((0..20).all(|_| !w.raw_key()));
    }

    #[test]
    fn keys_the_hook_does_not_see_mean_it_is_lost_once_per_run_of_them() {
        let mut w = Watch::default();
        let lost: Vec<bool> = (0..LOST_AFTER * 2).map(|_| w.raw_key()).collect();
        assert_eq!(lost.iter().filter(|l| **l).count(), 2);
        assert!(lost[LOST_AFTER as usize - 1]);
        // One call of the hook starts the count again.
        for _ in 0..LOST_AFTER - 1 {
            assert!(!w.raw_key());
        }
        w.hook_called(1);
        assert!(!w.raw_key());
    }

    #[test]
    fn calls_left_over_delay_noticing_a_lost_hook_only_so_long() {
        let mut w = Watch::default();
        w.hook_called(10_000);
        assert!((0..MAX_AHEAD + LOST_AFTER).any(|_| w.raw_key()));
    }

    #[test]
    fn sleep_lock_session_display_and_explorer_messages_put_the_hook_back() {
        let taskbar = 0xC123;
        assert_eq!(
            reason_for(WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC, taskbar),
            Some(Reason::Resume)
        );
        assert_eq!(
            reason_for(WM_POWERBROADCAST, PBT_APMRESUMESUSPEND, taskbar),
            Some(Reason::Resume)
        );
        assert_eq!(
            reason_for(WM_POWERBROADCAST, 0x4, taskbar),
            None,
            "going to sleep is not waking up"
        );
        assert_eq!(
            reason_for(WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK, taskbar),
            Some(Reason::Unlock)
        );
        assert_eq!(
            reason_for(WM_WTSSESSION_CHANGE, 0x7, taskbar),
            None,
            "locking"
        );
        assert_eq!(
            reason_for(WM_WTSSESSION_CHANGE, WTS_REMOTE_CONNECT, taskbar),
            Some(Reason::SessionChange)
        );
        assert_eq!(
            reason_for(WM_DISPLAYCHANGE, 32, taskbar),
            Some(Reason::DisplayChange)
        );
        assert_eq!(
            reason_for(taskbar, 0, taskbar),
            Some(Reason::ExplorerRestart)
        );
        assert_eq!(reason_for(0, 0, 0), None);
    }

    #[test]
    fn only_the_regular_refresh_is_silent() {
        assert_eq!(Reason::Timer.log(), None);
        assert!(
            !Reason::Timer.resets_keys(),
            "a refresh must not break a double press in progress"
        );
        for r in [
            Reason::HookSilent,
            Reason::Resume,
            Reason::Unlock,
            Reason::SessionChange,
            Reason::DisplayChange,
            Reason::ExplorerRestart,
        ] {
            assert!(r.log().is_some(), "{r:?}");
        }
        assert!(Reason::Unlock.resets_keys() && Reason::Resume.resets_keys());
    }
}
