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
    model: Option<String>,
    serial_number: Option<String>,
    bios_version: Option<String>,
}

impl DeviceInfo {
    pub(crate) fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    pub(crate) fn serial_number(&self) -> Option<&str> {
        self.serial_number.as_deref()
    }

    pub(crate) fn bios_version(&self) -> Option<&str> {
        self.bios_version.as_deref()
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
        model: systems
            .into_iter()
            .next()
            .and_then(|system| system.model)
            .and_then(reported_value),
        serial_number: serial_number.and_then(reported_value),
        bios_version: version.and_then(reported_value),
    })
}

fn reported_value(value: String) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("To Be Filled By O.E.M.") {
        None
    } else if trimmed.len() == value.len() {
        Some(value)
    } else {
        Some(trimmed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::reported_value;

    #[test]
    fn ignores_oem_placeholders_with_whitespace() {
        assert_eq!(reported_value(" \tto be filled by o.e.m. ".into()), None);
    }

    #[test]
    fn ignores_blank_reported_values() {
        assert_eq!(reported_value(" \t ".into()), None);
    }
}
