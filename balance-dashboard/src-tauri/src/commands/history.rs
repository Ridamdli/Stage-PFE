use serde::{Deserialize, Serialize};
use tauri::Manager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BalanceRecord {
    pub id: String,
    #[serde(rename = "balanceName")]
    pub balance_name: String,
    pub weight: f64,
    pub unit: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddRecordPayload {
    #[serde(rename = "balanceName")]
    pub balance_name: String,
    pub weight: f64,
    pub unit: String,
    pub timestamp: String,
}

fn history_file_path(app_handle: &tauri::AppHandle) -> std::path::PathBuf {
    let data_dir = app_handle
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    data_dir.join("balance_history.json")
}

async fn read_records(path: &std::path::Path) -> Vec<BalanceRecord> {
    match tokio::fs::read_to_string(path).await {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

#[tauri::command]
pub async fn get_history(app_handle: tauri::AppHandle) -> Vec<BalanceRecord> {
    let path = history_file_path(&app_handle);
    read_records(&path).await
}

#[tauri::command]
pub async fn add_history_record(
    app_handle: tauri::AppHandle,
    record: AddRecordPayload,
) -> Result<Option<BalanceRecord>, String> {
    let path = history_file_path(&app_handle);

    // Ensure parent directory exists
    if let Some(parent) = path.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }

    let mut records = read_records(&path).await;

    // Deduplicate by timestamp + balanceName
    let is_duplicate = records
        .iter()
        .any(|r| r.timestamp == record.timestamp && r.balance_name == record.balance_name);
    if is_duplicate {
        return Ok(None);
    }

    let new_record = BalanceRecord {
        id: format!(
            "{}{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            rand_id_suffix()
        ),
        balance_name: record.balance_name,
        weight: record.weight,
        unit: record.unit,
        timestamp: record.timestamp,
    };

    // Prepend
    records.insert(0, new_record.clone());

    let json = serde_json::to_string_pretty(&records)
        .map_err(|e| format!("Serialization error: {}", e))?;
    tokio::fs::write(&path, json)
        .await
        .map_err(|e| format!("Write error: {}", e))?;

    Ok(Some(new_record))
}

#[tauri::command]
pub async fn clear_history(app_handle: tauri::AppHandle) -> Result<(), String> {
    let path = history_file_path(&app_handle);
    if path.exists() {
        tokio::fs::remove_file(&path)
            .await
            .map_err(|e| format!("Delete error: {}", e))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn export_history_csv(app_handle: tauri::AppHandle) -> Result<bool, String> {
    let path = history_file_path(&app_handle);
    let records = read_records(&path).await;

    if records.is_empty() {
        return Ok(false);
    }

    // Use tauri-plugin-dialog for save dialog
    use tauri_plugin_dialog::DialogExt;

    let file_path = app_handle
        .dialog()
        .file()
        .set_title("Exporter les enregistrements")
        .set_file_name("balance_history.csv")
        .add_filter("CSV Files", &["csv"])
        .blocking_save_file();

    match file_path {
        Some(path) => {
            let mut csv = String::from("ID,Balance,Weight,Unit,Timestamp\n");
            for r in &records {
                csv.push_str(&format!(
                    "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n",
                    r.id, r.balance_name, r.weight, r.unit, r.timestamp
                ));
            }
            std::fs::write(path.as_path().unwrap(), &csv)
                .map_err(|e| format!("Write CSV error: {}", e))?;
            Ok(true)
        }
        None => Ok(false),
    }
}

fn rand_id_suffix() -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    std::time::SystemTime::now().hash(&mut hasher);
    std::thread::current().id().hash(&mut hasher);
    let n = hasher.finish();
    // Convert to base36-like suffix
    format!("{:x}", n % 0xFFFFFFF)
}
