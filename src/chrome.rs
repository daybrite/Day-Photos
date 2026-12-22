//! Day's navigation page stays mounted. The platform owns the surrounding bars.

#[cfg(any(all(target_os = "macos", feature = "appkit"), target_os = "ios"))]
pub fn set_hidden(hidden: bool) {
    unsafe extern "C" {
        fn day_photos_chrome(hidden: i32);
    }
    // SAFETY: Called on the UI thread by the viewer. The native function
    // takes a boolean as a C int and has no pointer arguments.
    unsafe { day_photos_chrome(i32::from(hidden)) }
}

#[cfg(target_os = "android")]
mod material {
    day_platform_android::java_class! {
        ViewerChrome => dev.daybrite.photos.ViewerChrome,
        methods {
            static fn setHidden(hidden: jint) -> jint,
            static fn canvasTop() -> jdouble,
        },
        native_methods {}
    }
    pub fn canvas_top() -> f64 {
        day_platform_android::java(|env| ViewerChrome::canvasTop(env)).unwrap_or_default()
    }
    pub fn set_hidden(hidden: bool) {
        day_platform_android::java(|env| ViewerChrome::setHidden(env, i32::from(hidden)));
    }
}
#[cfg(target_os = "android")]
pub use material::{canvas_top, set_hidden};

#[cfg(not(any(
    all(target_os = "macos", feature = "appkit"),
    target_os = "ios",
    target_os = "android"
)))]
pub fn set_hidden(_: bool) {}

#[cfg(any(all(target_os = "macos", feature = "appkit"), target_os = "ios"))]
pub fn canvas_top() -> f64 {
    unsafe extern "C" {
        fn day_photos_canvas_top() -> f64;
    }
    // SAFETY: UI-thread, read-only window measurement, no pointer arguments.
    unsafe { day_photos_canvas_top() }
}

#[cfg(not(any(
    all(target_os = "macos", feature = "appkit"),
    target_os = "ios",
    target_os = "android"
)))]
pub fn canvas_top() -> f64 {
    0.
}

#[cfg(target_os = "ios")]
pub fn photo_edges() -> day::prelude::Insets {
    unsafe extern "C" {
        fn day_photos_edges(edges: *mut f64);
    }
    let mut edges = [0.; 3];
    // SAFETY: the main-thread helper writes exactly three doubles synchronously.
    unsafe { day_photos_edges(edges.as_mut_ptr()) };
    day::prelude::Insets::new(0., -edges[0], -edges[1], -edges[2])
}
