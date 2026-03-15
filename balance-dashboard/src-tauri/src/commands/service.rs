use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const DEFAULT_CANDIDATE_NAMES: &[&str] = &["BalanceAgentService", "BalenceAgentService"];

#[derive(Serialize, Deserialize, Clone)]
pub struct ServiceResponse {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ServiceStatus {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub state: String,
}

fn sudo_exec(script: &str) -> Result<String, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let temp_dir = std::env::temp_dir();
    let file_path = temp_dir.join(format!("elevated_cmd_{}.ps1", now));

    fs::write(&file_path, script).map_err(|e| format!("Failed to write ps1: {}", e))?;

    let path_str = file_path.to_string_lossy();
    let ps_command = format!(
        r#"Start-Process powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"{}`"" -Verb RunAs -WindowStyle Hidden -Wait"#,
        path_str
    );

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &ps_command,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to execute powershell: {}", e))?;

    let _ = fs::remove_file(&file_path);

    if !output.status.success() {
        return Err(format!("Elevation command failed"));
    }

    Ok("Command executed".to_string())
}

fn service_exists(name: &str) -> bool {
    let output = Command::new("sc.exe")
        .args(["query", name])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    if let Ok(out) = output {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stdout.contains("FAILED 1060") || stderr.contains("FAILED 1060") {
            return false;
        }
        return out.status.success();
    }
    false
}

fn detect_service_name() -> Option<String> {
    for &name in DEFAULT_CANDIDATE_NAMES {
        if service_exists(name) {
            return Some(name.to_string());
        }
    }
    None
}

fn parse_sc_query_state(stdout: &str) -> String {
    let lower = stdout.to_lowercase();
    if lower.contains("running") && lower.contains("state") {
        return "running".to_string();
    }
    if lower.contains("stopped") && lower.contains("state") {
        return "stopped".to_string();
    }
    "unknown".to_string()
}

#[tauri::command]
pub async fn service_status(service_name: Option<String>) -> Result<ServiceStatus, String> {
    let name = service_name.or_else(detect_service_name);
    let name_str = match &name {
        Some(n) => n.clone(),
        None => return Ok(ServiceStatus { name: None, state: "unknown".into() }),
    };

    let output = Command::new("sc.exe")
        .args(["query", &name_str])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;

    if !output.status.success() {
        return Ok(ServiceStatus {
            name: Some(name_str),
            state: "unknown".to_string(),
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(ServiceStatus {
        name: Some(name_str),
        state: parse_sc_query_state(&stdout),
    })
}

#[tauri::command]
pub async fn service_start(service_name: Option<String>) -> Result<ServiceResponse, String> {
    let name = match service_name.or_else(detect_service_name) {
        Some(n) => n,
        None => {
            return Ok(ServiceResponse {
                success: false,
                error: Some("Service not found".into()),
                name: None,
            })
        }
    };

    match sudo_exec(&format!("sc.exe start \"{}\"\r\n", name)) {
        Ok(_) => Ok(ServiceResponse {
            success: true,
            error: None,
            name: Some(name),
        }),
        Err(e) => Ok(ServiceResponse {
            success: false,
            error: Some(e),
            name: Some(name),
        }),
    }
}

fn parse_service_pid(stdout: &str) -> Option<u32> {
    for line in stdout.lines() {
        if line.to_uppercase().contains("PID") {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() > 1 {
                if let Ok(pid) = parts[1].trim().parse::<u32>() {
                    if pid > 0 {
                        return Some(pid);
                    }
                }
            }
        }
    }
    None
}

#[tauri::command]
pub async fn service_stop(service_name: Option<String>) -> Result<ServiceResponse, String> {
    let name = match service_name.or_else(detect_service_name) {
        Some(n) => n,
        None => {
            return Ok(ServiceResponse {
                success: false,
                error: Some("Service not found".into()),
                name: None,
            })
        }
    };

    let query_ex = Command::new("sc.exe")
        .args(["queryex", &name])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let pid = if let Ok(out) = query_ex {
        parse_service_pid(&String::from_utf8_lossy(&out.stdout))
    } else {
        None
    };

    let _ = sudo_exec(&format!("sc.exe failure \"{}\" reset= 0 actions= \"\"\r\n", name));

    let stop_script = format!(
        "sc.exe stop \"{name}\"\r\n\
        $waited = 0\r\n\
        while ($waited -lt 60) {{\r\n\
            Start-Sleep -Seconds 1\r\n\
            $waited++\r\n\
            $state = (sc.exe query \"{name}\" | Select-String \"STATE\").ToString()\r\n\
            if ($state -match \"STOPPED\") {{ break }}\r\n\
        }}\r\n"
    );
    let _ = sudo_exec(&stop_script);

    let output = Command::new("sc.exe")
        .args(["query", &name])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    
    let mut stopped = false;
    if let Ok(out) = output {
        let stdout = String::from_utf8_lossy(&out.stdout);
        if parse_sc_query_state(&stdout) == "stopped" {
            stopped = true;
        }
    }

    if stopped {
        let _ = sudo_exec(&format!("sc.exe failure \"{}\" reset= 86400 actions= restart/5000/restart/5000/restart/5000\r\n", name));
        return Ok(ServiceResponse {
            success: true,
            error: None,
            name: Some(name),
        });
    }

    if let Some(p) = pid {
        let force_script = format!(
            "Stop-Process -Id {} -Force -ErrorAction SilentlyContinue\r\n\
            Get-Process -Name \"BalanceAgentService\" -ErrorAction SilentlyContinue | Stop-Process -Force\r\n\
            Get-Process -Name \"BalenceAgentService\" -ErrorAction SilentlyContinue | Stop-Process -Force\r\n",
            p
        );
        let _ = sudo_exec(&force_script);
    }

    let _ = sudo_exec(&format!("sc.exe failure \"{}\" reset= 86400 actions= restart/5000/restart/5000/restart/5000\r\n", name));

    Ok(ServiceResponse {
        success: true,
        error: None,
        name: Some(name),
    })
}

#[tauri::command]
pub async fn service_restart(service_name: Option<String>) -> Result<ServiceResponse, String> {
    let name = service_name.clone();
    let stop = service_stop(name.clone()).await?;
    if !stop.success {
        return Ok(stop);
    }
    service_start(name).await
}

#[tauri::command]
pub async fn service_install(app: AppHandle) -> Result<ServiceResponse, String> {
    let mut bat_path = None;
    if let Ok(res_dir) = app.path().resource_dir() {
        let path = res_dir.join("install.bat");
        if path.exists() {
            bat_path = Some(path);
        }
    }

    if bat_path.is_none() {
        let dev_path = std::env::current_dir().unwrap_or_default().join("install.bat");
        if dev_path.exists() {
            bat_path = Some(dev_path);
        }
    }

    let target_bat = match bat_path {
        Some(p) => p,
        None => return Ok(ServiceResponse {
            success: false,
            error: Some("install.bat not found".into()),
            name: None,
        }),
    };

    let output = Command::new("cmd.exe")
        .args(["/c", target_bat.to_str().unwrap_or_default()])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let out = String::from_utf8_lossy(&output.stdout);
        let msg = if !err.trim().is_empty() { err } else { out };
        return Ok(ServiceResponse {
            success: false,
            error: Some(msg.to_string()),
            name: None,
        });
    }

    Ok(ServiceResponse {
        success: true,
        error: None,
        name: None,
    })
}
