use super::{APP_NAME, Request, battery, device};
use cpui::{Color, CursorIcon, IconName, Ui};
use std::time::Duration;

const LIMIT: &str = "80% 充电上限";

#[derive(Default)]
pub(super) struct ChargeLimitView {
    pub(super) status: Option<Result<battery::Status, battery::BatteryError>>,
    pub(super) device: Option<wmi::WMIResult<device::DeviceInfo>>,
    copy_started: Option<Duration>,
}

impl ChargeLimitView {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, pending: Option<Request>) -> Option<Request> {
        self.confirm_copy(ui);
        ui.column().fill().bg_surface().children(|ui| {
            let unsupported = pending.is_none()
                && matches!(self.status, Some(Err(battery::BatteryError::Unsupported)));
            title_bar(ui, unsupported);
            ui.separator();
            ui.column().fill().px(20).pb(12).children(|ui| {
                let change = self.limit(ui, pending);
                ui.separator();
                let refresh = ui
                    .row()
                    .w_fill()
                    .min_h(42)
                    .justify_between()
                    .children(|ui| {
                        ui.text("设备信息").font_semibold();
                        ui.button("刷新状态")
                            .icon(IconName::Refresh)
                            .ghost()
                            .loading(matches!(pending, Some(Request::Read)))
                            .disabled(pending.is_some())
                            .clicked()
                    });
                self.device_info(ui);
                change.or_else(|| refresh.then_some(Request::Read))
            })
        })
    }

    fn limit(&self, ui: &mut Ui<'_>, pending: Option<Request>) -> Option<Request> {
        let theme = ui.theme();
        let status = self.status.as_ref().and_then(|s| s.as_ref().ok());
        let mut enabled = status.is_some_and(|s| s.is_enabled());
        let editable = pending.is_none() && status.is_some_and(|s| !s.is_calibrating());
        ui.row()
            .w_fill()
            .min_h(72)
            .gap(12)
            .children(|ui| {
                ui.column().w_fill().gap(2).children(|ui| {
                    ui.heading(LIMIT)
                        .text_size(18)
                        .font_semibold()
                        .line_height(26)
                        .w_fill()
                        .truncate();
                    match (pending, &self.status) {
                        (Some(Request::Read), _) => {
                            status_line(ui, "正在读取限充状态", theme.muted_foreground)
                        }
                        (Some(Request::Set(_)), _) => {
                            status_line(ui, "正在设置限充", theme.muted_foreground)
                        }
                        (_, Some(Err(battery::BatteryError::Unsupported))) => {}
                        (_, Some(Err(error))) => status_line(ui, error, theme.danger),
                        (_, Some(Ok(s))) if s.is_calibrating() => {
                            status_line(ui, "电池正在校准", theme.warning)
                        }
                        _ if enabled => status_line(ui, "已开启", theme.accent),
                        _ => status_line(ui, "已关闭", theme.muted_foreground),
                    }
                });
                ui.switch(&mut enabled, "")
                    .aria_label(LIMIT)
                    .disabled(!editable)
                    .changed()
            })
            .then_some(Request::Set(enabled))
    }

    fn device_info(&mut self, ui: &mut Ui<'_>) {
        let (info, unavailable) = match &self.device {
            Some(Ok(info)) => (Some(info), "未提供"),
            Some(Err(_)) => (None, "读取失败"),
            None => (None, "读取中"),
        };
        let model = info
            .and_then(device::DeviceInfo::model)
            .unwrap_or(unavailable);
        let serial = info.and_then(device::DeviceInfo::serial_number);
        let bios = info
            .and_then(device::DeviceInfo::bios_version)
            .unwrap_or(unavailable);
        ui.scroll().fill().children(|ui| {
            info_row(ui, "型号", |ui| {
                ui.text(model).w_fill().truncate().tooltip(model);
            });
            info_row(ui, "序列号", |ui| {
                if let Some(serial) = serial {
                    if serial_number(ui, serial) {
                        ui.copy_text(serial);
                        self.copy_started = Some(ui.elapsed());
                        ui.request_repaint();
                    }
                } else {
                    ui.text(unavailable);
                }
            });
            info_row(ui, "BIOS 版本", |ui| {
                ui.text(bios).w_fill().truncate().tooltip(bios);
            });
        });
    }

    // CPUI writes the clipboard after the frame, which can contain several layout passes.
    fn confirm_copy(&mut self, ui: &mut Ui<'_>) {
        if let Some(started) = self.copy_started {
            if ui.elapsed() == started {
                ui.request_repaint();
                return;
            }
            self.copy_started = None;
            let serial = self
                .device
                .as_ref()
                .and_then(|d| d.as_ref().ok())
                .and_then(device::DeviceInfo::serial_number);
            if serial.is_some() && ui.clipboard_text().as_deref() == serial {
                ui.toast("复制成功")
                    .success()
                    .duration(Duration::from_secs(2));
            } else {
                ui.toast("复制失败")
                    .danger()
                    .duration(Duration::from_secs(2));
            }
        }
    }
}

fn status_line(ui: &mut Ui<'_>, message: impl std::fmt::Display, color: Color) {
    ui.text(&message)
        .text_color(color)
        .line_height(24)
        .w_fill()
        .truncate()
        .tooltip(&message);
}

fn title_bar(ui: &mut Ui<'_>, unsupported: bool) {
    let theme = ui.theme();
    ui.row().w_fill().min_h(44).pr(6).gap(6).children(|ui| {
        // Container::drag_window also maximizes on double-click, even for fixed windows.
        let (_, caption) = ui
            .row()
            .w_fill()
            .min_h(44)
            .pl(18)
            .gap(6)
            .children_with_response(|ui| {
                ui.icon(IconName::Battery).size(20).text_color(theme.accent);
                ui.text(APP_NAME).font_semibold();
                if unsupported {
                    ui.text(battery::BatteryError::Unsupported)
                        .text_color(theme.danger)
                        .w_fill()
                        .truncate();
                }
            });
        if caption.pressed() {
            ui.drag_window();
        }
        if caption.secondary_clicked()
            && let Some((x, y)) = ui.pointer()
        {
            ui.show_window_menu(x, y);
        }
        if window_button(ui, "最小化", IconName::Minus) {
            ui.minimize_window();
        }
        if window_button(ui, "关闭", IconName::Close) {
            ui.request_close();
        }
    });
}

fn window_button(ui: &mut Ui<'_>, label: &str, icon: IconName) -> bool {
    ui.button(label)
        .icon(icon)
        .icon_only()
        .ghost()
        .tooltip(label)
        .clicked()
}

fn info_row(ui: &mut Ui<'_>, label: &str, value: impl FnOnce(&mut Ui<'_>)) {
    ui.row().w_fill().min_h(34).line_height(24).children(|ui| {
        let theme = ui.theme();
        let color = theme.muted_foreground.mix(theme.foreground, 0.25);
        ui.text(label).text_color(color).w(theme.font_size * 6.0);
        value(ui);
    });
}

fn serial_number(ui: &mut Ui<'_>, serial: &str) -> bool {
    let (copy, row) = ui.row().w_fill().gap(6).children_with_response(|ui| {
        ui.text(serial).w_fill().truncate();
        ui.button("复制序列号")
            .small()
            .ghost()
            .icon(IconName::Copy)
            .icon_only()
            .tooltip("复制序列号")
            .clicked()
    });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    copy || row.clicked()
}
