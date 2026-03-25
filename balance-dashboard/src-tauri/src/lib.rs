mod commands;
mod utils;

use commands::logs::LogSubscription;
use commands::service::ServiceLock;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Focus the main window when a second instance is launched
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(ServiceLock::default())
        .manage(LogSubscription::default())
        .invoke_handler(tauri::generate_handler![
            // Service
            commands::service::get_service_status,
            commands::service::start_service,
            commands::service::stop_service,
            commands::service::restart_service,
            commands::service::install_service,
            // Config
            commands::config::read_ini_config,
            commands::config::write_ini_config,
            // API
            commands::api::get_balance_health,
            commands::api::get_balance_weight,
            commands::api::get_network_ips,
            commands::api::test_api_connection,
            // Logs
            commands::logs::get_recent_logs,
            commands::logs::subscribe_logs,
            commands::logs::unsubscribe_logs,
            // History
            commands::history::get_history,
            commands::history::add_history_record,
            commands::history::clear_history,
            commands::history::export_history_csv,
            // COM Ports
            commands::com_ports::list_com_ports,
            commands::com_ports::test_com_port,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// Re-export for use in main.rs
use tauri::Manager;
