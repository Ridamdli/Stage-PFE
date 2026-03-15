use serde::Serialize;
use serialport::{available_ports, SerialPortType};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComPortInfo {
    pub path: String,
    pub manufacturer: Option<String>,
    pub serial_number: Option<String>,
    pub pnp_id: Option<String>,
    pub vendor_id: Option<String>,
    pub product_id: Option<String>,
    pub friendly_name: Option<String>,
}

#[derive(Serialize)]
pub struct TestComPortResponse {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[tauri::command]
pub async fn com_ports_list() -> Result<Vec<ComPortInfo>, String> {
    let ports = available_ports().map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    for port in ports {
        let mut info = ComPortInfo {
            path: port.port_name,
            manufacturer: None,
            serial_number: None,
            pnp_id: None,
            vendor_id: None,
            product_id: None,
            friendly_name: None,
        };
        if let SerialPortType::UsbPort(usb_info) = port.port_type {
            info.manufacturer = usb_info.manufacturer;
            info.serial_number = usb_info.serial_number;
            info.vendor_id = Some(format!("{:04X}", usb_info.vid));
            info.product_id = Some(format!("{:04X}", usb_info.pid));
        }
        result.push(info);
    }
    Ok(result)
}

#[tauri::command]
pub async fn com_ports_test(_port_path: String, _options: Option<serde_json::Value>) -> Result<TestComPortResponse, String> {
    Ok(TestComPortResponse {
        success: false,
        error: Some("Direct COM port testing via Electron is disabled for architectural compliance. Use API connection testing or the dashboard.".into()),
    })
}
