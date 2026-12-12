use std::{env, io};

fn main() -> io::Result<()> {
    const ICON: &str = "App.ico";
    const MANIFEST: &str = "App.manifest";

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return Err(io::Error::other(
            "AcerControl requires a Windows MSVC target",
        ));
    }

    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed={MANIFEST}");
    let mut resource = winres::WindowsResource::new();
    resource.set_icon(ICON).set_manifest_file(MANIFEST);
    resource.compile().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("failed to embed app resources: {error}"),
        )
    })
}
