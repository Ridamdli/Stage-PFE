use crate::commands::utils::sudo_exec;
use ini::Ini;
use serde::Serialize;
use serde_json::{Map, Value};
use std::fs;
use std::path::Path;

const CONFIG_PATH: &str = "C:\\Windows\\SysWOW64\\balances.ini";

#[derive(Serialize, Clone)]
pub struct ConfigResponse {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct IniReadResult {
    pub path: String,
    pub raw: String,
    pub data: Value,
}

fn cleanup_duplicates(dir: &Path, base_name: &str) {
    if let Ok(entries) = fs::read_dir(dir) {
        let mut duplicates = Vec::new();
        for entry in entries.flatten() {
            if let Ok(file_name) = entry.file_name().into_string() {
                let lower = file_name.to_lowercase();
                if (lower.starts_with("balance") || lower.starts_with("balence")) && lower.ends_with(".ini") {
                    if let Ok(metadata) = entry.metadata() {
                        if let Ok(mtime) = metadata.modified() {
                            duplicates.push((file_name, entry.path(), mtime));
                        }
                    }
                }
            }
        }
        
        if duplicates.len() <= 1 && duplicates.first().map(|d| d.0 == base_name).unwrap_or(true) {
            return;
        }
        
        duplicates.sort_by(|a, b| b.2.cmp(&a.2));
        
        let keep = &duplicates[0];
        let mut to_delete = Vec::new();
        for dup in duplicates.iter().skip(1) {
            to_delete.push(dup.1.clone());
        }
        
        let mut needs_sudo = false;
        for path in &to_delete {
            if fs::remove_file(path).is_err() {
                needs_sudo = true;
            }
        }
        
        if keep.0 != base_name {
            let target = dir.join(base_name);
            if fs::rename(&keep.1, &target).is_err() {
                needs_sudo = true;
            }
        }
        
        if needs_sudo {
            let mut script = String::new();
            for path in &to_delete {
                script.push_str(&format!("Remove-Item -LiteralPath '{}' -Force -ErrorAction SilentlyContinue\r\n", path.display()));
            }
            if keep.0 != base_name {
                let target = dir.join(base_name);
                script.push_str(&format!("Move-Item -LiteralPath '{}' -Destination '{}' -Force\r\n", keep.1.display(), target.display()));
            }
            if !script.is_empty() {
                let _ = sudo_exec(&script);
            }
        }
    }
}

fn ini_to_json(ini: Ini) -> Value {
    let mut map = Map::new();
    for (sec, prop) in ini.iter() {
        let mut section_map = Map::new();
        for (k, v) in prop.iter() {
            let k: &str = k;
            let v: &str = v;
            section_map.insert(k.to_string(), Value::String(v.to_string()));
        }
        
        if let Some(section_name) = sec {
            map.insert(section_name.to_string(), Value::Object(section_map));
        } else {
            // Global properties
            for (k, v) in prop.iter() {
                let k: &str = k;
                let v: &str = v;
                map.insert(k.to_string(), Value::String(v.to_string()));
            }
        }
    }
    Value::Object(map)
}

fn json_to_ini(value: &Value) -> Option<Ini> {
    let mut conf = Ini::new();
    if let Value::Object(map) = value {
        for (k, v) in map {
            if let Value::Object(section_map) = v {
                for (sk, sv) in section_map {
                    if let Value::String(s) = sv {
                        conf.with_section(Some(k.to_string())).set(sk.to_string(), s.to_string());
                    } else if let Value::Number(n) = sv {
                        conf.with_section(Some(k.to_string())).set(sk.to_string(), n.to_string());
                    } else if let Value::Bool(b) = sv {
                        conf.with_section(Some(k.to_string())).set(sk.to_string(), b.to_string());
                    } else {
                        conf.with_section(Some(k.to_string())).set(sk.to_string(), sv.to_string());
                    }
                }
            } else if let Value::String(s) = v {
                conf.with_section(None::<String>).set(k.to_string(), s.to_string());
            } else if let Value::Number(n) = v {
                conf.with_section(None::<String>).set(k.to_string(), n.to_string());
            } else if let Value::Bool(b) = v {
                conf.with_section(None::<String>).set(k.to_string(), b.to_string());
            }
        }
        Some(conf)
    } else {
        None
    }
}

#[tauri::command]
pub async fn config_read() -> Result<IniReadResult, String> {
    let p = Path::new(CONFIG_PATH);
    if let Some(dir) = p.parent() {
        cleanup_duplicates(dir, "balances.ini");
    }
    
    let raw = fs::read_to_string(p).unwrap_or_default();
    let data = if let Ok(ini) = Ini::load_from_str(&raw) {
        ini_to_json(ini)
    } else {
        Value::Object(Map::new())
    };
    
    Ok(IniReadResult {
        path: CONFIG_PATH.to_string(),
        raw,
        data,
    })
}

#[tauri::command]
pub async fn config_write(data: Value) -> Result<ConfigResponse, String> {
    let p = Path::new(CONFIG_PATH);
    
    let mut current_data = if let Ok(ini) = Ini::load_from_file(CONFIG_PATH) {
        ini_to_json(ini)
    } else {
        Value::Object(Map::new())
    };
    
    // Merge data
    let data_clone = data.clone();
    if let (Value::Object(curr), Value::Object(new_data)) = (&mut current_data, data) {
        for (k, v) in new_data {
            if v.is_object() {
                if let Some(Value::Object(curr_section)) = curr.get_mut(&k) {
                    if let Value::Object(new_section) = v {
                        for (sk, sv) in new_section {
                            curr_section.insert(sk.clone(), sv.clone());
                        }
                    }
                } else {
                    curr.insert(k.clone(), v.clone());
                }
            } else {
                curr.insert(k.clone(), v.clone());
            }
        }
    } else {
        current_data = data_clone;
    };
    
    let ini = match json_to_ini(&current_data) {
        Some(i) => i,
        None => return Ok(ConfigResponse { success: false, error: Some("Invalid data format".into()) }),
    };
    
    let mut serialized = Vec::new();
    if ini.write_to(&mut serialized).is_err() {
        return Ok(ConfigResponse { success: false, error: Some("Failed to serialize INI".into()) });
    }
    let serialized_str = String::from_utf8_lossy(&serialized).to_string();
    
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
        cleanup_duplicates(dir, "balances.ini");
    }
    
    if fs::write(p, &serialized_str).is_err() {
        let temp_dir = std::env::temp_dir();
        let tmp = temp_dir.join(format!("balance_ini_{}.tmp", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()));
        if fs::write(&tmp, &serialized_str).is_err() {
            return Ok(ConfigResponse { success: false, error: Some("Failed to write temp file".into()) });
        }
        let cmd = format!("Move-Item -Path '{}' -Destination '{}' -Force", tmp.display(), p.display());
        if let Err(e) = sudo_exec(&cmd) {
            return Ok(ConfigResponse { success: false, error: Some(e) });
        }
    }
    
    Ok(ConfigResponse { success: true, error: None })
}
