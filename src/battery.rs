use serde::{Deserialize, Serialize};
use thiserror::Error;
use wmi::{WMIConnection, WMIError};

const INTERNAL_BATTERY: u8 = 1;
const QUERY_FUNCTIONS: u8 = 1;
const CHARGE_LIMIT: u8 = 1;
const CALIBRATION: u8 = 2;

/// The battery settings reported by the firmware.
#[derive(Clone, Copy)]
pub(crate) struct Status {
    enabled: bool,
    calibrating: bool,
}

impl Status {
    pub(crate) fn is_enabled(self) -> bool {
        self.enabled
    }

    pub(crate) fn is_calibrating(self) -> bool {
        self.calibrating
    }
}

#[derive(Debug, Error)]
pub(crate) enum BatteryError {
    #[error("请以管理员身份运行 AcerControl。")]
    AccessDenied,
    #[error("固件未提供 80% 限充功能。")]
    Unsupported,
    #[error("电池正在校准，完成后再调整限充。")]
    Calibrating,
    #[error("固件返回的限充状态不完整。")]
    InvalidResponse,
    #[error("无法读取限充状态（错误码 {0}）。")]
    ReadFailed(u8),
    #[error("无法更改限充设置（错误码 {0}）。")]
    WriteFailed(u16),
    #[error("固件回读的限充状态与设置不符。")]
    NotConfirmed,
    #[error("无法访问 Acer 电池接口（{0}）。")]
    Wmi(WMIError),
}

impl From<WMIError> for BatteryError {
    fn from(error: WMIError) -> Self {
        match error {
            WMIError::HResultError { hres } if matches!(hres as u32, 0x8004_1003 | 0x8007_0005) => {
                Self::AccessDenied
            }
            WMIError::HResultError { hres } if hres as u32 == 0x8004_1010 => Self::Unsupported,
            error => Self::Wmi(error),
        }
    }
}

type Result<T> = std::result::Result<T, BatteryError>;

#[derive(Deserialize)]
#[serde(rename = "BatteryControl")]
struct BatteryControl {
    #[serde(rename = "__Path")]
    path: String,
    #[serde(rename = "Active")]
    active: bool,
}

#[derive(Serialize)]
struct StatusRequest {
    #[serde(rename = "uBatteryNo")]
    battery: u8,
    #[serde(rename = "uFunctionQuery")]
    query: u8,
    #[serde(rename = "uReserved")]
    reserved: Vec<u8>,
}

#[derive(Deserialize)]
struct StatusResponse {
    #[serde(rename = "uFunctionList")]
    functions: u8,
    #[serde(rename = "uFunctionStatus")]
    states: Vec<u8>,
    #[serde(rename = "uReturn")]
    result: Vec<u8>,
}

#[derive(Serialize)]
struct LimitRequest {
    #[serde(rename = "uBatteryNo")]
    battery: u8,
    #[serde(rename = "uFunctionMask")]
    function: u8,
    #[serde(rename = "uFunctionStatus")]
    state: u8,
    #[serde(rename = "uReservedIn")]
    reserved: Vec<u8>,
}

#[derive(Deserialize)]
struct LimitResponse {
    #[serde(rename = "uReturn")]
    result: u16,
}

struct Controller {
    connection: WMIConnection,
    battery: BatteryControl,
}

impl Controller {
    fn connect() -> Result<Self> {
        let connection = WMIConnection::with_namespace_path(r"ROOT\WMI")?;
        let batteries: Vec<BatteryControl> =
            connection.raw_query("SELECT * FROM BatteryControl")?;
        let battery = batteries
            .into_iter()
            .find(|battery| battery.active)
            .ok_or(BatteryError::Unsupported)?;
        Ok(Self {
            connection,
            battery,
        })
    }

    fn status(&self) -> Result<Status> {
        let response: StatusResponse = self.connection.exec_instance_method::<BatteryControl, _>(
            &self.battery.path,
            "GetBatteryHealthControlStatus",
            StatusRequest {
                battery: INTERNAL_BATTERY,
                query: QUERY_FUNCTIONS,
                reserved: vec![0; 2],
            },
        )?;
        match response.result.first() {
            Some(0) => {}
            Some(&code) => return Err(BatteryError::ReadFailed(code)),
            None => return Err(BatteryError::InvalidResponse),
        }
        if response.functions & CHARGE_LIMIT == 0 {
            return Err(BatteryError::Unsupported);
        }
        let [enabled, calibrating, ..] = response.states.as_slice() else {
            return Err(BatteryError::InvalidResponse);
        };
        Ok(Status {
            enabled: *enabled != 0,
            calibrating: response.functions & CALIBRATION != 0 && *calibrating != 0,
        })
    }
}

/// Read the current 80% limit from the active internal battery controller.
pub(crate) fn read() -> Result<Status> {
    Controller::connect()?.status()
}

/// Apply the requested limit and return the confirmed firmware state.
pub(crate) fn set(enabled: bool) -> Result<Status> {
    let controller = Controller::connect()?;
    let status = controller.status()?;
    if status.is_enabled() == enabled {
        return Ok(status);
    }
    if status.is_calibrating() {
        return Err(BatteryError::Calibrating);
    }

    let response: LimitResponse = controller
        .connection
        .exec_instance_method::<BatteryControl, _>(
            &controller.battery.path,
            "SetBatteryHealthControl",
            LimitRequest {
                battery: INTERNAL_BATTERY,
                function: CHARGE_LIMIT,
                state: u8::from(enabled),
                reserved: vec![0; 5],
            },
        )?;
    if response.result != 0 {
        return Err(BatteryError::WriteFailed(response.result));
    }
    let status = controller.status()?;
    if status.is_enabled() != enabled {
        return Err(BatteryError::NotConfirmed);
    }
    Ok(status)
}
