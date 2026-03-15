use std::fs;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn sudo_exec(script: &str) -> Result<String, String> {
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
        return Err("Elevation command failed".to_string());
    }

    Ok("Command executed".to_string())
}
