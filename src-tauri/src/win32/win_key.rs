//! « La touche Windows ouvre le menu Lucent » (`winKeyMenu`) / « … la recherche » (`winKeySearch`): a
//! `WH_KEYBOARD_LL` hook on its own thread turns every *lone* Windows key press-and-release into a toggle of Lucent's
//! Start menu (or search) instead of Windows' Start (`winkey:press`; the menu wins when both are on). Press 1 opens
//! it, press 2 closes it, press 3 opens it again: the dock flips its own open state, so a menu closed by a click
//! outside or Esc is never out of step. Windows Start never opens from a lone press.
//! The Win key press is held back until it is clear what it is for: released alone, Windows never saw it, so Start
//! cannot open (masking the release behind another key, vk 0xE8 or Ctrl, did not stop the Windows 11 shell); any
//! other key first (Win+E, Win+Shift+S…), and the held Win press is injected right there, inside the hook, before
//! that key goes on, so every shortcut still works. Injected events (ours included) are never looked at.
//! Start keeps working whenever the hook is absent or steps aside: setting off, no Start button / Search widget on
//! the dock (the dock decides, `set_win_key_search`), app quit (unhooked at exit, and Windows drops LL hooks with
//! the process), the dock hidden behind a fullscreen app, or an elevated foreground window (UIPI would drop the
//! replayed Win press there). Ctrl+Alt+Shift+R and the tray menu stay the escapes if the dock stops answering.
//!
//! **The hook lives in a helper process** (`lucent.exe --lucent-winkey`, no window, exits with Lucent): Windows
//! never calls a low-level keyboard hook of the process that owns the foreground window (measured 2026-12-04: with
//! the dock focused our in-process hook saw no Win press, another process's hook saw it), so the press that should
//! close the open menu went to Windows Start. The helper posts each toggle to the dock process's `lucent-winkey`
//! thread, which brings the dock forward and emits `winkey:press`.
//!
//! **Win+1 … Win+0** (`appHotkeys`) use the same held-back press: a digit pressed while Win is ours (no Shift, Ctrl
//! or Alt) is swallowed and the dock clicks that app (`dock:app-hotkey`), as on the Windows taskbar; Windows sees
//! neither key. With only the digits wanted (Lucent menu off), a lone Win tap is replayed whole, so Start opens.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};

use once_cell::sync::OnceCell;
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Accessibility::HWINEVENTHOOK;

/// What the hook does with one key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    /// A Win press (or its auto-repeat) held back: Windows does not see it.
    Swallow,
    /// First other key while Win is held back: inject the Win press, then let this key through.
    ReplayWin,
    /// The release of a lone Win press Windows never saw: swallowed, the Lucent menu toggles.
    Toggle,
    /// Win + digit: swallowed, the dock opens its app at this position (0 = first, 9 = the `0` key).
    AppKey(u8),
    /// The release of a lone Win press held back for the digits only: inject a whole Win tap (Start opens).
    ReplayTap,
}

/// What the hook may do with a held-back Win press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keys {
    /// A lone tap toggles the Lucent menu (otherwise it is replayed to Windows).
    pub toggle: bool,
    /// Digit keys open dock apps (false while Shift, Ctrl or Alt is held).
    pub digits: bool,
}

/// Dock position for a digit key: 1 → 0, …, 9 → 8, 0 → 9.
pub fn slot(vk: u32) -> Option<u8> {
    match vk {
        0x30 => Some(9),
        0x31..=0x39 => Some((vk - 0x31) as u8),
        _ => None,
    }
}

pub const VK_LWIN: u32 = 0x5B;
pub const VK_RWIN: u32 = 0x5C;

/// Pure lone-Win state machine (unit tested). `down` = the Win vk held (0: none), `chord` = Windows has that
/// Win press (replayed for a shortcut, or never held back), so its release is Windows' too. `take_over`, read
/// only on a fresh Win press: the hook may hold it back.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WinKey {
    pub down: u32,
    pub chord: bool,
    /// A Win+digit was handled during this press: its release is nobody's.
    pub used: bool,
    /// The digit held for that shortcut (its auto-repeat and release are swallowed too).
    pub digit: u32,
}

