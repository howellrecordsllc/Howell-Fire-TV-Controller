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
    pub fn run() {
        tauri::Builder::default()
            .setup(|app| {
                let home = app.path().app_local_data_dir()?;
                let state: Remote = Arc::new(Mutex::new(Controller::new(
                    home.join("rooms.json"),
                    Adb::configured(&home),
                )));
                app.manage(state);
                Ok(())
            })
            .invoke_handler(tauri::generate_handler![remote])
            .run(tauri::generate_context!())
            .expect("Unable to start Howell Fire TV Controller");
    }
}
fn main() {
    #[cfg(windows)]
    desktop::run();
}
