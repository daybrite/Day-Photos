//! Application preferences are stored by Day in the platform preferences store.
use crate::res;
use crate::res::str as tr;
use day::settings::prelude::*;

pub static CAPTIONS: Pref<bool> = Pref::new("photos.captions", || true);
// Preserve the stored multipliers of earlier versions. Zero selects aspect fill.
use day_piece_image_browser::FILL;
pub static DOUBLE_TAP: Pref<i64> = Pref::new("photos.double_tap", || FILL);

pub fn install() {
    let viewer = Section::new()
        .title(tr::photo_viewer())
        .row(rows::toggle(&CAPTIONS, tr::show_captions()).id(day::id!(show_captions)))
        .row(
            rows::choice(
                &DOUBLE_TAP,
                tr::double_tap_zoom(),
                [FILL, 2, 4, 5, 8, 10].map(|level| {
                    let label = if level == FILL {
                        tr::double_tap_fill()
                    } else {
                        tr::double_tap_level(level.to_string())
                    };
                    (level, label)
                }),
            )
            .id(day::id!(double_tap_zoom)),
        );
    Preferences::new()
        .title(tr::settings())
        .group(general_group(res::locales::ALL).section(viewer))
        .install();
}