impl WinKey {
    /// `key_with` for the lone-Win menu alone (the tests' shorthand).
    #[cfg(test)]
    pub fn key(self, vk: u32, pressed: bool, take_over: bool) -> (WinKey, Verdict) {
        self.key_with(vk, pressed, take_over, Keys { toggle: true, digits: false })
    }

    pub fn key_with(self, vk: u32, pressed: bool, take_over: bool, keys: Keys) -> (WinKey, Verdict) {
        let is_win = vk == VK_LWIN || vk == VK_RWIN;
        if is_win && pressed && self.down == 0 {
            // A new press: `chord` resets here only, never on auto-repeat.
            return (WinKey { down: vk, chord: !take_over, ..WinKey::default() }, if take_over { Verdict::Swallow } else { Verdict::Pass });
        }
        if is_win && self.down == vk {
            return match (pressed, self.chord) {
                (true, false) => (self, Verdict::Swallow), // auto-repeat, still held back
                (true, true) => (self, Verdict::Pass),
                (false, false) if self.used => (WinKey::default(), Verdict::Swallow),
                (false, false) if keys.toggle => (WinKey::default(), Verdict::Toggle),
                (false, false) => (WinKey::default(), Verdict::ReplayTap),
                (false, true) => (WinKey::default(), Verdict::Pass),
            };
        }
        if self.down != 0 && !self.chord {
            if let Some(index) = slot(vk).filter(|_| keys.digits || self.digit == vk) {
                return match (pressed, self.digit == vk) {
                    (true, true) => (self, Verdict::Swallow), // auto-repeat
                    (true, false) => (WinKey { used: true, digit: vk, ..self }, Verdict::AppKey(index)),
                    (false, true) => (WinKey { digit: 0, ..self }, Verdict::Swallow),
                    (false, false) => (self, Verdict::Pass),
                };
            }
        }
        // Any other key (or the other Win key) pressed while Win is held back: a shortcut.
        if pressed && self.down != 0 && !self.chord {
            return (WinKey { chord: true, ..self }, Verdict::ReplayWin);
        }
        (self, Verdict::Pass)
    }

    /// One hook event: injected ones (our replayed Win press and VK_MASK tap, other apps' SendInput) pass untouched.
    pub fn event(self, vk: u32, pressed: bool, flags: u32, take_over: bool, keys: Keys) -> (WinKey, Verdict) {
        use windows::Win32::UI::WindowsAndMessaging::LLKHF_INJECTED;
        if flags & LLKHF_INJECTED.0 != 0 {
            return (self, Verdict::Pass);
        }
        self.key_with(vk, pressed, take_over, keys)
    }
}

/// `dwExtraInfo` on our own injected events (the hook skips every injected event anyway).
const OWN_INPUT: usize = 0x5747_4C53; // "WGLS"
/// Unassigned key tapped before the dock takes the foreground (Windows lets the sender of the last input do it).
const VK_MASK: u16 = 0xE8;
/// Helper -> the dock process's `lucent-winkey` thread: a lone Win press, toggle the menu.
const WM_OPEN_SEARCH: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 0x31;
/// Helper -> the dock process's `lucent-winkey` thread: Win + digit, `wParam` = the dock position.
const WM_APP_KEY: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 0x34;
/// Re-register the hook so it is called first again (posted 150 ms after a foreground change).
const WM_REHOOK: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 0x33;
/// Delays between a foreground change and the re-registrations: WebView2 installs its hook as it takes focus,
/// sometimes a few hundred ms late.
const REHOOK_DELAYS: [u64; 2] = [150, 600];

/// Command-line flag of the helper process: `--lucent-winkey <dock process thread id> <dock hwnd> <dock pid> <flags>`
/// (`FLAG_MENU` | `FLAG_DIGITS`).
pub const WINKEY_FLAG: &str = "--lucent-winkey";

/// Helper: foreground changed. Windows calls the most recently installed low-level keyboard hook first, and a
/// focused WebView2 (the dock with the Lucent menu open) installs its own, which took the Windows key before ours.
/// Re-registering ours after each foreground change keeps it first.
unsafe extern "system" fn foreground_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    let tid = HOOK_THREAD.load(Ordering::SeqCst);
    let _ = std::thread::Builder::new().name("lucent-winkey-rehook".into()).spawn(move || {
        let mut slept = 0;
        for at in REHOOK_DELAYS {
            std::thread::sleep(std::time::Duration::from_millis(at - slept));
            slept = at;
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(tid, WM_REHOOK, WPARAM(0), LPARAM(0));
            }
        }
    });
}

