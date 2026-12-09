//! Self-update from GitHub Releases (`latest.json`, signed with the Tauri updater key).
//!
//! One check 10 s after start, then every 15 minutes by the wall clock (a PC that slept checks on waking, a failed
//! check is retried 5 minutes later), plus « Check for updates » in Settings. A newer
//! release is downloaded and kept; the user installs it with « Restart to update » (a toast and
//! Settings › General offer it). Installing restores the native taskbar first (invariant 2), then
//! the passive NSIS installer replaces the exe and relaunches lucent.
//! The background check never runs from a dev / cargo build (`debug_assertions`).

use std::time::{Duration, SystemTime};

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::AppState;
use crate::win32::taskbar::{self, TaskbarMode};
use crate::win32::window_manager;

const FIRST_CHECK: Duration = Duration::from_secs(10);
const EVERY: Duration = Duration::from_secs(15 * 60);
const TICK: Duration = Duration::from_secs(5 * 60);

/// The downloaded release waiting for « Restart to update ».
static READY: Lazy<Mutex<Option<(Update, Vec<u8>)>>> = Lazy::new(|| Mutex::new(None));

pub fn start(app: AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        // Wall clock, not the sleep timer: a timer can stall while the PC sleeps, and the toast then only came when
        // Settings ran its own check.
        let mut last_ok: Option<SystemTime> = None;
        loop {
            if due(last_ok, SystemTime::now()) {
                match find(&app).await {
                    // Downloaded: nothing more to check until « Restart to update ».
                    Ok(Some(_)) => return,
                    Ok(None) => last_ok = Some(SystemTime::now()),
                    Err(err) => crate::win32::exit_log(&format!("update check failed: {err}")),
                }
            }
            tokio::time::sleep(TICK).await;
        }
    });
}

/// A check is due when none succeeded yet or the last one is `EVERY` old (a clock set back counts as due).
fn due(last_ok: Option<SystemTime>, now: SystemTime) -> bool {
    last_ok.is_none_or(|t| now.duration_since(t).map_or(true, |d| d >= EVERY))
}

/// The version ready to install, downloading it first when GitHub has a newer one.
pub async fn find(app: &AppHandle) -> tauri_plugin_updater::Result<Option<String>> {
    if let Some((update, _)) = READY.lock().as_ref() {
        return Ok(Some(update.version.clone()));
    }
    let updater = app.updater_builder().on_before_exit(crate::win32::taskbar::restore_for_exit).build()?;
    let Some(update) = updater.check().await? else { return Ok(None) };
    let bytes = update.download(|_, _| {}, || {}).await?;
    let version = update.version.clone();
    crate::win32::exit_log(&format!("update: {version} downloaded"));
    *READY.lock() = Some((update, bytes));
    let _ = app.emit("update:ready", &version);
    Ok(Some(version))
}

/// Runs the installer, which exits winglass and starts the new version.
pub fn install(app: &AppHandle) -> Result<(), String> {
    let Some((update, bytes)) = READY.lock().take() else { return Err("no update ready".into()) };
    crate::win32::exit_log(&format!("update: installing {}", update.version));
    let result = update.install(bytes).map_err(|e| e.to_string());
    if result.is_err() && taskbar::quitting() {
        // The installer never took over (an antivirus blocked it...) and Lucent keeps running: hand the taskbar
        // back to the user's mode instead of leaving Windows' bar out next to the dock.
        taskbar::cancel_quit();
        let mode = app.state::<AppState>().settings.read().taskbar_mode.clone();
        taskbar::apply(TaskbarMode::parse(&mode));
        window_manager::layout_windows(app);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_after_every_or_clock_back() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert!(due(None, t));
        assert!(!due(Some(t), t + Duration::from_secs(60)));
        assert!(due(Some(t), t + EVERY));
        assert!(due(Some(t), t - Duration::from_secs(60)));
    }
}
