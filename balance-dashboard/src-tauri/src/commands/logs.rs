use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter};
use tokio::time::{sleep, Duration};
use crate::commands::utils::CREATE_NO_WINDOW;

static IS_SUBSCRIBED: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize, Clone)]
pub struct LogEntry {
    pub time: String,
    pub level: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub message: String,
}

fn to_level(entry_type: Option<&str>) -> String {
    let v = entry_type.unwrap_or("").to_lowercase();
    if v.contains("error") {
        return "Error".to_string();
    }
    if v.contains("warn") {
        return "Warning".to_string();
    }
    if v.contains("information") || v.contains("info") {
        return "Information".to_string();
    }
    "Unknown".to_string()
}

fn fetch_recent_logs(newest: u32, source: &str) -> Vec<LogEntry> {
    let script = format!(
        "$ErrorActionPreference = 'Stop'; \
        $items = Get-EventLog -LogName Application -Newest {} -Source '{}'; \
        $items | Select-Object TimeGenerated, EntryType, Source, Message | ConvertTo-Json -Depth 3",
        newest, source
    );

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let out = match output {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };

    if !out.status.success() {
        return Vec::new();
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Result<serde_json::Value, _> = serde_json::from_str(&stdout);

    let mut entries = Vec::new();
    if let Ok(val) = parsed {
        let items = if let Some(arr) = val.as_array() {
            arr.clone()
        } else if val.is_object() {
            vec![val]
        } else {
            Vec::new()
        };

        for i in items {
            let obj = match i.as_object() {
                Some(o) => o,
                None => continue,
            };

            let time = obj.get("TimeGenerated")
                .and_then(|t| t.get("value"))
                .and_then(|v| v.as_str())
                .or_else(|| obj.get("TimeGenerated").and_then(|v| v.as_str()))
                .unwrap_or("")
                .to_string();

            let entry_type = obj.get("EntryType").and_then(|v| v.as_str());

            let source_str = obj.get("Source").and_then(|v| v.as_str()).map(|s| s.to_string());

            let message = obj.get("Message").and_then(|v| v.as_str()).unwrap_or("").to_string();

            entries.push(LogEntry {
                time,
                level: to_level(entry_type),
                source: source_str,
                message,
            });
        }
    }
    entries
}

#[tauri::command]
pub async fn logs_get_recent(newest: Option<u32>, source: Option<String>) -> Result<Vec<LogEntry>, String> {
    let n = newest.unwrap_or(100);
    let s = source.unwrap_or_else(|| "BalanceAgentService".to_string());
    Ok(fetch_recent_logs(n, &s))
}

fn fingerprint(entry: &LogEntry) -> String {
    format!("{}::{}::{}::{}", entry.time, entry.level, entry.source.as_deref().unwrap_or(""), entry.message)
}

#[derive(Serialize)]
pub struct SubscribeResponse {
    pub success: bool,
}

#[tauri::command]
pub async fn logs_subscribe(app: AppHandle, interval_ms: Option<u64>, source: Option<String>) -> Result<SubscribeResponse, String> {
    // Basic implementation: span a background task that polls and emits.
    // In a real app we might need to track subscribers, but here we just spawn it.
    IS_SUBSCRIBED.store(true, Ordering::SeqCst);
    let interval = interval_ms.unwrap_or(3000).max(1000);
    let s = source.unwrap_or_else(|| "BalanceAgentService".to_string());

    tauri::async_runtime::spawn(async move {
        let mut last_fp = String::new();
        loop {
            if !IS_SUBSCRIBED.load(Ordering::SeqCst) {
                break;
            }
            sleep(Duration::from_millis(interval)).await;
            if !IS_SUBSCRIBED.load(Ordering::SeqCst) {
                break;
            }
            
            let recent = fetch_recent_logs(25, &s);
            if recent.is_empty() {
                continue;
            }

            let newest = &recent[0];
            let fp = fingerprint(newest);
            
            if fp == last_fp {
                continue;
            }
            
            last_fp = fp;
            let _ = app.emit("logs:new-entries", recent);
        }
    });

    Ok(SubscribeResponse { success: true })
}

#[tauri::command]
pub async fn logs_unsubscribe() -> Result<SubscribeResponse, String> {
    IS_SUBSCRIBED.store(false, Ordering::SeqCst);
    Ok(SubscribeResponse { success: true })
}
