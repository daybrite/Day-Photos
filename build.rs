//! Generates the typed `res::` constants for `resource/`: <https://daybrite.dev/docs/how-to/resources>
fn main() {
    if matches!(
        std::env::var("CARGO_CFG_TARGET_OS").as_deref(),
        Ok("ios" | "macos")
    ) {
        println!("cargo:rerun-if-changed=platform/ViewerChrome.m");
        cc::Build::new()
            .file("platform/ViewerChrome.m")
            .flag("-fobjc-arc")
            .compile("viewer_chrome");
    }
    day_build::prebuild_project().expect("day-build: prebuild");
}
