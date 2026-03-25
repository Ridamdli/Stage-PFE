use serde::Serialize;
use std::time::Duration;

use super::config::read_ini_config;

#[derive(Debug, Clone, Serialize)]
pub struct ApiResponse {
    pub ok: bool,
    pub status: u16,
    pub body: serde_json::Value,
}

struct ApiSettings {
    host: String,
    port: u16,
    timeout_ms: u64,
}

fn to_number(v: &serde_json::Value) -> Option<f64> {
    match v {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn get_api_settings_from_ini(data: &serde_json::Value) -> ApiSettings {
    let defaults = ApiSettings {
        host: "localhost".to_string(),
        port: 5001,
        timeout_ms: 3000,
    };

    let api = match data.get("api") {
        Some(v) if v.is_object() => v,
        _ => return defaults,
    };

    let host = api
        .get("host")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or(defaults.host);

    let port = api
        .get("port")
        .and_then(|v| to_number(v))
        .map(|n| n as u16)
        .unwrap_or(defaults.port);

    let timeout_ms = api
        .get("timeout")
        .and_then(|v| to_number(v))
        .map(|n| n as u64)
        .unwrap_or(defaults.timeout_ms);

    ApiSettings { host, port, timeout_ms }
}

async fn get_base_url_and_timeout() -> (String, u64) {
    let config = read_ini_config().await;
    let settings = get_api_settings_from_ini(&config.data);
    (
        format!("http://{}:{}", settings.host, settings.port),
        settings.timeout_ms,
    )
}

async fn get_json(url: &str, timeout_ms: u64) -> ApiResponse {
    let client = reqwest::Client::new();
    let result = tokio::time::timeout(
        Duration::from_millis(timeout_ms),
        client.get(url).send(),
    )
    .await;

    match result {
        Ok(Ok(response)) => {
            let status = response.status().as_u16();
            let ok = response.status().is_success();
            let body = response
                .json::<serde_json::Value>()
                .await
                .unwrap_or_else(|_| serde_json::json!({}));
            ApiResponse { ok, status, body }
        }
        Ok(Err(e)) => ApiResponse {
            ok: false,
            status: 0,
            body: serde_json::json!({ "message": e.to_string() }),
        },
        Err(_) => ApiResponse {
            ok: false,
            status: 0,
            body: serde_json::json!({ "message": format!("Request timed out after {}ms", timeout_ms) }),
        },
    }
}

#[tauri::command]
pub async fn get_balance_health() -> ApiResponse {
    let (base_url, timeout_ms) = get_base_url_and_timeout().await;
    get_json(&format!("{}/api/health", base_url), timeout_ms).await
}

#[tauri::command]
pub async fn get_balance_weight() -> ApiResponse {
    let (base_url, timeout_ms) = get_base_url_and_timeout().await;
    get_json(&format!("{}/api/balance/reception", base_url), timeout_ms).await
}

#[tauri::command]
pub async fn test_api_connection(host: String, port: u16) -> bool {
    let url = format!("http://{}:{}/api/health", host, port);
    let res = get_json(&url, 1500).await;
    res.ok
}

#[tauri::command]
pub async fn get_network_ips() -> Vec<String> {
    let mut ips = Vec::new();

    // Get the primary local IP by creating a UDP socket that "connects" to an external address.
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                let ip = addr.ip().to_string();
                if ip != "127.0.0.1" && !ips.contains(&ip) {
                    ips.push(ip);
                }
            }
        }
    }

    // Parse ipconfig output to get all IPv4 addresses reliably on Windows
    let res = crate::utils::exec::exec_file("ipconfig", &[], 5000).await;
    if res.exit_code == 0 {
        for line in res.stdout.lines() {
            // Check for IPv4 in multiple languages (English/French common)
            if line.contains("IPv4") || line.contains("IP v4") {
                if let Some(ip_part) = line.split(':').last() {
                    let ip = ip_part.trim().to_string();
                    if !ip.is_empty() && ip != "127.0.0.1" && !ips.contains(&ip) {
                        ips.push(ip);
                    }
                }
            }
        }
    }

    ips
}