/// Dock process: its `lucent-winkey` thread. Helper: the hook thread.
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
/// `HOOK_THREAD` while a helper thread starts: this bit plus a start number, so a thread whose start was
/// superseded (stopped or restarted with other flags before it got going) sees its marker gone and returns.
const STARTING_BIT: u32 = 0x8000_0000;
static STARTS: AtomicU32 = AtomicU32::new(0);
/// Helper: the dock process's thread that toggles the menu.
static TARGET_THREAD: AtomicU32 = AtomicU32::new(0);
/// `WinKey`, lock-free: only the helper's hook thread touches them.
static WIN_DOWN: AtomicU32 = AtomicU32::new(0);
static WIN_CHORD: AtomicBool = AtomicBool::new(false);
static WIN_USED: AtomicBool = AtomicBool::new(false);
static WIN_DIGIT: AtomicU32 = AtomicU32::new(0);
/// Helper: what it was started for. Dock process: what the running helper was started for.
static FLAGS: AtomicU32 = AtomicU32::new(0);
const FLAG_MENU: u32 = 1;
const FLAG_DIGITS: u32 = 2;
/// Dock process: who wants the hook (the Start button / Search widget, the app list).
static WANT_MENU: AtomicBool = AtomicBool::new(false);
static WANT_DIGITS: AtomicBool = AtomicBool::new(false);
static DOCK: AtomicIsize = AtomicIsize::new(0);
static APP: OnceCell<AppHandle> = OnceCell::new();
/// Dock process: lone Win presses handed to the dock page (`winkey:press` carries the number), and the last it answered.
static PRESSES: AtomicU64 = AtomicU64::new(0);
static ANSWERED: AtomicU64 = AtomicU64::new(0);
/// A dock page that has not answered a press after this long is gone (renderer crashed or hung).
const ANSWER_WAIT: std::time::Duration = std::time::Duration::from_millis(1500);
const VK_CONTROL: u16 = 0x11;
const VK_ESCAPE: u16 = 0x1B;

/// The lone Windows key toggles the Lucent menu (`Some(dock)`) or not (`None`).
pub fn set_enabled(app: &AppHandle, dock: Option<HWND>) {
    WANT_MENU.store(dock.is_some(), Ordering::SeqCst);
    apply(app, dock);
}

/// Win+1 … Win+0 open the dock's apps (`Some(dock)`) or are left to Windows (`None`).
pub fn set_app_keys(app: &AppHandle, dock: Option<HWND>) {
    WANT_DIGITS.store(dock.is_some(), Ordering::SeqCst);
    apply(app, dock);
}

/// Quit: Windows gets its keys back at once.
pub fn stop(app: &AppHandle) {
    WANT_MENU.store(false, Ordering::SeqCst);
    WANT_DIGITS.store(false, Ordering::SeqCst);
    apply(app, None);
}

