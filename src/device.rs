use serde::Deserialize;
use wmi::{WMIConnection, WMIResult};

#[derive(Deserialize)]
struct ComputerSystem {
    #[serde(rename = "Model")]
    model: Option<String>,
}

#[derive(Default, Deserialize)]
struct Bios {
    #[serde(rename = "SerialNumber")]
    serial_number: Option<String>,
    #[serde(rename = "SMBIOSBIOSVersion")]
    version: Option<String>,
}

/// The model, serial number, and BIOS version reported by Windows.
pub(crate) struct DeviceInfo {
    model: String,
    serial_number: String,
    bios_version: String,
}

impl DeviceInfo {
    pub(crate) fn model(&self) -> &str {
        &self.model
    }

    pub(crate) fn serial_number(&self) -> &str {
        &self.serial_number
    }

    pub(crate) fn bios_version(&self) -> &str {
        &self.bios_version
    }
}

pub(crate) fn read() -> WMIResult<DeviceInfo> {
    let connection = WMIConnection::new()?;
    let systems: Vec<ComputerSystem> =
        connection.raw_query("SELECT Model FROM Win32_ComputerSystem")?;
    let bios: Vec<Bios> =
        connection.raw_query("SELECT SerialNumber, SMBIOSBIOSVersion FROM Win32_BIOS")?;
    let Bios {
        serial_number,
        version,
    } = bios.into_iter().next().unwrap_or_default();
    Ok(DeviceInfo {
        model: display_value(systems.into_iter().next().and_then(|system| system.model)),
        serial_number: display_value(serial_number),
        bios_version: display_value(version),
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
