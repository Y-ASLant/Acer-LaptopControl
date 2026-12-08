#![cfg_attr(windows, windows_subsystem = "windows")]

mod battery;
mod device;
mod startup;

use gpui_kit::component::{
    ActiveTheme, Disableable, IconName, Sizable, TitleBar,
    button::{Button, ButtonVariants},
    description_list::DescriptionList,
    group_box::{GroupBox, GroupBoxVariants},
    h_flex,
    label::Label,
    switch::Switch,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::{
    Anchor, AnyView, AppContext as _, ClipboardEntry, ClipboardItem, Context, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, TaskExt as _, TitlebarOptions, Window,
    WindowBounds, WindowOptions, anchored, deferred, prelude::FluentBuilder, px, rems, size,
};
use std::{process::ExitCode, time::Duration};

const APP_NAME: &str = "AcerControl";

#[derive(Clone, Copy)]
enum Request {
    Read,
    Set(bool),
}

struct CopyFeedback {
    position: Point<Pixels>,
    tooltip: AnyView,
    _dismiss: Task<()>,
}

struct ChargeLimitView {
    status: Option<Result<battery::Status, SharedString>>,
    device: Option<wmi::WMIResult<device::DeviceInfo>>,
    pending: Option<Request>,
    serial_copy_feedback: Option<CopyFeedback>,
}

impl ChargeLimitView {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            status: None,
            device: None,
            pending: None,
            serial_copy_feedback: None,
        };
        view.request(Request::Read, cx);
        view
    }

    fn copy_serial(
        &mut self,
        serial: &str,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.write_to_clipboard(ClipboardItem::new_string(serial.to_owned()));
        let confirmed = cx.read_from_clipboard().is_some_and(|item| {
            matches!(item.entries.as_slice(), [ClipboardEntry::String(text)] if text.text().as_str() == serial)
        });
        if !confirmed {
            return;
        }

        let dismiss = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let _ = view.update(cx, |view, cx| {
                view.serial_copy_feedback = None;
                cx.notify();
            });
        });
        self.serial_copy_feedback = Some(CopyFeedback {
            position,
            tooltip: Tooltip::new("复制成功").build(window, cx),
            _dismiss: dismiss,
        });
        cx.notify();
    }

    fn request(&mut self, request: Request, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        self.pending = Some(request);
        cx.notify();

        cx.spawn(async move |view, cx| {
            let (status, device) = cx
                .background_spawn(async move {
                    match request {
                        Request::Read => (battery::read(), Some(device::read())),
                        Request::Set(enabled) => (battery::set(enabled), None),
                    }
                })
                .await;
            let _ = view.update(cx, |view, cx| {
                view.pending = None;
                if let Some(device) = device {
                    view.device = Some(device);
                }
                view.status = Some(status.map_err(|error| error.to_string().into()));
                cx.notify();
            });
        })
        .detach();
    }

    /// 开关本身表达开/关状态，只有校准、进行中与出错时才需要说明文字。
    fn status_text(&self) -> Option<SharedString> {
        match self.pending {
            Some(Request::Read) => Some("正在读取限充状态".into()),
            Some(Request::Set(_)) => Some("正在设置限充".into()),
            None => match self.status.as_ref()? {
                Ok(status) if status.is_calibrating() => Some("电池正在校准".into()),
                Ok(_) => None,
                Err(error) => Some(error.clone()),
            },
        }
    }
}

