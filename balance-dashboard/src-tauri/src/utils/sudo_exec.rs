use std::env;
// PathBuf import removed
use tokio::fs;

use super::exec::exec_file;

/// Execute a PowerShell script with elevated privileges (UAC prompt).
/// Mirrors the behaviour of `electron/main/utils/sudoExec.ts`.
///
/// Writes the `command` string to a temporary .ps1 file, then invokes
/// `Start-Process powershell.exe -Verb RunAs` to execute it elevated.
pub async fn sudo_exec(command: &str, timeout_ms: u64) -> Result<String, String> {
    let tmp_dir = env::temp_dir();
    let filename = format!(
        "elevated_cmd_{}_{}.ps1",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
        rand_suffix()
    );
    let ps_path = tmp_dir.join(&filename);

    // Write the script to a temp file
    fs::write(&ps_path, command)
        .await
        .map_err(|e| format!("Failed to write temp script: {}", e))?;

    let ps_path_str = ps_path.to_string_lossy().to_string();

    let ps_command = format!(
        "Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', '{}' -Verb RunAs -WindowStyle Hidden -Wait",
        ps_path_str
    );

    let result = exec_file(
        "powershell.exe",
        &[
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &ps_command,
        ],
        timeout_ms,
    )
    .await;

    // Clean up temp file
    let _ = fs::remove_file(&ps_path).await;

    if result.exit_code != 0 && !result.stderr.is_empty() {
        Err(format!("Elevation failed: {}", result.stderr))
    } else {
        Ok("Command executed with elevated privileges.".to_string())
    }
}

// temp_dir removed

fn rand_suffix() -> u32 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    std::time::SystemTime::now().hash(&mut hasher);
    std::thread::current().id().hash(&mut hasher);
    (hasher.finish() % 10000) as u32
}
