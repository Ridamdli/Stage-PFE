use serde::Serialize;
use ini::Ini;
use std::path::Path;
// std::collections::HashMap removed

use crate::utils::sudo_exec::sudo_exec;

const CONFIG_PATH: &str = "C:\\Windows\\SysWOW64\\balances.ini";

#[derive(Debug, Clone, Serialize)]
pub struct IniReadResult {
    pub path: String,
    pub raw: String,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct WriteResult {
    pub success: bool,
    pub error: Option<String>,
}

// Removed unused WritePayload

/// Convert an `ini::Ini` into a nested `serde_json::Value` object.
fn ini_to_json(conf: &Ini) -> serde_json::Value {
    let mut root = serde_json::Map::new();

    // General section (no header)
    if let Some(general) = conf.section::<String>(None) {
        for (k, v) in general.iter() {
            root.insert(k.to_string(), serde_json::Value::String(v.to_string()));
        }
    }

    // Named sections
    for (sec, props) in conf.iter() {
        if let Some(section_name) = sec {
            let mut section_map = serde_json::Map::new();
            for (k, v) in props.iter() {
                section_map.insert(k.to_string(), serde_json::Value::String(v.to_string()));
            }
            root.insert(section_name.to_string(), serde_json::Value::Object(section_map));
        }
    }

    serde_json::Value::Object(root)
}

/// Convert a `serde_json::Value` back into INI string format.
fn json_to_ini_string(data: &serde_json::Value) -> String {
    let mut conf = Ini::new();

    if let Some(obj) = data.as_object() {
        for (key, value) in obj {
            if let Some(section_obj) = value.as_object() {
                // This is a section
                for (prop_key, prop_val) in section_obj {
                    let val_str = match prop_val {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    conf.with_section(Some(key.as_str()))
                        .set(prop_key, val_str);
                }
            } else {
                // Top-level key (general section)
                let val_str = match value {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                conf.with_section::<String>(None)
                    .set(key, val_str);
            }
        }
    }

    let mut buf = Vec::new();
    conf.write_to(&mut buf).unwrap_or_default();
    String::from_utf8_lossy(&buf).to_string()
}

/// Deep merge `patch` into `base`.
fn merge_json(base: &serde_json::Value, patch: &serde_json::Value) -> serde_json::Value {
    match (base, patch) {
        (serde_json::Value::Object(base_map), serde_json::Value::Object(patch_map)) => {
            let mut merged = base_map.clone();
            for (key, patch_val) in patch_map {
                let base_val = merged.get(key).cloned().unwrap_or(serde_json::Value::Null);
                merged.insert(key.clone(), merge_json(&base_val, patch_val));
            }
            serde_json::Value::Object(merged)
        }
        (_, patch_val) => patch_val.clone(),
    }
}

/// Clean up duplicate INI files in the SysWOW64 directory.
/// Keeps the most recently modified one and renames it to `balances.ini`.
async fn cleanup_duplicates() {
    let dir = Path::new("C:\\Windows\\SysWOW64");
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else { return };

    let mut candidates: Vec<(String, std::path::PathBuf, std::time::SystemTime)> = Vec::new();

    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if (name.starts_with("balance") || name.starts_with("balence")) && name.ends_with(".ini") {
            if let Ok(meta) = entry.metadata().await {
                if let Ok(modified) = meta.modified() {
                    candidates.push((
                        entry.file_name().to_string_lossy().to_string(),
                        entry.path(),
                        modified,
                    ));
                }
            }
        }
    }

    if candidates.len() <= 1 {
        if candidates.len() == 1 && candidates[0].0 == "balances.ini" {
            return;
        }
        if candidates.is_empty() {
            return;
        }
    }

    // Sort by most recently modified (descending)
    candidates.sort_by(|a, b| b.2.cmp(&a.2));

    let keep = &candidates[0];
    let to_delete: Vec<_> = candidates[1..].iter().map(|c| c.1.clone()).collect();

    let mut needs_sudo = false;

    for p in &to_delete {
        if let Err(_) = tokio::fs::remove_file(p).await {
            needs_sudo = true;
        }
    }

    if keep.0 != "balances.ini" {
        let target = dir.join("balances.ini");
        if let Err(_) = tokio::fs::rename(&keep.1, &target).await {
            needs_sudo = true;
        }
    }

    if needs_sudo {
        let mut script = String::new();
        for p in &to_delete {
            script.push_str(&format!(
                "Remove-Item -LiteralPath '{}' -Force -ErrorAction SilentlyContinue\r\n",
                p.display()
            ));
        }
        if keep.0 != "balances.ini" {
            let target = dir.join("balances.ini");
            script.push_str(&format!(
                "Move-Item -LiteralPath '{}' -Destination '{}' -Force\r\n",
                keep.1.display(),
                target.display()
            ));
        }
        if !script.is_empty() {
            let _ = sudo_exec(&script, 10_000).await;
        }
    }
}

#[tauri::command]
pub async fn read_ini_config() -> IniReadResult {
    cleanup_duplicates().await;

    let path = CONFIG_PATH.to_string();

    match tokio::fs::read_to_string(CONFIG_PATH).await {
        Ok(raw) => {
            let conf = Ini::load_from_str(&raw).unwrap_or_default();
            let data = ini_to_json(&conf);
            IniReadResult { path, raw, data }
        }
        Err(_) => IniReadResult {
            path,
            raw: String::new(),
            data: serde_json::Value::Object(serde_json::Map::new()),
        },
    }
}

#[tauri::command]
pub async fn write_ini_config(data: serde_json::Value) -> WriteResult {
    // Read existing config
    let existing = read_ini_config().await;
    let merged = merge_json(&existing.data, &data);
    let serialized = json_to_ini_string(&merged);

    cleanup_duplicates().await;

    // Try direct write first
    match tokio::fs::write(CONFIG_PATH, &serialized).await {
        Ok(_) => WriteResult { success: true, error: None },
        Err(e) => {
            let code = e.raw_os_error();
            // Permission denied — fallback to sudo
            if matches!(e.kind(), std::io::ErrorKind::PermissionDenied) || code == Some(5) {
                let tmp = std::env::temp_dir().join(format!("balance_ini_{}.tmp",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis()
                ));

                if let Err(write_err) = std::fs::write(&tmp, &serialized) {
                    return WriteResult {
                        success: false,
                        error: Some(format!("Failed to write temp file: {}", write_err)),
                    };
                }

                let cmd = format!(
                    "Move-Item -Path '{}' -Destination '{}' -Force",
                    tmp.display(),
                    CONFIG_PATH
                );

                match sudo_exec(&cmd, 15_000).await {
                    Ok(_) => WriteResult { success: true, error: None },
                    Err(e) => WriteResult { success: false, error: Some(e) },
                }
            } else {
                WriteResult { success: false, error: Some(e.to_string()) }
            }
        }
    }
}
