fn main() {
    if matches!(
        std::env::var("CARGO_CFG_TARGET_OS").as_deref(),
        Ok("ios" | "macos")
    ) {
        println!("cargo:rerun-if-changed=src/PhotoLibrary.m");
        cc::Build::new()
            .file("src/PhotoLibrary.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("dayphotos");
        for framework in ["Foundation", "Photos", "ImageIO", "CoreGraphics"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
