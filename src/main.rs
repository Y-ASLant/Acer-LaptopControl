#![cfg_attr(windows, windows_subsystem = "windows")]

mod battery;
mod device;
mod startup;
mod view;

use cpui::{App, Color, FontSpec, Locale, Options, Theme, Ui};
use std::{process::ExitCode, sync::mpsc, thread};
use view::ChargeLimitView;

const APP_NAME: &str = "AcerControl";

#[derive(Clone, Copy)]
enum Request {
    Read,
    Set(bool),
}

struct Reply {
    status: Result<battery::Status, battery::BatteryError>,
    device: Option<wmi::WMIResult<device::DeviceInfo>>,
}

impl Request {
    fn run(self) -> Reply {
        let (status, device) = match self {
            Self::Read => (battery::read(), Some(device::read())),
            Self::Set(enabled) => (battery::set(enabled), None),
        };
        Reply { status, device }
    }
}

#[derive(Default)]
struct AcerControl {
    view: ChargeLimitView,
    pending: Option<(Request, mpsc::Receiver<Reply>)>,
}

impl AcerControl {
    fn request(&mut self, ui: &mut Ui<'_>, request: Request) {
        let (sender, receiver) = mpsc::channel();
        let waker = ui.waker();
        self.pending = Some((request, receiver));
        thread::spawn(move || {
            if sender.send(request.run()).is_ok() {
                waker.wake();
            }
        });
        ui.request_repaint();
    }
}

impl App for AcerControl {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if let Some((_, receiver)) = &self.pending {
            if let Ok(reply) = receiver.try_recv() {
                self.pending = None;
                self.view.status = Some(reply.status);
                if let Some(device) = reply.device {
                    self.view.device = Some(device);
                }
            }
        } else if self.view.status.is_none() {
            startup::configure_window(ui);
            self.request(ui, Request::Read);
        }

        let pending = self.pending.as_ref().map(|(request, _)| *request);
        if let Some(request) = self.view.show(ui, pending) {
            self.request(ui, request);
        }
    }
}

fn window_options() -> Options {
    let mut options = Options::new(APP_NAME)
        .size(448, 280)
        .centered()
        .decorations(false)
        .resizable(false)
        .locale(Locale::zh_cn())
        .font(FontSpec::Name("Microsoft YaHei UI".into()))
        .themes(
            Theme::light()
                .with_font_size(16)
                .with_accent(Color::hex(0x387821)),
            Theme::dark()
                .with_font_size(16)
                .with_accent(Color::hex(0x99d96b)),
        );
    options.fonts.cjk_language = Some("zh-CN".into());
    options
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

    match cpui::run(window_options(), AcerControl::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            startup::show_error(&std::io::Error::other(error));
            ExitCode::FAILURE
        }
    }
}
