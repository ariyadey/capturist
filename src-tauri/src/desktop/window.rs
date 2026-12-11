use crate::ipc;
use crate::shared::error::AppResult;
use anyhow::Context;
use ipc::events::CustomEvent;
use std::fmt;
use tauri::{
    AppHandle, Emitter, EventTarget, Listener, Manager, WebviewWindow, WebviewWindowBuilder,
};

/// Represents the different types of windows that can be opened in the application.
#[derive(Debug, Eq, PartialEq, Hash)]
enum WindowLabel {
    /// The Quick-Add window for adding tasks.
    QuickAdd,
    /// The Authentication window for logging into Todoist.
    Authentication,
}

impl fmt::Display for WindowLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WindowLabel::QuickAdd => write!(f, "quick-add"),
            WindowLabel::Authentication => write!(f, "authentication"),
        }
    }
}

impl From<&str> for WindowLabel {
    fn from(value: &str) -> Self {
        match value {
            "quick-add" => WindowLabel::QuickAdd,
            "authentication" => WindowLabel::Authentication,
            _ => panic!("Unknown window label: {}", value),
        }
    }
}

/// Sets up synchronization for the current window.
///
/// This function listens for the `Authentication` event and opens either
/// the Quick-Add dialog or the Authentication window based on the authentication status.
pub fn set_up_current_window_synchronization(app_handle: &AppHandle) {
    log::info!("Setting up current window synchronization...");

    let owned_app_handle = app_handle.to_owned();
    app_handle.listen(CustomEvent::Authentication.to_string(), move |event| {
        let _ = serde_json::from_str::<bool>(event.payload())
            .context("Failed to parse authentication status from event payload")
            .and_then(|authenticated| {
                if authenticated {
                    switch_to_quick_add_dialog(&owned_app_handle)
                } else {
                    switch_to_authentication_window(&owned_app_handle)
                }
            })
            .inspect_err(|e| log::error!("{e:?}"));
    });
}

/// Opens the Quick-Add dialog window.
///
/// If the Quick-Add window already exists, it is shown. Otherwise, a new one is created.
pub fn init_quick_add_dialog(app_handle: &AppHandle, minimize: bool) -> AppResult<()> {
    log::info!("Opening the Quick-Add dialog...");

    let window = app_handle
        .get_webview_window(&WindowLabel::QuickAdd.to_string())
        .ok_or(tauri::Error::WebviewNotFound)
        .or_else(|_| create_window(WindowLabel::QuickAdd, app_handle))?;
    window.set_resizable(false)?;
    if minimize {
        window.hide()?;
    } else {
        window.show()?;
        window.set_focus()?;
    }

    Ok(())
}

/// Opens the Authentication window.
///
/// If the Authentication window already exists, it is shown. Otherwise, a new one is created.
pub fn init_authentication_window(app_handle: &AppHandle, minimize: bool) -> AppResult<()> {
    log::info!("Opening the Authentication window...");

    let window = app_handle
        .get_webview_window(&WindowLabel::Authentication.to_string())
        .ok_or(tauri::Error::WebviewNotFound)
        .or_else(|_| create_window(WindowLabel::Authentication, app_handle))?;
    if minimize {
        window.hide()?;
    } else {
        window.show()?;
        window.set_focus()?;
    }

    Ok(())
}

/// Switches the application to the Quick-Add dialog.
///
/// This function destroys all existing webview windows except the Quick-Add dialog,
/// and then initializes and shows the Quick-Add dialog.
fn switch_to_quick_add_dialog(app_handle: &AppHandle) -> AppResult<()> {
    init_quick_add_dialog(app_handle, false)?;
    app_handle
        .webview_windows()
        .values()
        .filter(|w| w.label() != WindowLabel::QuickAdd.to_string())
        .try_for_each(|window| window.destroy())?;

    Ok(())
}

/// Switches the application to the Authentication window.
///
/// This function destroys all existing webview windows except the Authentication window,
/// and then initializes and shows the Authentication window.
fn switch_to_authentication_window(app_handle: &AppHandle) -> AppResult<()> {
    init_authentication_window(app_handle, false)?;
    app_handle
        .webview_windows()
        .to_owned()
        .values()
        .filter(|w| w.label() != WindowLabel::Authentication.to_string())
        .try_for_each(|window| window.destroy())?;

    Ok(())
}

