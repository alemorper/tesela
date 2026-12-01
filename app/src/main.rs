// SPDX-License-Identifier: GPL-3.0-only
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod text;

#[cfg(windows)]
mod runtime;

#[cfg(windows)]
mod shell {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::{AppHandle, Manager, State, WindowEvent};
    use tesela_core::controller::DetectionMode;
    use tesela_core::layout::Layout;

    use crate::runtime::{self, Cmd, Handle, Snapshot};

    fn read(h: &Handle) -> Snapshot {
        h.snapshot.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Send a command, give the engine thread a moment, and return the fresh snapshot.
    /// Runs on the blocking pool so the UI event loop is never frozen.
    async fn send(h: Handle, cmd: Cmd) -> Snapshot {
        tauri::async_runtime::spawn_blocking(move || {
            let _ = h.tx.send(cmd);
            std::thread::sleep(std::time::Duration::from_millis(400));
            read(&h)
        })
        .await
        .expect("command task")
    }

    #[tauri::command]
    fn get_state(h: State<Handle>) -> Snapshot {
        read(&h)
    }

    #[tauri::command]
    async fn set_layout(h: State<'_, Handle>, layout: Layout) -> Result<Snapshot, ()> {
        Ok(send(h.inner().clone(), Cmd::SetLayout(layout)).await)
    }

    #[tauri::command]
    async fn set_mode(h: State<'_, Handle>, mode: DetectionMode) -> Result<Snapshot, ()> {
        Ok(send(h.inner().clone(), Cmd::SetMode(mode)).await)
    }

    #[tauri::command]
    async fn set_paused(h: State<'_, Handle>, paused: bool) -> Result<Snapshot, ()> {
        Ok(send(h.inner().clone(), Cmd::SetPaused(paused)).await)
    }

    #[tauri::command]
    async fn select_layout(h: State<'_, Handle>, name: String) -> Result<Snapshot, ()> {
        Ok(send(h.inner().clone(), Cmd::SelectLayout(name)).await)
    }

    #[tauri::command]
    async fn delete_layout(h: State<'_, Handle>, name: String) -> Result<Snapshot, ()> {
        Ok(send(h.inner().clone(), Cmd::DeleteLayout(name)).await)
    }

    #[tauri::command]
    async fn set_autostart(h: State<'_, Handle>, on: bool) -> Result<Snapshot, ()> {
        Ok(send(h.inner().clone(), Cmd::SetAutostart(on)).await)
    }

    #[tauri::command]
    async fn set_locked(h: State<'_, Handle>, id: u64, locked: bool) -> Result<Snapshot, ()> {
        Ok(send(h.inner().clone(), Cmd::SetLocked(id, locked)).await)
    }

    #[tauri::command]
    async fn release_table(h: State<'_, Handle>, id: u64) -> Result<Snapshot, ()> {
        Ok(send(h.inner().clone(), Cmd::Release(id)).await)
    }

    fn show_settings<R: tauri::Runtime>(app: &AppHandle<R>) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }

    pub fn run() {
        if !tesela_win32::processes::single_instance(r"Local\TeselaSingleInstance") {
            return;
        }
        tesela_win32::set_dpi_aware();
        let handle = runtime::start();
        let quit_tx = handle.tx.clone();

        tauri::Builder::default()
            .manage(handle)
            .invoke_handler(tauri::generate_handler![
                get_state,
                set_layout,
                set_mode,
                set_paused,
                select_layout,
                delete_layout,
                set_autostart,
                set_locked,
                release_table
            ])
            .on_window_event(|window, event| {
                // Closing the settings window keeps the tray app running.
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            })
            .setup(move |app| {
                let toggle =
                    MenuItem::with_id(app, "toggle", "Activar / pausar", true, None::<&str>)?;
                let autostart = MenuItem::with_id(
                    app,
                    "autostart",
                    "Iniciar con Windows (alternar)",
                    true,
                    None::<&str>,
                )?;
                let settings =
                    MenuItem::with_id(app, "settings", "Configuración…", true, None::<&str>)?;
                let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
                let sep = PredefinedMenuItem::separator(app)?;
                let menu = Menu::with_items(app, &[&toggle, &settings, &autostart, &sep, &quit])?;
                let tx = quit_tx.clone();
                TrayIconBuilder::new()
                    .icon(app.default_window_icon().expect("window icon").clone())
                    .tooltip("Tesela")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(move |app, event| match event.id.as_ref() {
                        "toggle" => {
                            let h = app.state::<Handle>();
                            let paused = read(&h).paused;
                            let _ = h.tx.send(Cmd::SetPaused(!paused));
                        }
                        "autostart" => {
                            let on = !tesela_win32::autostart::is_enabled("Tesela");
                            let _ = app.state::<Handle>().tx.send(Cmd::SetAutostart(on));
                        }
                        "settings" => show_settings(app),
                        "quit" => {
                            let _ = tx.send(Cmd::Quit);
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            show_settings(tray.app_handle());
                        }
                    })
                    .build(app)?;
                Ok(())
            })
            .run(tauri::generate_context!())
            .expect("error while running Tesela");
    }
}

fn main() {
    #[cfg(windows)]
    shell::run();
    #[cfg(not(windows))]
    eprintln!("Tesela solo funciona en Windows.");
}
