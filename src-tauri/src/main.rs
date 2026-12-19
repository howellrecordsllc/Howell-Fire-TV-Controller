#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod controller;

#[cfg(windows)]
mod desktop {
    use super::controller::{Adb, Controller, Reply};
    use std::sync::{Arc, Mutex};
    use tauri::{Manager, State};
    type Remote = Arc<Mutex<Controller<Adb>>>;

    #[tauri::command]
    async fn remote(
        state: State<'_, Remote>,
        window: tauri::WebviewWindow,
        room: usize,
        ip: String,
        op: String,
        arg: String,
    ) -> Reply {
        let service = state.inner().clone();
        let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
        tauri::async_runtime::spawn_blocking(move || {
            let mut lock = service
                .try_lock()
                .map_err(|_| "Remote busy. Try again.".to_string())?;
            if op.starts_with("adb_") {
                lock.tools(&op, &arg, owner)
            } else {
                lock.dispatch(room, &ip, &op, &arg)
            }
        })
        .await
        .map_err(|_| "The remote task stopped. Reopen the controller.".to_string())?
    }
    use super::controller::browser::Host;
    #[tauri::command]
    async fn browser_admin(
        state: State<'_, Remote>,
        host: State<'_, Mutex<Host>>,
        window: tauri::WebviewWindow,
        op: String,
        data: serde_json::Value,
    ) -> Reply {
        let url = window.url().map_err(|_| "Desktop only.")?;
        if window.label() != "main"
            || url.host_str() != Some("tauri.localhost")
            || !matches!(url.scheme(), "http" | "https")
        {
            return Err("Desktop only.".into());
        }
        host.lock()
            .map_err(|_| "Restart the controller.")?
            .admin(state.inner().clone(), &op, data)
    }
    pub fn run() {
        tauri::Builder::default()
            .setup(|app| {
                let home = app.path().app_local_data_dir()?;
                let state: Remote = Arc::new(Mutex::new(Controller::new(
                    home.join("rooms.json"),
                    Adb::configured(&home),
                )));
                app.manage(state);
                app.manage(Mutex::new(Host::default()));
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![remote, browser_admin])
            .run(tauri::generate_context!())
            .expect("Unable to start Howell Fire TV Controller");
    }
}
fn main() {
    #[cfg(windows)]
    desktop::run();
}
