use std::io;

fn main() -> io::Result<()> {
    const ICON: &str = "App.ico";
    println!("cargo:rerun-if-changed={ICON}");
    let mut resource = winres::WindowsResource::new();
    // 资源 ID 1：gpui 在 Windows 上用 LoadImage(模块句柄, 1, IMAGE_ICON) 取窗口图标。
    resource.set_icon(ICON);
    resource
        .compile()
        .map_err(|error| io::Error::new(error.kind(), format!("failed to embed {ICON}: {error}")))
}
