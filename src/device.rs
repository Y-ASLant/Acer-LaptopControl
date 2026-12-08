use serde::Deserialize;
use wmi::{WMIConnection, WMIResult};

#[derive(Deserialize)]
struct ComputerSystem {
    #[serde(rename = "Model")]
    model: Option<String>,
}

#[derive(Deserialize)]
struct Bios {
    #[serde(rename = "SerialNumber")]
    serial_number: Option<String>,
}

/// The model and serial number reported by Windows.
pub(crate) struct DeviceInfo {
    model: String,
    serial_number: String,
}

impl DeviceInfo {
    pub(crate) fn model(&self) -> &str {
        &self.model
    }

    pub(crate) fn serial_number(&self) -> &str {
        &self.serial_number
    }
}

pub(crate) fn read() -> WMIResult<DeviceInfo> {
    let connection = WMIConnection::new()?;
    let systems: Vec<ComputerSystem> =
        connection.raw_query("SELECT Model FROM Win32_ComputerSystem")?;
    let bios: Vec<Bios> = connection.raw_query("SELECT SerialNumber FROM Win32_BIOS")?;
    Ok(DeviceInfo {
        model: display_value(systems.into_iter().next().and_then(|system| system.model)),
        serial_number: display_value(bios.into_iter().next().and_then(|bios| bios.serial_number)),
    })
}

fn display_value(value: Option<String>) -> String {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("To Be Filled By O.E.M."))
        .unwrap_or("未提供")
        .to_owned()
}