impl Render for ChargeLimitView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let busy = self.pending.is_some();
        let status_color = if !busy && matches!(self.status, Some(Err(_))) {
            theme.danger
        } else {
            theme.muted_foreground
        };
        let status = match self.status {
            Some(Ok(status)) => Some(status),
            _ => None,
        };
        let enabled = status.is_some_and(battery::Status::is_enabled);
        let editable = status.is_some_and(|status| !status.is_calibrating());

        let limit = h_flex()
            .gap_4()
            .child(
                Label::new("80% 充电上限")
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_1()
                    .min_w_0(),
            )
            .child(
                Switch::new("charge-limit")
                    .accessibility_label("80% 充电上限")
                    .checked(enabled)
                    .disabled(busy || !editable)
                    .on_change(cx.listener(|view, enabled, _, cx| {
                        view.request(Request::Set(*enabled), cx);
                    })),
            );

        let refresh = Button::new("refresh-status")
            .small()
            .ghost()
            .label("刷新状态")
            .disabled(busy)
            .on_click(cx.listener(|view, _, _, cx| {
                view.request(Request::Read, cx);
            }));

        let (model, serial_number, bios_version) = match &self.device {
            Some(Ok(device)) => (
                device.model(),
                device.serial_number(),
                device.bios_version(),
            ),
            Some(Err(_)) => ("读取失败", "读取失败", "读取失败"),
            None => ("读取中", "读取中", "读取中"),
        };
        let serial_text = SharedString::from(serial_number.to_owned());
        let serial = serial_text.clone();
        let bios_text = SharedString::from(format!("BIOS 版本：{bios_version}"));
        let bios_tooltip = bios_text.clone();
        let device_info = DescriptionList::horizontal()
            .columns(1)
            .small()
            .label_width(rems(5.))
            .item("型号", Label::new(model.to_owned()).into_any_element(), 1)
            .item(
                "序列号",
                h_flex()
                    .cursor_pointer()
                    .id("serial-number")
                    .when(self.serial_copy_feedback.is_none(), |this| {
                        this.tooltip(|window, cx| Tooltip::new("点击复制序列号").build(window, cx))
                    })
                    .on_click(
                        cx.listener(move |view, event: &gpui_kit::ClickEvent, window, cx| {
                            view.copy_serial(&serial, event.position(), window, cx);
                        }),
                    )
                    .child(Label::new(serial_text))
                    .into_any_element(),
                1,
            );

        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(window_title_bar(self.status_text(), status_color))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .id("main-content")
                    .overflow_y_scroll()
                    .p_3()
                    .gap_2()
                    .child(
                        GroupBox::new()
                            .id("charge-limit-panel")
                            .outline()
                            .child(limit),
                    )
                    .child(
                        GroupBox::new()
                            .id("device-panel")
                            .title(
                                h_flex()
                                    .gap_3()
                                    .child(
                                        Label::new("设备信息")
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .flex_shrink_0(),
                                    )
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .id("bios-version")
                                            .tooltip(move |window, cx| {
                                                Tooltip::new(bios_tooltip.clone()).build(window, cx)
                                            })
                                            .child(
                                                Label::new(bios_text)
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_sm()
                                                    .text_color(theme.muted_foreground),
                                            ),
                                    )
                                    .child(refresh.flex_shrink_0()),
                            )
                            .gap_2()
                            .child(device_info),
                    ),
            )
            .children(self.serial_copy_feedback.as_ref().map(|feedback| {
                deferred(
                    anchored()
                        .anchor(Anchor::BottomLeft)
                        .position(feedback.position)
                        .snap_to_window()
                        .child(feedback.tooltip.clone()),
                )
            }))
    }
}

fn window_title_bar(status: Option<SharedString>, status_color: Hsla) -> TitleBar {
    TitleBar::new()
        .window_controls(false)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_3()
                .pr_2()
                .child(Label::new(APP_NAME).text_sm().flex_shrink_0())
                .children(status.map(|text| {
                    let tooltip = text.clone();
                    h_flex()
                        .min_w_0()
                        .id("title-bar-status")
                        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                        .child(
                            Label::new(text)
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(status_color),
                        )
                })),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .gap_1()
                .pr_1()
                .occlude()
                .child(
                    Button::new("window-minimize")
                        .small()
                        .ghost()
                        .icon(IconName::WindowMinimize)
                        .accessibility_label("最小化")
                        .on_click(|_, window, _| window.minimize_window()),
                )
                .child(
                    Button::new("window-close")
                        .small()
                        .ghost()
                        .icon(IconName::WindowClose)
                        .accessibility_label("关闭窗口")
                        .on_click(|_, window, _| window.remove_window()),
                ),
        )
}

fn main() -> ExitCode {
    let _instance = match startup::prepare() {
        Ok(Some(instance)) => instance,
        Ok(None) => return ExitCode::SUCCESS,
        Err(error) => {
            startup::show_error(&error);
            return ExitCode::FAILURE;
        }
    };

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(APP_NAME.into()),
                    ..TitleBar::title_bar_options()
                }),
                window_bounds: Some(WindowBounds::centered(None, size(px(420.), px(210.)), cx)),
                is_resizable: false,
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |_, cx| cx.new(ChargeLimitView::new))
                .detach_and_log_err(cx);
        });
    ExitCode::SUCCESS
}
