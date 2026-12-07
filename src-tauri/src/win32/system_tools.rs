//! Quick system tools of the Lucent menu: Windows light / dark theme, recycle bin, keep awake, screenshot.
//! Ported from the awizzz/WinGlass fork (`system_tiles.rs`).

use std::sync::mpsc::{self, Sender};

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::Serialize;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW};
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE};
use windows::core::{PCWSTR, w};

const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemTools {
    /// Apps use the dark theme (`AppsUseLightTheme` = 0).
    pub dark_theme: bool,
    pub keep_awake: bool,
    /// Items in every drive's recycle bin (-1: unknown).
    pub recycle_items: i64,
}

pub fn status() -> SystemTools {
    SystemTools { dark_theme: !theme_is_light(), keep_awake: AWAKE.lock().is_some(), recycle_items: recycle_items() }
}

fn theme_is_light() -> bool {
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    let _ = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, PERSONALIZE, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut value as *mut u32 as *mut _), Some(&mut size))
    };
    value != 0
}

/// Apps and the system (taskbar, Start) both follow the switch, as in Settings › Personalization › Colors.
pub fn set_dark_theme(dark: bool) -> Result<(), String> {
    let value = u32::from(!dark);
    for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PERSONALIZE, name, REG_DWORD.0, Some(&value as *const u32 as *const _), size_of::<u32>() as u32) }
            .ok()
            .map_err(|e| format!("the theme could not be changed ({e})"))?;
    }
    // Explorer, Settings and every app listening repaint on this broadcast.
    unsafe {
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_ABORTIFHUNG, 2000, None);
    }
    Ok(())
}

fn recycle_items() -> i64 {
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    match unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) } {
        Ok(()) => info.i64NumItems,
        Err(_) => -1,
    }
}

/// Empty every drive's bin. Windows asks for confirmation itself.
pub fn empty_recycle_bin() -> Result<(), String> {
    match unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), 0) } {
        Ok(()) => Ok(()),
        // E_UNEXPECTED: already empty; ERROR_CANCELLED: the user said no to Windows' confirmation.
        Err(e) if matches!(e.code().0 as u32, 0x8000_FFFF | 0x8007_04C7) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Windows' screen snip (the same as Win+Shift+S).
pub fn screenshot() -> Result<(), String> {
    super::apps_enum::shell_open("ms-screenclip:", None)
}

/// While on, a parked thread holds "system and display required": no sleep, no screen off. Until Lucent quits.
static AWAKE: Lazy<Mutex<Option<Sender<()>>>> = Lazy::new(|| Mutex::new(None));

pub fn set_keep_awake(on: bool) -> bool {
    let mut awake = AWAKE.lock();
    if on && awake.is_none() {
        let (tx, rx) = mpsc::channel::<()>();
        let started = std::thread::Builder::new().name("lucent-keep-awake".into()).spawn(move || {
            // The state belongs to this thread: it lasts until the thread resets it or exits.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
            let _ = rx.recv();
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        });
        if started.is_ok() {
            *awake = Some(tx);
        }
    } else if !on && let Some(tx) = awake.take() {
        let _ = tx.send(());
    }
    awake.is_some()
}
