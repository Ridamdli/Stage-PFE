mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_fs::init())
    .plugin(tauri_plugin_shell::init())
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_updater::Builder::new().build())
    .plugin(tauri_plugin_process::init())
    .invoke_handler(tauri::generate_handler![
        commands::service::service_status,
        commands::service::service_start,
        commands::service::service_stop,
        commands::service::service_restart,
        commands::service::service_install,
        commands::config::config_read,
        commands::config::config_write,
        commands::com_ports::com_ports_list,
        commands::com_ports::com_ports_test,
        commands::logs::logs_get_recent,
        commands::logs::logs_subscribe,
        commands::logs::logs_unsubscribe,
        commands::history::history_get,
        commands::history::history_add,
        commands::history::history_clear,
        commands::history::history_export,
        commands::network::network_get_ips,
    ])
    .setup(|app| {
      if cfg!(debug_assertions) {
        #[allow(unused_imports)]
        use tauri::Manager;
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      Ok(())
    })
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