/// Creates a new webview window based on the provided `WindowLabel`.
///
/// This function retrieves the window configuration from `tauri.conf.json` based on the
/// `WindowLabel` and builds a new `WebviewWindow`.
fn create_window(window_label: WindowLabel, app_handle: &AppHandle) -> AppResult<WebviewWindow> {
    log::info!("Creating a new webview window with label: {window_label:?}...",);

    let window_config = app_handle
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == window_label.to_string())
        .ok_or(tauri::Error::WebviewNotFound)?;
    let window = WebviewWindowBuilder::from_config(app_handle, window_config)?.build()?;

    if window_label == WindowLabel::QuickAdd {
        attach_quick_add_deactivation_listener(&window)?;
    }

    Ok(window)
}

/// Emits `CustomEvent::QuickAddDeactivated` to the Quick-Add webview when its toplevel window is
/// deactivated (user switches to another application/window).
///
/// On Linux (Wayland/EWMH X11), this listens to GTK's `window-state-event` (`GDK_WINDOW_STATE_FOCUSED`)
/// instead of `focus-out-event` (`tauri://blur`) so transient compositor modal grabs such as GNOME
/// Shell's `Super+Space` keyboard layout switcher do not dismiss the Quick-Add dialog.
#[cfg(target_os = "linux")]
fn attach_quick_add_deactivation_listener(window: &WebviewWindow) -> AppResult<()> {
    use gtk::prelude::WidgetExt;

    let gtk_window = window.gtk_window()?;
    let window_handle = window.clone();
    gtk_window.connect_window_state_event(move |_, event| {
        if is_window_deactivated(event.changed_mask(), event.new_window_state()) {
            let _ = window_handle
                .emit_to(
                    EventTarget::webview_window(window_handle.label()),
                    &CustomEvent::QuickAddDeactivated.to_string(),
                    (),
                )
                .inspect_err(|e| log::error!("Failed to emit quick-add deactivation: {e:?}"));
        }
        gtk::glib::Propagation::Proceed
    });

    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn attach_quick_add_deactivation_listener(window: &WebviewWindow) -> AppResult<()> {
    let window_handle = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Focused(false) = event {
            let _ = window_handle
                .emit_to(
                    EventTarget::webview_window(window_handle.label()),
                    &CustomEvent::QuickAddDeactivated.to_string(),
                    (),
                )
                .inspect_err(|e| log::error!("Failed to emit quick-add deactivation: {e:?}"));
        }
    });

    Ok(())
}

/// Returns `true` when a GTK `window-state-event` represents a transition from activated to
/// deactivated (`GDK_WINDOW_STATE_FOCUSED` changed and is no longer set).
#[cfg(target_os = "linux")]
fn is_window_deactivated(
    changed_mask: gtk::gdk::WindowState,
    new_state: gtk::gdk::WindowState,
) -> bool {
    changed_mask.contains(gtk::gdk::WindowState::FOCUSED)
        && !new_state.contains(gtk::gdk::WindowState::FOCUSED)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::is_window_deactivated;
    use gtk::gdk::WindowState;

    #[test]
    fn detects_deactivation_when_focused_flag_is_cleared() {
        assert!(is_window_deactivated(
            WindowState::FOCUSED,
            WindowState::MAXIMIZED,
        ));
        assert!(is_window_deactivated(
            WindowState::FOCUSED | WindowState::ABOVE,
            WindowState::empty(),
        ));
    }

    #[test]
    fn ignores_activation_and_unrelated_window_state_changes() {
        // Window gained activation
        assert!(!is_window_deactivated(
            WindowState::FOCUSED,
            WindowState::FOCUSED | WindowState::MAXIMIZED,
        ));
        // Unrelated state change while still activated (e.g., maximized)
        assert!(!is_window_deactivated(
            WindowState::MAXIMIZED,
            WindowState::FOCUSED | WindowState::MAXIMIZED,
        ));
        // Unrelated state change while already deactivated (e.g., withdrawn on initial setup)
        assert!(!is_window_deactivated(
            WindowState::WITHDRAWN,
            WindowState::empty(),
        ));
    }
}
