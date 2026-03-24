use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ComPortInfo {
    pub path: String,
    pub manufacturer: Option<String>,
    pub serial_number: Option<String>,
    pub product_id: Option<String>,
    pub vendor_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComPortTestResult {
    pub success: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub fn list_com_ports() -> Vec<ComPortInfo> {
    #[cfg(windows)]
    {
        match serialport::available_ports() {
            Ok(ports) => ports
                .into_iter()
                .map(|p| {
                    let (manufacturer, serial_number, product_id, vendor_id) = match &p.port_type {
                        serialport::SerialPortType::UsbPort(usb) => (
                            usb.manufacturer.clone(),
                            usb.serial_number.clone(),
                            Some(format!("{:04X}", usb.pid)),
                            Some(format!("{:04X}", usb.vid)),
                        ),
                        _ => (None, None, None, None),
                    };
                    ComPortInfo {
                        path: p.port_name,
                        manufacturer,
                        serial_number,
                        product_id,
                        vendor_id,
                    }
                })
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[tauri::command]
pub fn test_com_port(_path: String, _baud_rate: Option<u32>) -> ComPortTestResult {
    // Stub — matches current Electron implementation
    ComPortTestResult {
        success: false,
        error: Some(
            "Direct COM port testing is disabled for architectural compliance. \
             Use API connection testing or the dashboard."
                .to_string(),
        ),
    }
}
