fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/tray_macos.m");
        cc::Build::new()
            .file("src/tray_macos.m")
            .flag("-fobjc-arc")
            .compile("tidy_tray");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=IOKit");
    }
}
