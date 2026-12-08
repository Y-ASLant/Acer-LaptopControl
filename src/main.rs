#![cfg_attr(windows, windows_subsystem = "windows")]

mod battery;
mod device;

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
    AppContext as _, ClipboardItem, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    TaskExt as _, TitlebarOptions, Window, WindowBounds, WindowOptions, px, rems, size,
};

const APP_NAME: &str = "AcerControl";

#[derive(Clone, Copy)]
enum Request {
    Read,
    Set(bool),
}

struct ChargeLimitView {
    status: Option<battery::Status>,
    device: Option<wmi::WMIResult<device::DeviceInfo>>,
    pending: Option<Request>,
    error: Option<SharedString>,
}

impl ChargeLimitView {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            status: None,
            device: None,
            pending: None,
            error: None,
        };
        view.request(Request::Read, cx);
        view
    }

    fn request(&mut self, request: Request, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        self.pending = Some(request);
        self.error = None;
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
                match status {
                    Ok(status) => view.status = Some(status),
                    Err(error) => {
                        view.status = None;
                        view.error = Some(error.to_string().into());
                    }
                }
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
            None => match self.status {
                Some(status) if status.is_calibrating() => Some("电池正在校准".into()),
                Some(_) => None,
                None => Some(self.error.clone().unwrap_or_else(|| "状态未知".into())),
            },
        }
    }
}

impl Render for ChargeLimitView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let status_color = if self.error.is_some() {
            theme.danger
        } else {
            theme.muted_foreground
        };
        let busy = self.pending.is_some();
        let enabled = self.status.is_some_and(battery::Status::is_enabled);
        let editable = self.status.is_some_and(|status| !status.is_calibrating());

        let limit = h_flex()
            .gap_4()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        Label::new("80% 充电上限")
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .children(
                        self.status_text()
                            .map(|text| Label::new(text).text_sm().text_color(status_color)),
                    ),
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

        let (model, serial_number) = match &self.device {
            Some(Ok(device)) => (device.model(), device.serial_number()),
            Some(Err(_)) => ("读取失败", "读取失败"),
            None => ("读取中", "读取中"),
        };
        let serial = serial_number.to_owned();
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
                    .tooltip(|window, cx| Tooltip::new("点击复制序列号").build(window, cx))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(serial.clone()));
                    }))
                    .child(Label::new(serial_number.to_owned()))
                    .into_any_element(),
                1,
            );

        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(window_title_bar())
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .gap_4()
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
                                    .justify_between()
                                    .child(
                                        Label::new("设备信息")
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM),
                                    )
                                    .child(refresh),
                            )
                            .gap_2()
                            .child(device_info),
                    ),
            )
    }
}

fn window_title_bar() -> TitleBar {
    TitleBar::new()
        .window_controls(false)
        .child(Label::new(APP_NAME).text_sm())
        .child(
            h_flex()
                .gap_1()
                .pr_1()
                .occlude()
                .child(
                    Button::new("window-minimize")
                        .small()
                        .ghost()
                        .icon(IconName::WindowMinimize)
                        .accessibility_label("最小化")
                        .tooltip("最小化")
                        .on_click(|_, window, _| window.minimize_window()),
                )
                .child(
                    Button::new("window-close")
                        .small()
                        .ghost()
                        .icon(IconName::WindowClose)
                        .accessibility_label("关闭窗口")
                        .tooltip("关闭窗口")
                        .on_click(|_, window, _| window.remove_window()),
                ),
        )
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(APP_NAME.into()),
                    ..TitleBar::title_bar_options()
                }),
                window_bounds: Some(WindowBounds::centered(None, size(px(420.), px(260.)), cx)),
                window_min_size: Some(size(px(360.), px(250.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |_, cx| cx.new(ChargeLimitView::new))
                .detach_and_log_err(cx);
        });
}
