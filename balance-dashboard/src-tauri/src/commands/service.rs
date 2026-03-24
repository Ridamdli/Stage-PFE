use std::sync::Mutex;
use serde::Serialize;
use tauri::State;

use crate::utils::exec::exec_file;
use crate::utils::sudo_exec::sudo_exec;

/// Shared lock to prevent overlapping service operations.
pub struct ServiceLock(pub Mutex<bool>);

impl Default for ServiceLock {
    fn default() -> Self {
        Self(Mutex::new(false))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceStatus {
    pub name: Option<String>,
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceResult {
    pub success: bool,
    pub error: Option<String>,
    pub name: Option<String>,
}

const CANDIDATE_NAMES: &[&str] = &["BalanceAgentService", "BalenceAgentService"];

fn parse_sc_query_state(stdout: &str) -> String {
    // Example line: "        STATE              : 4  RUNNING"
    let re_match = stdout
        .lines()
        .find(|l| l.to_uppercase().contains("STATE"))
        .and_then(|line| {
            line.split_whitespace()
                .last()
                .map(|s| s.to_lowercase())
        });

    match re_match.as_deref() {
        Some("running") => "running".to_string(),
        Some("stopped") => "stopped".to_string(),
        _ => "unknown".to_string(),
    }
}

fn parse_service_pid(stdout: &str) -> Option<u32> {
    // sc queryex prints: "        PID                    : 12345"
    stdout
        .lines()
        .find(|l| l.to_uppercase().contains("PID"))
        .and_then(|line| {
            line.split(':')
                .last()
                .and_then(|s| s.trim().parse::<u32>().ok())
        })
        .filter(|&pid| pid > 0)
}

async fn service_exists(name: &str) -> bool {
    let res = exec_file("sc.exe", &["query", name], 10_000).await;
    if res.stdout.contains("FAILED 1060") || res.stderr.contains("FAILED 1060") {
        return false;
    }
    res.exit_code == 0
}

async fn detect_service_name() -> Option<String> {
    for name in CANDIDATE_NAMES {
        if service_exists(name).await {
            return Some(name.to_string());
        }
    }
    None
}

#[tauri::command]
pub async fn get_service_status() -> ServiceStatus {
    let name = detect_service_name().await;
    match &name {
        None => ServiceStatus { name: None, state: "unknown".to_string() },
        Some(n) => {
            let res = exec_file("sc.exe", &["query", n], 10_000).await;
            if res.exit_code != 0 {
                ServiceStatus { name: Some(n.clone()), state: "unknown".to_string() }
            } else {
                ServiceStatus { name: Some(n.clone()), state: parse_sc_query_state(&res.stdout) }
            }
        }
    }
}

#[tauri::command]
pub async fn start_service(lock: State<'_, ServiceLock>) -> Result<ServiceResult, String> {
    {
        let mut operating = lock.0.lock().map_err(|e| e.to_string())?;
        if *operating {
            return Ok(ServiceResult {
                success: false,
                error: Some("Une opération est déjà en cours. Veuillez patienter.".to_string()),
                name: None,
            });
        }
        *operating = true;
    }

    let result = start_service_inner().await;

    // Release lock
    if let Ok(mut operating) = lock.0.lock() {
        *operating = false;
    }

    Ok(result)
}

async fn start_service_inner() -> ServiceResult {
    let name = match detect_service_name().await {
        Some(n) => n,
        None => return ServiceResult { success: false, error: Some("Service introuvable.".to_string()), name: None },
    };

    // Check if already running
    let current = get_service_status_by_name(&name).await;
    if current == "running" {
        return ServiceResult { success: true, error: None, name: Some(name) };
    }

    let cmd = format!("sc.exe start \"{}\"\r\n", name);
    if let Err(e) = sudo_exec(&cmd, 20_000).await {
        return ServiceResult { success: false, error: Some(e), name: Some(name) };
    }

    // Poll to confirm
    for _ in 0..5 {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        if get_service_status_by_name(&name).await == "running" {
            break;
        }
    }

    ServiceResult { success: true, error: None, name: Some(name) }
}

#[tauri::command]
pub async fn stop_service(lock: State<'_, ServiceLock>) -> Result<ServiceResult, String> {
    {
        let mut operating = lock.0.lock().map_err(|e| e.to_string())?;
        if *operating {
            return Ok(ServiceResult {
                success: false,
                error: Some("Une opération est déjà en cours. Veuillez patienter.".to_string()),
                name: None,
            });
        }
        *operating = true;
    }

    let result = stop_service_inner().await;

    if let Ok(mut operating) = lock.0.lock() {
        *operating = false;
    }

    Ok(result)
}

async fn stop_service_inner() -> ServiceResult {
    let name = match detect_service_name().await {
        Some(n) => n,
        None => return ServiceResult { success: false, error: Some("Service introuvable.".to_string()), name: None },
    };

    let current = get_service_status_by_name(&name).await;
    if current == "stopped" {
        return ServiceResult { success: true, error: None, name: Some(name) };
    }

    // Get PID before stopping
    let query_ex = exec_file("sc.exe", &["queryex", &name], 10_000).await;
    let pid = parse_service_pid(&query_ex.stdout);

    // Build comprehensive stop script (mirrors serviceManager.ts)
    let mut stop_script = format!(
        "sc.exe failure \"{}\" reset= 0 actions= \"\"\r\n\
         sc.exe stop \"{}\"\r\n\
         $waited = 0\r\n\
         $stopped = $false\r\n\
         while ($waited -lt 15) {{\r\n\
           Start-Sleep -Seconds 1\r\n\
           $waited++\r\n\
           $state = (sc.exe query \"{}\" | Select-String \"STATE\").ToString()\r\n\
           if ($state -match \"STOPPED\") {{ $stopped = $true; break }}\r\n\
         }}\r\n\
         if (-not $stopped) {{\r\n",
        name, name, name
    );

    if let Some(pid_val) = pid {
        stop_script.push_str(&format!(
            "  Stop-Process -Id {} -Force -ErrorAction SilentlyContinue\r\n",
            pid_val
        ));
    }

    stop_script.push_str(
        "  Get-Process -Name \"BalanceAgentService\" -ErrorAction SilentlyContinue | Stop-Process -Force\r\n\
         Get-Process -Name \"BalenceAgentService\" -ErrorAction SilentlyContinue | Stop-Process -Force\r\n\
         }\r\n"
    );

    stop_script.push_str(&format!(
        "sc.exe failure \"{}\" reset= 86400 actions= restart/5000/restart/5000/restart/5000\r\n",
        name
    ));

    match sudo_exec(&stop_script, 30_000).await {
        Ok(_) => ServiceResult { success: true, error: None, name: Some(name) },
        Err(e) => {
            // Check if it actually stopped despite script error
            let final_status = get_service_status_by_name(&name).await;
            if final_status == "stopped" {
                ServiceResult { success: true, error: None, name: Some(name) }
            } else {
                ServiceResult { success: false, error: Some(e), name: Some(name) }
            }
        }
    }
}

#[tauri::command]
pub async fn restart_service(lock: State<'_, ServiceLock>) -> Result<ServiceResult, String> {
    {
        let mut operating = lock.0.lock().map_err(|e| e.to_string())?;
        if *operating {
            return Ok(ServiceResult {
                success: false,
                error: Some("Une opération est déjà en cours. Veuillez patienter.".to_string()),
                name: None,
            });
        }
        *operating = true;
    }

    let result = restart_service_inner().await;

    if let Ok(mut operating) = lock.0.lock() {
        *operating = false;
    }

    Ok(result)
}

async fn restart_service_inner() -> ServiceResult {
    let name = match detect_service_name().await {
        Some(n) => n,
        None => return ServiceResult { success: false, error: Some("Service introuvable.".to_string()), name: None },
    };

    let status = get_service_status_by_name(&name).await;

    if status == "running" || status == "unknown" {
        // Get PID
        let query_ex = exec_file("sc.exe", &["queryex", &name], 10_000).await;
        let pid = parse_service_pid(&query_ex.stdout);

        // Build comprehensive restart script (mirrors serviceManager.ts)
        let mut restart_script = format!(
            "sc.exe failure \"{}\" reset= 0 actions= \"\"\r\n\
             sc.exe stop \"{}\"\r\n\
             $waited = 0\r\n\
             $stopped = $false\r\n\
             while ($waited -lt 15) {{\r\n\
               Start-Sleep -Seconds 1\r\n\
               $waited++\r\n\
               $state = (sc.exe query \"{}\" | Select-String \"STATE\").ToString()\r\n\
               if ($state -match \"STOPPED\") {{ $stopped = $true; break }}\r\n\
             }}\r\n\
             if (-not $stopped) {{\r\n",
            name, name, name
        );

        if let Some(pid_val) = pid {
            restart_script.push_str(&format!(
                "  Stop-Process -Id {} -Force -ErrorAction SilentlyContinue\r\n",
                pid_val
            ));
        }

        restart_script.push_str(
            "  Get-Process -Name \"BalanceAgentService\" -ErrorAction SilentlyContinue | Stop-Process -Force\r\n\
             Get-Process -Name \"BalenceAgentService\" -ErrorAction SilentlyContinue | Stop-Process -Force\r\n\
             }\r\n"
        );

        restart_script.push_str(&format!(
            "sc.exe failure \"{}\" reset= 86400 actions= restart/5000/restart/5000/restart/5000\r\n\
             Start-Sleep -Seconds 1\r\n\
             sc.exe start \"{}\"\r\n",
            name, name
        ));

        if let Err(e) = sudo_exec(&restart_script, 40_000).await {
            return ServiceResult { success: false, error: Some(e), name: Some(name) };
        }

        // Poll to confirm restart
        for _ in 0..5 {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            if get_service_status_by_name(&name).await == "running" {
                break;
            }
        }

        ServiceResult { success: true, error: None, name: Some(name) }
    } else {
        // If stopped, just start it
        start_service_inner().await
    }
}

#[tauri::command]
pub async fn install_service(app_handle: tauri::AppHandle) -> ServiceResult {
    let resource_path = app_handle
        .path()
        .resource_dir()
        .ok()
        .map(|p| p.join("install.bat"));

    let bat_path = match resource_path {
        Some(p) if p.exists() => p,
        _ => {
            return ServiceResult {
                success: false,
                error: Some("install.bat not found in resources".to_string()),
                name: None,
            };
        }
    };

    let bat_str = bat_path.to_string_lossy().to_string();
    let res = exec_file("cmd.exe", &["/c", &bat_str], 30_000).await;

    if res.exit_code != 0 {
        let err = if !res.stderr.is_empty() {
            res.stderr.trim().to_string()
        } else if !res.stdout.is_empty() {
            res.stdout.trim().to_string()
        } else {
            format!("Exit code {}", res.exit_code)
        };
        ServiceResult { success: false, error: Some(err), name: None }
    } else {
        ServiceResult { success: true, error: None, name: None }
    }
}

async fn get_service_status_by_name(name: &str) -> String {
    let res = exec_file("sc.exe", &["query", name], 10_000).await;
    if res.exit_code != 0 {
        "unknown".to_string()
    } else {
        parse_sc_query_state(&res.stdout)
    }
}

// Make path() available — Tauri v2 uses the Manager trait
use tauri::Manager;
