use crate::desktop::shortcut;
use crate::external::todoist::auth;
use crate::shared::environment;
use crate::shared::error::AppSerializableResult;
use crate::shared::metadata::{APP_ID, APP_TITLE};
use crate::shared::state::AppState;
use anyhow::{format_err, Context};
use std::borrow::Cow;
use std::env;
use std::process::Command;
use tauri::{AppHandle, State};

/// Checks if the application is running in debug mode.
#[tauri::command]
pub fn is_debug_mode() -> bool {
    cfg!(debug_assertions)
}

/// Checks if the current environment is Linux.
#[tauri::command]
pub fn is_os_linux() -> bool {
    cfg!(target_os = "linux")
}

/// Checks if the current desktop session is Wayland.
#[tauri::command]
pub fn is_wayland_session() -> bool {
    environment::is_running_on_wayland()
}

/// Checks if the application is running as an AppImage.
#[tauri::command]
pub fn is_running_as_appimage() -> bool {
    environment::is_running_as_appimage()
}

/// Checks if the application is running as a Flatpak.
#[tauri::command]
pub fn is_running_as_flatpak() -> bool {
    environment::is_running_as_flatpak()
}

/// Initiates the Todoist authentication flow.
#[tauri::command]
pub async fn start_authentication(
    app_handle: AppHandle,
    app_state: State<'_, AppState>,
) -> AppSerializableResult<()> {
    auth::start_authentication(&app_handle, &app_state).map_err(Into::into)
}

/// Returns a valid Todoist access token, refreshing it first if it is about to
/// expire.
#[tauri::command]
pub async fn get_todoist_access_token(app_handle: AppHandle) -> AppSerializableResult<String> {
    auth::get_valid_access_token(&app_handle)
        .await
        .map_err(Into::into)
}

/// Forces a refresh of the Todoist access token. Called by the frontend when an
/// API request fails with 401 (expired access token).
#[tauri::command]
pub async fn refresh_todoist_access_token(app_handle: AppHandle) -> AppSerializableResult<()> {
    auth::refresh_stored_token(&app_handle)
        .await
        .map_err(Into::into)
}

/// Returns the accelerator string for the global shortcut.
#[tauri::command]
pub fn get_global_shortcut() -> String {
    shortcut::get_global_shortcut_accelerator()
}

#[tauri::command]
pub fn get_quick_add_command() -> String {
    let quick_add_command_argument = "--quick-add";
    let quick_add_command_base = if environment::is_running_as_appimage() {
        "<AppImage path>"
    } else if environment::is_running_as_flatpak() {
        "flatpak run me.ariyadey.capturist"
    } else {
        "capturist"
    };
    format!("{quick_add_command_base} {quick_add_command_argument}")
}

/// Sends a desktop notification using `notify-send`.
///
/// This command is only available on Linux systems with `notify-send` installed.
/// It sends a notification with a specified title and body, and sets the application name.
///
/// Note: The Tauri notifications plugin is not used due to an issue where it
/// does not open notifications on newer Gnome versions
///
/// See: https://github.com/tauri-apps/plugins-workspace/issues/2566
///
/// TODO: Replace this implementation with Tauri Notification plugin after the issue got resolved,
/// and ensure notifications remain transient on Flatpak as well.
#[tauri::command]
pub fn send_notification(title: &str, body: &str) -> AppSerializableResult<()> {
    let flatpak_id = env::var("FLATPAK_ID").ok();
    let desktop_entry = resolve_notification_desktop_entry(
        flatpak_id.as_deref(),
        environment::is_running_as_snap(),
    );

    build_notify_send_command(title, body, &desktop_entry)
        .status()
        .context("Failed to execute notify-send command")
        .and_then(|status| {
            if status.success() {
                Ok(())
            } else {
                Err(format_err!(
                    "notify-send command failed with status: {status:#?}"
                ))
            }
        })
        .map_err(Into::into)
}

/// Resolves the `desktop-entry` hint value for `notify-send` based on runtime packaging.
///
/// - **Flatpak:** uses `$FLATPAK_ID` (matches `<app-id>.desktop`).
/// - **Snap:** uses `APP_ID` (`capturist`); `libnotify` prepends `${SNAP_NAME}_` so the host
///   receives `capturist_capturist` instead of a UUID-suffixed systemd scope name derived from
///   `/proc/self/cgroup` in `libnotify` 0.8.3 on `core24`.
/// - **Native (`.deb`/`.rpm`):** uses `APP_TITLE` (matches `Capturist.desktop`).
fn resolve_notification_desktop_entry(
    flatpak_id: Option<&str>,
    is_snap: bool,
) -> Cow<'static, str> {
    if let Some(id) = flatpak_id.filter(|id| !id.is_empty()) {
        Cow::Owned(id.to_owned())
    } else if is_snap {
        Cow::Borrowed(APP_ID)
    } else {
        Cow::Borrowed(APP_TITLE)
    }
}

/// Builds the `notify-send` invocation for desktop notifications.
///
/// Sets `NOTIFY_IGNORE_PORTAL=1` so `libnotify` talks directly to `org.freedesktop.Notifications`
/// inside Flatpak instead of the v1 notification portal, which drops `--hint=int:transient:1`,
/// and sets an explicit `desktop-entry` hint so the desktop shell resolves the application icon.
fn build_notify_send_command(title: &str, body: &str, desktop_entry: &str) -> Command {
    let mut command = Command::new("notify-send");
    command
        .env("NOTIFY_IGNORE_PORTAL", "1")
        .arg(title)
        .arg(body)
        .arg("--app-name")
        .arg(APP_ID)
        .arg("--hint=int:transient:1")
        .arg(format!("--hint=string:desktop-entry:{desktop_entry}"));
    command
}

#[cfg(test)]
mod tests {
    use super::{build_notify_send_command, resolve_notification_desktop_entry};
    use crate::shared::metadata::{APP_ID, APP_TITLE};
    use std::ffi::OsStr;

    #[test]
    fn desktop_entry_resolves_per_packaging_format() {
        assert_eq!(
            resolve_notification_desktop_entry(Some("me.ariyadey.capturist"), false),
            "me.ariyadey.capturist"
        );
        assert_eq!(resolve_notification_desktop_entry(None, true), APP_ID);
        assert_eq!(resolve_notification_desktop_entry(Some(""), true), APP_ID);
        assert_eq!(resolve_notification_desktop_entry(None, false), APP_TITLE);
        assert_eq!(
            resolve_notification_desktop_entry(Some(""), false),
            APP_TITLE
        );
    }

    #[test]
    fn notify_send_command_sets_hints_and_bypasses_portal() {
        let command =
            build_notify_send_command("Task added", "https://app.todoist.com/task/1", APP_ID);

        assert_eq!(command.get_program(), OsStr::new("notify-send"));
        let args: Vec<&OsStr> = command.get_args().collect();
        assert_eq!(
            args,
            vec![
                OsStr::new("Task added"),
                OsStr::new("https://app.todoist.com/task/1"),
                OsStr::new("--app-name"),
                OsStr::new(APP_ID),
                OsStr::new("--hint=int:transient:1"),
                OsStr::new("--hint=string:desktop-entry:capturist"),
            ]
        );
        let envs: Vec<(&OsStr, Option<&OsStr>)> = command.get_envs().collect();
        assert!(envs.contains(&(OsStr::new("NOTIFY_IGNORE_PORTAL"), Some(OsStr::new("1")))));
    }
}
