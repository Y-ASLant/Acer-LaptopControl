fn main() {
    println!("cargo:rerun-if-changed=App.ico");
    let mut resource = winres::WindowsResource::new();
    // 资源 ID 1：gpui 在 Windows 上用 LoadImage(模块句柄, 1, IMAGE_ICON) 取窗口图标。
    resource.set_icon("App.ico");
    resource
        .compile()
        .expect("failed to embed App.ico into the executable");
}
