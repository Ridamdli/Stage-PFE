use std::time::Duration;
use tokio::process::Command;

#[cfg(windows)]
// std::os::windows::process::CommandExt removed

#[derive(Debug, Clone, serde::Serialize)]
pub struct ExecResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

/// CREATE_NO_WINDOW flag to hide console windows on Windows.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Execute a program asynchronously with timeout, capturing stdout and stderr.
/// Mirrors the behaviour of `electron/main/utils/exec.ts`.
pub async fn exec_file(
    program: &str,
    args: &[&str],
    timeout_ms: u64,
) -> ExecResult {
    let timeout = Duration::from_millis(timeout_ms);

    let result = tokio::time::timeout(timeout, async {
        let mut cmd = Command::new(program);
        cmd.args(args);

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd.output().await;

        match output {
            Ok(o) => ExecResult {
                stdout: String::from_utf8_lossy(&o.stdout).to_string(),
                stderr: String::from_utf8_lossy(&o.stderr).to_string(),
                exit_code: o.status.code().unwrap_or(-1),
            },
            Err(e) => ExecResult {
                stdout: String::new(),
                stderr: format!("Failed to execute {}: {}", program, e),
                exit_code: -1,
            },
        }
    })
    .await;

    match result {
        Ok(r) => r,
        Err(_) => ExecResult {
            stdout: String::new(),
            stderr: format!("Command timed out after {}ms", timeout_ms),
            exit_code: -1,
        },
    }
}