/// Start, restart (other flags) or stop the helper process to match what is wanted. The helper is killed by the
/// thread that started it, and exits on its own when Lucent does.
fn apply(app: &AppHandle, dock: Option<HWND>) {
    use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
    let _ = APP.set(app.clone());
    if let Some(dock) = dock {
        DOCK.store(dock.0 as isize, Ordering::SeqCst);
    }
    let flags = if WANT_MENU.load(Ordering::SeqCst) { FLAG_MENU } else { 0 } | if WANT_DIGITS.load(Ordering::SeqCst) { FLAG_DIGITS } else { 0 };
    let running = HOOK_THREAD.load(Ordering::SeqCst) != 0;
    if running && FLAGS.load(Ordering::SeqCst) == flags {
        return;
    }
    let dock = DOCK.load(Ordering::SeqCst);
    if flags == 0 || dock == 0 || running {
        let tid = HOOK_THREAD.swap(0, Ordering::SeqCst);
        if tid != 0 && tid & STARTING_BIT == 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if flags == 0 || dock == 0 {
            return;
        }
    }
    FLAGS.store(flags, Ordering::SeqCst);
    let marker = STARTING_BIT | (STARTS.fetch_add(1, Ordering::SeqCst).wrapping_add(1) & !STARTING_BIT);
    if HOOK_THREAD.compare_exchange(0, marker, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new().name("lucent-winkey".into()).spawn(move || unsafe {
        use std::os::windows::process::CommandExt;
        use windows::Win32::System::Threading::{CREATE_NO_WINDOW, DETACHED_PROCESS, GetCurrentThreadId};
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, TranslateMessage, WM_USER};
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        let tid = GetCurrentThreadId();
        if HOOK_THREAD.compare_exchange(marker, tid, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return; // stopped or restarted before it started
        }
        let helper = std::env::current_exe().and_then(|exe| {
            std::process::Command::new(exe)
                .args([WINKEY_FLAG.to_string(), tid.to_string(), dock.to_string(), std::process::id().to_string(), flags.to_string()])
                .creation_flags(CREATE_NO_WINDOW.0 | DETACHED_PROCESS.0)
                .spawn()
        });
        match helper {
            Ok(mut helper) => {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    if msg.message == WM_OPEN_SEARCH {
                        let _ = std::thread::Builder::new().name("lucent-winkey-open".into()).spawn(open_search);
                        continue;
                    }
                    if msg.message == WM_APP_KEY {
                        // The user pressed a key, not in our process: tap the unassigned key so the app can be
                        // brought to the front (Windows lets the sender of the last input do it).
                        send(&[(VK_MASK, 0, false, false), (VK_MASK, 0, true, false)]);
                        if let Some(app) = APP.get() {
                            let _ = app.emit("dock:app-hotkey", msg.wParam.0 as u8);
                        }
                        continue;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                // Windows drops the helper's hook with its process: Start is back at once.
                let _ = helper.kill();
                let _ = helper.wait();
            }
            Err(err) => eprintln!("[lucent] could not start the Windows key helper: {err}"),
        }
        let _ = HOOK_THREAD.compare_exchange(tid, 0, Ordering::SeqCst, Ordering::SeqCst);
    });
    if spawned.is_err() {
        HOOK_THREAD.store(0, Ordering::SeqCst);
    }
}

/// Helper process entry point (`args` = what follows `WINKEY_FLAG`). Hooks the keyboard until Lucent exits.
pub fn run_helper(args: &[String]) {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{GetCurrentThreadId, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, SetWindowsHookExW, TranslateMessage,
        UnhookWindowsHookEx, WH_KEYBOARD_LL, WINEVENT_OUTOFCONTEXT, WM_USER,
    };
    let num = |i: usize| args.get(i).and_then(|a| a.parse::<i64>().ok());
    let (Some(target), Some(dock), Some(pid)) = (num(0), num(1), num(2)) else { return };
    FLAGS.store(num(3).unwrap_or(FLAG_MENU as i64) as u32, Ordering::SeqCst);
    unsafe {
        // Lucent gone (quit, crash, hard kill): so is the hook.
        let Ok(lucent) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid as u32) else { return };
        let lucent = lucent.0 as isize;
        let _ = std::thread::Builder::new().name("lucent-winkey-watch".into()).spawn(move || {
            WaitForSingleObject(windows::Win32::Foundation::HANDLE(lucent as *mut core::ffi::c_void), INFINITE);
            std::process::exit(0);
        });
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        HOOK_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        TARGET_THREAD.store(target as u32, Ordering::SeqCst);
        DOCK.store(dock as isize, Ordering::SeqCst);
        // Out of context: posted to this thread's queue, Lucent's own windows included.
        let events = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(foreground_changed), 0, 0, WINEVENT_OUTOFCONTEXT);
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let Ok(mut hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), Some(instance.into()), 0) else { return };
        // This thread must stay free to answer the hook at once: Windows skips (and then drops) a busy one.
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_REHOOK {
                // New hook first, then drop the old one: no gap where the key would reach Windows.
                if let Ok(fresh) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), Some(instance.into()), 0) {
                    let _ = UnhookWindowsHookEx(hook);
                    hook = fresh;
                }
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(hook);
        let _ = UnhookWinEvent(events);
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, PostThreadMessageW, WM_KEYDOWN, WM_SYSKEYDOWN};
    if code == HC_ACTION as i32 {
        let info = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        let pressed = matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let is_win = info.vkCode == VK_LWIN || info.vkCode == VK_RWIN;
        let state = WinKey {
            down: WIN_DOWN.load(Ordering::SeqCst),
            chord: WIN_CHORD.load(Ordering::SeqCst),
            used: WIN_USED.load(Ordering::SeqCst),
            digit: WIN_DIGIT.load(Ordering::SeqCst),
        };
        let flags = FLAGS.load(Ordering::SeqCst);
        let keys = Keys { toggle: flags & FLAG_MENU != 0, digits: flags & FLAG_DIGITS != 0 && !modifier_held() };
        // Only a fresh Win press asks whether the hook may take over (the checks open a process handle).
        let fresh = info.flags.0 & LLKHF_INJECTED.0 == 0 && is_win && pressed && state.down == 0;
        let take_over = fresh && can_take_over();
        let (next, verdict) = state.event(info.vkCode, pressed, info.flags.0, take_over, keys);
        WIN_DOWN.store(next.down, Ordering::SeqCst);
        WIN_CHORD.store(next.chord, Ordering::SeqCst);
        WIN_USED.store(next.used, Ordering::SeqCst);
        WIN_DIGIT.store(next.digit, Ordering::SeqCst);
        #[cfg(debug_assertions)]
        if is_win || verdict != Verdict::Pass {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("lucent-winkey-probe.log")) {
                let fg = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }.0 as isize;
                let _ = writeln!(f, "{:?} helper vk {:#x} down {pressed} fresh {fresh} take_over {take_over} fg {fg:#x} -> {verdict:?}", std::time::SystemTime::now(), info.vkCode);
            }
        }
        match verdict {
            Verdict::Pass => {}
            Verdict::Swallow => return LRESULT(1),
            // Injected from inside the hook, so Windows has the Win press before this key; the injected
            // event comes back through this hook flagged LLKHF_INJECTED and passes.
            Verdict::ReplayWin => send(&[(state.down as u16, 0, false, true)]),
            Verdict::Toggle => {
                // Never block here: a posted message to the dock process, which does the work on a short thread.
                let tid = TARGET_THREAD.load(Ordering::SeqCst);
                let _ = unsafe { PostThreadMessageW(tid, WM_OPEN_SEARCH, WPARAM(0), LPARAM(0)) };
                return LRESULT(1);
            }
            Verdict::AppKey(index) => {
                let tid = TARGET_THREAD.load(Ordering::SeqCst);
                let _ = unsafe { PostThreadMessageW(tid, WM_APP_KEY, WPARAM(index as usize), LPARAM(0)) };
                return LRESULT(1);
            }
            Verdict::ReplayTap => {
                let vk = state.down as u16;
                send(&[(vk, 0, false, true), (vk, 0, true, true)]);
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// Shift, Ctrl or Alt held: Win+Shift+digit and the like stay Windows' shortcuts.
fn modifier_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
    [VK_SHIFT, VK_CONTROL, VK_MENU].iter().any(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000 != 0)
}

/// Not over a fullscreen app (the dock is hidden there, `SW_HIDE`: Start as usual), and only when our replayed
/// Win press can reach the foreground window (UIPI drops input into an elevated one).
fn can_take_over() -> bool {
    let dock = HWND(DOCK.load(Ordering::SeqCst) as *mut core::ffi::c_void);
    unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(dock) }.as_bool()
        && !native_start_open()
        && foreground_accepts_input()
}

