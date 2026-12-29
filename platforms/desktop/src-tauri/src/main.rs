#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod campus_bridge;
mod campus_manager;
mod core_bridge;

use campus_manager::{
    campus_batch_cancel, campus_batch_resume, campus_batch_start, campus_confirm_signed_in,
    campus_extract, campus_logout_and_wipe, campus_nav_action, campus_navigate, campus_open,
    campus_open_external, campus_probe, campus_session_status, CampusManager,
};
use core_bridge::{core_invoke, CoreState};
use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .manage(CoreState::from_env())
        .manage(CampusManager::new())
        .invoke_handler(tauri::generate_handler![
            core_invoke,
            campus_open,
            campus_navigate,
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
        ])
        .on_window_event(|window, event| {
            if window.label() == "campus-browser" {
                if let tauri::WindowEvent::Destroyed = event {
                    let mgr = window.app_handle().state::<CampusManager>();
                    mgr.on_campus_window_destroyed();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running SciArk desktop application");
}
