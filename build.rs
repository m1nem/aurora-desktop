fn main() {
    println!("cargo:rerun-if-changed=packaging/windows/auroramp.ico");

    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
            return;
        }

        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("packaging/windows/auroramp.ico");
        resource.set("ProductName", "AuroraMP");
        resource.set("FileDescription", "AuroraMP desktop music player");
        resource.set("CompanyName", "m1nem");
        resource.set("LegalCopyright", "Copyright (c) m1nem");
        resource.set("OriginalFilename", "auroramp.exe");
        let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
        if !version.is_empty() {
            resource.set("ProductVersion", &version);
            resource.set("FileVersion", &version);
        }
        if let Err(error) = resource.compile() {
            panic!("failed to compile Windows resources for AuroraMP: {error}");
        }
    }
}