/// Windows' own Start (opened by a Win press over a fullscreen app, which also brings the dock back) is in front:
/// that press belongs to Windows, which closes Start, so both menus never show at once.
fn native_start_open() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        ok && is_start_host(&String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Windows 11 Start shows as SearchHost (its search box), Windows 10 as StartMenuExperienceHost.
fn is_start_host(path: &str) -> bool {
    let exe = path.rsplit('\\').next().unwrap_or(path).to_ascii_lowercase();
    exe == "searchhost.exe" || exe == "startmenuexperiencehost.exe"
}

#[cfg(test)]
mod start_host_tests {
    #[test]
    fn start_hosts() {
        assert!(super::is_start_host(r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\SearchHost.exe"));
        assert!(super::is_start_host(r"C:\Windows\SystemApps\X\StartMenuExperienceHost.exe"));
        assert!(!super::is_start_host(r"C:\Program Files\Roblox\RobloxPlayerBeta.exe"));
    }
}

fn foreground_accepts_input() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe fn elevated(process: HANDLE) -> Option<bool> {
        let mut token = HANDLE::default();
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.ok()?;
        let mut info = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = unsafe { GetTokenInformation(token, TokenElevation, Some(&mut info as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut len) };
        let _ = unsafe { CloseHandle(token) };
        ok.ok().map(|_| info.TokenIsElevated != 0)
    }
    unsafe {
        if elevated(GetCurrentProcess()) == Some(true) {
            return true;
        }
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return true; // desktop / Start transition: nothing above us
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        // An elevated process's token cannot be opened from a normal one: that is the answer too.
        let answer = elevated(process) == Some(false);
        let _ = CloseHandle(process);
        answer
    }
}

fn send(keys: &[(u16, u16, bool, bool)]) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY};
    let inputs: Vec<INPUT> = keys
        .iter()
        .map(|&(vk, scan, up, ext)| {
            let mut flags = KEYBD_EVENT_FLAGS(0);
            if up {
                flags |= KEYEVENTF_KEYUP;
            }
            if ext {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: OWN_INPUT } },
            }
        })
        .collect();
    unsafe {
        SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

/// Give `hwnd` the keyboard: an unassigned key tap first (Windows lets the sender of the last input take the
/// foreground), then SetForegroundWindow. The lone Win key and Alt+Space use it for the dock.
pub fn take_foreground(hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
    send(&[(VK_MASK, 0, false, false), (VK_MASK, 0, true, false)]);
    unsafe {
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Off the hook thread, after a lone Win press-and-release that Windows never saw: the dock takes the foreground
/// and its menu toggles.
fn open_search() {
    let dock = DOCK.load(Ordering::SeqCst);
    if dock != 0 {
        take_foreground(HWND(dock as *mut core::ffi::c_void));
    }
    let Some(app) = APP.get() else { return };
    let press = PRESSES.fetch_add(1, Ordering::SeqCst) + 1;
    crate::diagnostics::action("winkey", "Win key: Lucent menu toggled");
    let _ = app.emit("winkey:press", press);
    std::thread::sleep(ANSWER_WAIT);
    if ANSWERED.load(Ordering::SeqCst) < press {
        // Nothing on screen takes the key (with the taskbar hidden, the PC had no Start at all): Windows gets it back
        // until the dock asks for it again, and Start opens for this press (Ctrl+Esc, injected, so no hook holds it).
        super::exit_log("the dock did not answer the Windows key: Start handed back to Windows");
        set_enabled(app, None);
        send(&[(VK_CONTROL, 0, false, false), (VK_ESCAPE, 0, false, false), (VK_ESCAPE, 0, true, false), (VK_CONTROL, 0, true, false)]);
    }
}

/// The dock page handled press `press` (`winkey_ack`).
/// Bug report: helper started, lone Win presses handed to the dock page and the last one it answered. The key state
/// itself (`WIN_DOWN` / `WIN_CHORD`) lives in the helper process.
pub fn diagnostics() -> serde_json::Value {
    serde_json::json!({ "helperRunning": HOOK_THREAD.load(Ordering::SeqCst) != 0, "presses": PRESSES.load(Ordering::SeqCst), "answered": ANSWERED.load(Ordering::SeqCst) })
}

pub fn answered(press: u64) {
    ANSWERED.fetch_max(press, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use Verdict::*;

    const A: u32 = 0x41;
    const E: u32 = 0x45;
    const S: u32 = 0x53;
    const SHIFT: u32 = 0xA0;

    /// Events through one machine (`take_over` always granted); the state is kept across calls.
    fn run_from(s: &mut WinKey, events: &[(u32, bool)]) -> Vec<Verdict> {
        events
            .iter()
            .map(|&(vk, down)| {
                let (next, v) = s.key(vk, down, true);
                *s = next;
                v
            })
            .collect()
    }

    fn run(events: &[(u32, bool)]) -> Vec<Verdict> {
        run_from(&mut WinKey::default(), events)
    }

    #[test]
    fn a_tap_toggles_and_windows_never_sees_it() {
        assert_eq!(run(&[(VK_LWIN, true), (VK_LWIN, false)]), [Swallow, Toggle]);
        assert_eq!(run(&[(VK_RWIN, true), (VK_RWIN, false)]), [Swallow, Toggle]);
        // Press 1 opens, press 2 closes, press 3 opens: every tap is a toggle, never a pass to Windows Start.
        let mut s = WinKey::default();
        let taps = run_from(&mut s, &[(VK_LWIN, true), (VK_LWIN, false), (VK_LWIN, true), (VK_LWIN, false), (VK_LWIN, true), (VK_LWIN, false)]);
        assert_eq!(taps, [Swallow, Toggle, Swallow, Toggle, Swallow, Toggle]);
        assert_eq!(s, WinKey::default());
    }

    #[test]
    fn auto_repeat_never_resets_the_chord() {
        assert_eq!(run(&[(VK_RWIN, true), (VK_RWIN, true), (VK_RWIN, true), (VK_RWIN, false)]), [Swallow, Swallow, Swallow, Toggle]);
        // Win held, E, then Win repeats: still a chord, so the release goes to Windows (no toggle).
        assert_eq!(run(&[(VK_LWIN, true), (E, true), (E, false), (VK_LWIN, true), (VK_LWIN, true), (VK_LWIN, false)]), [Swallow, ReplayWin, Pass, Pass, Pass, Pass]);
    }

    #[test]
    fn chords_replay_the_win_press_once_then_pass() {
        // Win+E, Win released last or first.
        assert_eq!(run(&[(VK_LWIN, true), (E, true), (E, false), (VK_LWIN, false)]), [Swallow, ReplayWin, Pass, Pass]);
        assert_eq!(run(&[(VK_LWIN, true), (E, true), (VK_LWIN, false), (E, false)]), [Swallow, ReplayWin, Pass, Pass]);
        // Win+Shift+S: the first other key replays Win, the rest pass.
        assert_eq!(run(&[(VK_LWIN, true), (SHIFT, true), (S, true), (S, false), (SHIFT, false), (VK_LWIN, false)]), [Swallow, ReplayWin, Pass, Pass, Pass, Pass]);
        // Shift held first, then Win+S (Win+Shift+S the other way round) and Ctrl+Win alone: Win is still ours.
        assert_eq!(run(&[(SHIFT, true), (VK_LWIN, true), (S, true), (S, false), (VK_LWIN, false), (SHIFT, false)]), [Pass, Swallow, ReplayWin, Pass, Pass, Pass]);
        // Both Win keys at once.
        assert_eq!(run(&[(VK_LWIN, true), (VK_RWIN, true), (VK_RWIN, false), (VK_LWIN, false)]), [Swallow, ReplayWin, Pass, Pass]);
        // A chord then a tap: the next press starts clean.
        assert_eq!(run(&[(VK_LWIN, true), (A, true), (A, false), (VK_LWIN, false), (VK_LWIN, true), (VK_LWIN, false)])[4..], [Swallow, Toggle]);
    }

    #[test]
    fn without_take_over_the_whole_press_is_windows() {
        let mut s = WinKey::default();
        let (s1, v1) = s.key(VK_LWIN, true, false);
        // `take_over` is only read on a fresh press: the repeat and the release follow the first answer.
        let (s2, v2) = s1.key(VK_LWIN, true, true);
        let (s3, v3) = s2.key(E, true, true);
        let (s4, v4) = s3.key(VK_LWIN, false, true);
        s = s4;
        assert_eq!([v1, v2, v3, v4], [Pass; 4]);
        assert_eq!(s, WinKey::default());
    }

    #[test]
    fn stray_events_are_untouched() {
        // Keys typed without Win, a key released while Win is held, a stray Win release.
        assert_eq!(run(&[(A, true), (A, false), (VK_LWIN, false)]), [Pass; 3]);
        assert_eq!(run(&[(A, true), (VK_LWIN, true), (A, false), (VK_LWIN, false)]), [Pass, Swallow, Pass, Toggle]);
    }

    #[test]
    fn injected_events_are_not_fed_to_the_machine() {
        use windows::Win32::UI::WindowsAndMessaging::LLKHF_INJECTED;
        // Our own replayed Win press (and the VK_MASK tap) cannot turn a held-back press into a chord.
        let feed = |s: &mut WinKey, vk: u32, down: bool, flags: u32| -> Verdict {
            let (next, v) = s.event(vk, down, flags, true, Keys { toggle: true, digits: false });
            *s = next;
            v
        };
        let mut s = WinKey::default();
        assert_eq!(feed(&mut s, VK_LWIN, true, 0), Swallow);
        assert_eq!(feed(&mut s, VK_MASK as u32, true, LLKHF_INJECTED.0), Pass);
        assert_eq!(feed(&mut s, VK_LWIN, true, LLKHF_INJECTED.0), Pass);
        assert_eq!(s, WinKey { down: VK_LWIN, ..WinKey::default() });
        assert_eq!(feed(&mut s, VK_LWIN, false, 0), Toggle);
        // Win+E with the replayed Win press coming back through the hook.
        assert_eq!(feed(&mut s, VK_LWIN, true, 0), Swallow);
        assert_eq!(feed(&mut s, E, true, 0), ReplayWin);
        assert_eq!(feed(&mut s, VK_LWIN, true, LLKHF_INJECTED.0), Pass);
        assert_eq!(feed(&mut s, VK_LWIN, false, 0), Pass);
    }

    const ONE: u32 = 0x31;
    const TWO: u32 = 0x32;
    const ZERO: u32 = 0x30;

    fn run_keys(keys: Keys, events: &[(u32, bool)]) -> Vec<Verdict> {
        let mut s = WinKey::default();
        events
            .iter()
            .map(|&(vk, down)| {
                let (next, v) = s.key_with(vk, down, true, keys);
                s = next;
                v
            })
            .collect()
    }

    #[test]
    fn digits_map_to_dock_positions() {
        assert_eq!([slot(ONE), slot(0x39), slot(ZERO), slot(A)], [Some(0), Some(8), Some(9), None]);
    }

    #[test]
    fn win_digit_opens_dock_apps_and_windows_sees_nothing() {
        let both = Keys { toggle: true, digits: true };
        // Win+1, with auto-repeat of the digit: one app, then the release toggles nothing.
        assert_eq!(run_keys(both, &[(VK_LWIN, true), (ONE, true), (ONE, true), (ONE, false), (VK_LWIN, false)]), [Swallow, AppKey(0), Swallow, Swallow, Swallow]);
        // Win held, 2 then 0: two apps.
        assert_eq!(run_keys(both, &[(VK_LWIN, true), (TWO, true), (TWO, false), (ZERO, true), (ZERO, false), (VK_LWIN, false)]), [Swallow, AppKey(1), Swallow, AppKey(9), Swallow, Swallow]);
        // Win released before the digit: the press is over, the digit's release passes.
        assert_eq!(run_keys(both, &[(VK_LWIN, true), (ONE, true), (VK_LWIN, false), (ONE, false)]), [Swallow, AppKey(0), Swallow, Pass]);
        // Win+1 then Win+E in the same press: E is still Windows' shortcut.
        assert_eq!(run_keys(both, &[(VK_LWIN, true), (ONE, true), (ONE, false), (E, true), (E, false), (VK_LWIN, false)]), [Swallow, AppKey(0), Swallow, ReplayWin, Pass, Pass]);
        // Shift held (digits off for this event): Win+Shift+1 is Windows'.
        let shifted = Keys { toggle: true, digits: false };
        assert_eq!(run_keys(shifted, &[(VK_LWIN, true), (ONE, true), (ONE, false), (VK_LWIN, false)]), [Swallow, ReplayWin, Pass, Pass]);
    }

    #[test]
    fn digits_only_replays_a_lone_tap_to_windows() {
        let digits = Keys { toggle: false, digits: true };
        assert_eq!(run_keys(digits, &[(VK_LWIN, true), (VK_LWIN, false)]), [Swallow, ReplayTap]);
        assert_eq!(run_keys(digits, &[(VK_LWIN, true), (TWO, true), (TWO, false), (VK_LWIN, false)]), [Swallow, AppKey(1), Swallow, Swallow]);
        assert_eq!(run_keys(digits, &[(VK_LWIN, true), (E, true), (E, false), (VK_LWIN, false)]), [Swallow, ReplayWin, Pass, Pass]);
    }
}
