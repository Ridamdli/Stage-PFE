use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BalanceRecord {
    pub id: String,
    pub balance_name: String,
    pub weight: f64,
    pub unit: String,
    pub timestamp: String,
}

fn get_history_file(app: &AppHandle) -> PathBuf {
    app.path().app_data_dir().unwrap().join("balance_history.json")
}

#[tauri::command]
pub async fn history_get(app: AppHandle) -> Result<Vec<BalanceRecord>, String> {
    let file = get_history_file(&app);
    if !file.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let records: Vec<BalanceRecord> = serde_json::from_str(&raw).unwrap_or_default();
    Ok(records)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddRecordPayload {
    pub balance_name: String,
    pub weight: f64,
    pub unit: String,
    pub timestamp: String,
}

#[tauri::command]
pub async fn history_add(app: AppHandle, record: AddRecordPayload) -> Result<Option<BalanceRecord>, String> {
    let file = get_history_file(&app);
    let mut records: Vec<BalanceRecord> = if file.exists() {
        let raw = fs::read_to_string(&file).unwrap_or_default();
        serde_json::from_str(&raw).unwrap_or_default()
    } else {
        if let Some(dir) = file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        Vec::new()
    };

    let is_duplicate = records.iter().any(|r| r.timestamp == record.timestamp && r.balance_name == record.balance_name);
    if is_duplicate {
        return Ok(None);
    }

    // Generate pseudo-random ID like Date.now() + Math.random().toString(36)
    let id = format!(
        "{}{}",
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(),
        "rust" // simple suffix
    );

    let new_record = BalanceRecord {
        id,
        balance_name: record.balance_name,
        weight: record.weight,
        unit: record.unit,
        timestamp: record.timestamp,
    };

    records.insert(0, new_record.clone());

    let serialized = serde_json::to_string_pretty(&records).unwrap();
    fs::write(&file, serialized).map_err(|e| e.to_string())?;

    Ok(Some(new_record))
}

#[tauri::command]
pub async fn history_clear(app: AppHandle) -> Result<(), String> {
    let file = get_history_file(&app);
    if file.exists() {
        fs::remove_file(file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn history_export(app: AppHandle) -> Result<bool, String> {
    let records = history_get(app.clone()).await?;
    if records.is_empty() {
        return Ok(false);
    }

    let file_path = app.dialog().file().add_filter("CSV Files", &["csv"]).set_title("Exporter les enregistrements").set_file_name("balance_history.csv").blocking_save_file();

    if let Some(path) = file_path {
        let mut rows = String::from("ID,Balance,Weight,Unit,Timestamp\n");
        for r in records {
            rows.push_str(&format!("\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n", r.id, r.balance_name, r.weight, r.unit, r.timestamp));
        }
        if fs::write(path.into_path().unwrap(), rows).is_ok() {
            return Ok(true);
        }
    }

    Ok(false)
}
