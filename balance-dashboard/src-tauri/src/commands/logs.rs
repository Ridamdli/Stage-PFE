use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;
use tauri::{AppHandle, Emitter};

use crate::utils::exec::exec_file;

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub time: String,
    pub level: String,
    pub source: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubscribeResult {
    pub success: bool,
    pub error: Option<String>,
}

/// Shared state for managing the log subscription background task.
pub struct LogSubscription {
    pub cancel_flag: Arc<AtomicBool>,
    pub active: Mutex<bool>,
}

impl Default for LogSubscription {
    fn default() -> Self {
        Self {
            cancel_flag: Arc::new(AtomicBool::new(false)),
            active: Mutex::new(false),
        }
    }
}

fn to_level(entry_type: &str) -> String {
    let v = entry_type.to_lowercase();
    if v.contains("error") {
        "Error".to_string()
    } else if v.contains("warn") {
        "Warning".to_string()
    } else if v.contains("information") || v.contains("info") {
        "Information".to_string()
    } else {
        "Unknown".to_string()
    }
}

async fn get_recent_logs_inner(newest: u32, source: &str) -> Vec<LogEntry> {
    let script = format!(
        "$ErrorActionPreference = 'Stop'; \
         $items = Get-EventLog -LogName Application -Newest {} -Source '{}'; \
         $items | Select-Object TimeGenerated, EntryType, Source, Message | ConvertTo-Json -Depth 3",
        newest, source
    );

    let res = exec_file(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", &script],
        20_000,
    )
    .await;

    if res.exit_code != 0 {
        return Vec::new();
    }

    parse_log_json(&res.stdout)
}

fn parse_log_json(stdout: &str) -> Vec<LogEntry> {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let parsed: serde_json::Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };

    let items = match &parsed {
        serde_json::Value::Array(arr) => arr.clone(),
        obj @ serde_json::Value::Object(_) => vec![obj.clone()],
        _ => return Vec::new(),
    };

    items
        .iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            Some(LogEntry {
                time: obj
                    .get("TimeGenerated")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                level: to_level(
                    obj.get("EntryType")
                        .and_then(|v| v.as_str())
                        .unwrap_or(""),
                ),
                source: obj.get("Source").and_then(|v| v.as_str()).map(|s| s.to_string()),
                message: obj
                    .get("Message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect()
}

fn fingerprint(entry: &LogEntry) -> String {
    format!(
        "{}::{}::{}::{}",
        entry.time,
        entry.level,
        entry.source.as_deref().unwrap_or(""),
        entry.message
    )
}

#[tauri::command]
pub async fn get_recent_logs(
    newest: Option<u32>,
    source: Option<String>,
) -> Vec<LogEntry> {
    let n = newest.unwrap_or(100);
    let s = source.unwrap_or_else(|| "BalanceAgentService".to_string());
    get_recent_logs_inner(n, &s).await
}

#[tauri::command]
pub async fn subscribe_logs(
    app_handle: AppHandle,
    sub: tauri::State<'_, LogSubscription>,
    interval_ms: Option<u64>,
    source: Option<String>,
) -> Result<SubscribeResult, String> {
    // Cancel any existing subscription
    sub.cancel_flag.store(true, Ordering::SeqCst);
    // Brief delay so the old task can exit
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    let interval = std::cmp::max(1000, interval_ms.unwrap_or(3000));
    let src = source.unwrap_or_else(|| "BalanceAgentService".to_string());

    // Reset cancel flag
    sub.cancel_flag.store(false, Ordering::SeqCst);
    let cancel = Arc::clone(&sub.cancel_flag);

    {
        let mut active = sub.active.lock().await;
        *active = true;
    }

    let handle = app_handle.clone();
    // Removed unused sub_active

    tokio::spawn(async move {
        let mut last_fingerprint: Option<String> = None;

        loop {
            if cancel.load(Ordering::SeqCst) {
                break;
            }

            tokio::time::sleep(std::time::Duration::from_millis(interval)).await;

            if cancel.load(Ordering::SeqCst) {
                break;
            }

            let recent = get_recent_logs_inner(25, &src).await;
            if recent.is_empty() {
                continue;
            }

            let newest_fp = fingerprint(&recent[0]);
            if last_fingerprint.as_deref() == Some(&newest_fp) {
                continue;
            }

            last_fingerprint = Some(newest_fp);
            let _ = handle.emit("logs:new-entries", &recent);
        }
    });

    Ok(SubscribeResult { success: true, error: None })
}

#[tauri::command]
pub async fn unsubscribe_logs(
    sub: tauri::State<'_, LogSubscription>,
) -> Result<SubscribeResult, String> {
    sub.cancel_flag.store(true, Ordering::SeqCst);
    {
        let mut active = sub.active.lock().await;
        *active = false;
    }
    Ok(SubscribeResult { success: true, error: None })
}
