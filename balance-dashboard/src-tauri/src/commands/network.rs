use std::os::windows::process::CommandExt;
use std::process::Command;
use crate::commands::utils::CREATE_NO_WINDOW;

#[tauri::command]
pub async fn network_get_ips() -> Result<Vec<String>, String> {
    // Enumerates network interfaces using PowerShell Get-NetIPAddress
    let script = "$items = Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.InterfaceAlias -notmatch 'Loopback' }; $items.IPAddress | ConvertTo-Json";
    
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let out = match output {
        Ok(o) => o,
        Err(_) => return Ok(Vec::new()),
    };

    if !out.status.success() {
        return Ok(Vec::new());
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Result<serde_json::Value, _> = serde_json::from_str(&stdout);

    let mut ips = Vec::new();
    if let Ok(val) = parsed {
        if let Some(arr) = val.as_array() {
            for i in arr {
                if let Some(s) = i.as_str() {
                    ips.push(s.to_string());
                }
            }
        } else if let Some(s) = val.as_str() {
            ips.push(s.to_string());
        }
    }

    Ok(ips)
}
