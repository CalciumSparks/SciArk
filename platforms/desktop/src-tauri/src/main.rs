#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod campus_bridge;
mod campus_manager;
mod core_bridge;
mod lan_commands;
mod runtime_commands;

use campus_manager::{
    campus_batch_cancel, campus_batch_resume, campus_batch_start, campus_confirm_signed_in,
    campus_extract, campus_logout_and_wipe, campus_nav_action, campus_navigate, campus_open,
    campus_open_external, campus_probe, campus_session_status, campus_trust_origin, CampusManager,
};
use core_bridge::{call_core_sync, core_invoke, CoreState};
use lan_commands::{
    lan_create_invite, lan_guest_pair, lan_guest_summary, lan_host_start, lan_host_status,
    lan_host_stop, lan_revoke_grant, lan_set_active_project, LanState,
};
use runtime_commands::{
    desktop_data_dir_reset, desktop_data_dir_set, desktop_data_dir_status, desktop_import_ris_file,
    desktop_import_uploaded_file, desktop_read_paper_pdf, desktop_reveal_file,
    desktop_update_download, desktop_update_validate, jobs_cancel, jobs_detect_runtimes,
    jobs_save_runtimes, jobs_start, local_cli_detect_all, model_chat, model_chat_stream,
    model_key_clear, model_key_has, model_key_save, model_list_remote, RuntimeState,
};
use sciark_desktop_runtime::window_sizing::{
    compute_adaptive_window_size, compute_centered_position, WindowSizingSpec,
};
use serde_json::json;
use tauri::Manager;

fn main() {
    // Apply persisted data directory preference before initializing the Rust core.
    sciark_desktop_runtime::data_dir::apply_saved();

    let core_state = CoreState::from_env();
    // Best-effort reconcile of any compute jobs left running after an abrupt exit.
    if let Ok(boot) = call_core_sync(&core_state.core, "app.bootstrap", json!({})) {
        if let Some(projects) = boot.get("projects").and_then(serde_json::Value::as_array) {
            for p in projects {
                if let Some(id) = p.get("id").and_then(serde_json::Value::as_str) {
                    let _ = call_core_sync(
                        &core_state.core,
                        "jobs.reconcileInterrupted",
                        json!({ "projectId": id }),
                    );
                }
            }
        }
    }

    tauri::Builder::default()
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                let monitor = win
                    .current_monitor()
                    .ok()
                    .flatten()
                    .or_else(|| win.primary_monitor().ok().flatten());
                if let Some(mon) = monitor {
                    let size = mon.size();
                    let wa = mon.work_area();
                    let scale = mon.scale_factor();
                    let (w, h) = compute_adaptive_window_size(
                        size.width,
                        size.height,
                        wa.size.width,
                        wa.size.height,
                        scale,
                        WindowSizingSpec::main_window(),
                    );
                    let _ = win.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(w, h)));
                    let (x, y) = compute_centered_position(
                        wa.position.x,
                        wa.position.y,
                        wa.size.width,
                        wa.size.height,
                        w,
                        h,
                    );
                    let _ = win.set_position(tauri::Position::Physical(
                        tauri::PhysicalPosition::new(x, y),
                    ));
                }
                let _ = win.show();
                let _ = win.set_focus();
            }
            Ok(())
        })
        .manage(core_state)
        .manage(CampusManager::new())
        .manage(RuntimeState::new())
        .manage(LanState::new())
        .invoke_handler(tauri::generate_handler![
            core_invoke,
            campus_open,
            campus_navigate,
            campus_trust_origin,
            campus_nav_action,
            campus_open_external,
            campus_extract,
            campus_probe,
            campus_confirm_signed_in,
            campus_session_status,
            campus_logout_and_wipe,
            campus_batch_start,
            campus_batch_resume,
            campus_batch_cancel,
            desktop_data_dir_status,
            desktop_data_dir_set,
            desktop_data_dir_reset,
            model_key_save,
            model_key_has,
            model_key_clear,
            model_list_remote,
            model_chat,
            model_chat_stream,
            local_cli_detect_all,
            jobs_detect_runtimes,
            jobs_save_runtimes,
            jobs_start,
            jobs_cancel,
            desktop_update_validate,
            desktop_update_download,
            desktop_read_paper_pdf,
            desktop_import_ris_file,
            desktop_import_uploaded_file,
            desktop_reveal_file,
            lan_set_active_project,
            lan_host_start,
            lan_host_stop,
            lan_host_status,
            lan_create_invite,
            lan_guest_pair,
            lan_guest_summary,
            lan_revoke_grant,
        ])
        .on_window_event(|window, event| {
            if window.label() == "campus-browser" {
                if let tauri::WindowEvent::Destroyed = event {
                    let mgr = window.app_handle().state::<CampusManager>();
                    mgr.on_campus_window_destroyed();
                    mgr.emit_closed_state(window.app_handle());
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running SciArk desktop application");
}
