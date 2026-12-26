fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app-icon.ico");
        res.set("ProductName", "Konserva");
        res.set("FileDescription", "Konserva - Minecraft Server Manager");
        res.set("CompanyName", "vanja-san");
        res.set("LegalCopyright", "Copyright (c) 2026 vanja-san");
        let version = env!("CARGO_PKG_VERSION");
        let file_version = format!("{version}.0");
        res.set("FileVersion", file_version.as_str());
        res.set("ProductVersion", version);
        let _ = res.compile();

        // rustc passes /DEBUG on MSVC even for stripped builds, which leaves a
        // multi-megabyte PDB next to the release exe; suppress it for release only.
        if std::env::var("PROFILE").as_deref() == Ok("release")
            && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
        {
            println!("cargo:rustc-link-arg-bins=/DEBUG:NONE");
        }
    }
}
