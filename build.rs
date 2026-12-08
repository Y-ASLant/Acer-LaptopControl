use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    const ICON: &str = "App.ico";
    const MANIFEST: &str = "App.manifest";
    // rc.exe emits just this null-resource header when compiling an empty .rc.
    const EMPTY_RESOURCE: [u8; 32] = [
        0, 0, 0, 0, 32, 0, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0,
    ];

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return Err(io::Error::other(
            "AcerControl requires a Windows MSVC target",
        ));
    }
    let out_dir =
        env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("missing Cargo OUT_DIR"))?;
    // GPUI 0.3.16 links gpui.lib for its asInvoker manifest. The app's native
    // search directory takes precedence, so only our manifest is embedded.
    fs::write(PathBuf::from(out_dir).join("gpui.lib"), EMPTY_RESOURCE)?;

    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed={MANIFEST}");
    let mut resource = winres::WindowsResource::new();
    // 资源 ID 1：gpui 在 Windows 上用 LoadImage(模块句柄, 1, IMAGE_ICON) 取窗口图标。
    resource.set_icon(ICON).set_manifest_file(MANIFEST);
    resource.compile().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("failed to embed app resources: {error}"),
        )
    })
}
