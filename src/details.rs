//! Museum fields keep the provider's spelling. Only the search index is folded.
use super::*;
use crate::res::str as tr;
use museum::{Work, folded};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    All,
    Artist,
    Title,
    Date,
    Museum,
    Culture,
    Medium,
    Form,
    Department,
    Accession,
    Code,
    Credit,
    License,
    Pixels,
    Id,
    Link,
    Bytes,
}

impl Field {
    fn title(self) -> LocalizedText {
        match self {
            Self::All => tr::field_all(),
            Self::Artist => tr::field_artist(),
            Self::Title => tr::field_title(),
            Self::Date => tr::field_date(),
            Self::Museum => tr::field_museum(),
            Self::Culture => tr::field_culture(),
            Self::Medium => tr::field_medium(),
            Self::Form => tr::field_form(),
            Self::Department => tr::field_department(),
            Self::Accession => tr::field_accession(),
            Self::Code => tr::field_code(),
            Self::Credit => tr::field_credit(),
            Self::License => tr::field_license(),
            Self::Pixels => tr::field_pixels(),
            Self::Id => tr::field_id(),
            Self::Link => tr::field_link(),
            Self::Bytes => tr::field_bytes(),
        }
    }

    pub(super) fn text(self, work: &Work) -> &str {
        match self {
            Self::Artist => &work.artist,
            Self::Title => &work.title,
            Self::Date => &work.date,
            Self::Museum => &work.museum,
            Self::Culture => &work.culture,
            Self::Medium => &work.medium,
            Self::Form => &work.form,
            Self::Department => &work.department,
            Self::Accession => &work.accession,
            Self::Code => &work.code,
            Self::Credit => &work.credit,
            Self::License => &work.license,
            Self::Id => &work.id,
            Self::All => &work.search,
            Self::Link | Self::Pixels | Self::Bytes => "",
        }
    }
    pub(super) fn matches(self, w: &Work, words: &[&str]) -> bool {
        let contains = |v: &str| words.iter().all(|word| v.contains(word));
        if words.is_empty() || self == Self::All {
            return contains(&w.search);
        }
        match self {
            Self::Link => contains(&folded(&format!("{} {}", w.source, w.url))),
            Self::Pixels => contains(&format!(
                "{}×{} {}×{}",
                w.width, w.height, w.download_width, w.download_height
            )),
            Self::Bytes => contains(&w.bytes.to_string()),
            _ => contains(&folded(self.text(w))),
        }
    }
}

pub(super) fn fields(s: Scene) -> impl Piece {
    use self::Field::*;
    picker(
        s.field,
        [
            All, Artist, Title, Date, Museum, Culture, Medium, Form, Department, Accession, Code,
            Credit, License, Pixels, Id, Link, Bytes,
        ]
        .map(|f| (f, f.title())),
    )
    .menu()
    .a11y(|a| a.label(tr::search_field()))
    .id(day::id!(art_field))
}

pub(super) fn grouping(s: Scene) -> impl Piece {
    use self::Field::*;
    picker(
        s.grouping,
        [
            All, Artist, Medium, Museum, Culture, Form, Department, Date, License,
        ]
        .map(|f| {
            (
                f,
                if f == All {
                    tr::no_grouping()
                } else {
                    f.title()
                },
            )
        }),
    )
    .menu()
    .a11y(|a| a.label(tr::group_by()))
    .id(day::id!(art_group))
}

fn pixels(w: u32, h: u32) -> String {
    tr::resolution(tr::Resolution {
        width: w.to_string(),
        height: h.to_string(),
    })
    .format()
}
fn value(title: LocalizedText, text: String) -> impl Piece {
    column((
        label(title)
            .font(Font::Footnote)
            .color(Ink::system(SystemColor::SecondaryText)),
        label(text).selectable(),
    ))
    .align(HAlign::Leading)
    .spacing(Space::XS)
    .grow(Dimension::Width)
}

fn artwork(s: Scene, visible: Signal<bool>, w: &Work) -> impl Piece {
    use self::Field::*;
    let entry = |field: Field| {
        let text = field.text(w).trim().to_owned();
        if text.is_empty() {
            return None;
        }
        let details = value(field.title(), text.clone());
        let find = button(tr::find_by(field.title().format()))
            .icon(crate::res::vectors::magnifyingglass.symbol())
            .icon_only()
            .action(move || {
                visible.set(false);
                s.field.set(field);
                s.query.set(text.clone());
                s.path.set(vec![]);
            });
        Some(
            row((
                details,
                if field == Artist {
                    find.id(day::id!(find_artist)).any()
                } else {
                    find.any()
                },
            ))
            .spacing(Space::S),
        )
    };
    column((
        column((
            label(tr::work_section())
                .font(Font::Title2)
                .a11y(|a| a.role(Role::Heading(2))),
            entry(Artist),
            entry(Title),
            entry(Date),
            entry(Form),
            entry(Medium),
            entry(Culture),
        ))
        .grow(Dimension::Width)
        .align(HAlign::Leading)
        .spacing(Space::M),
        label(tr::field_museum())
            .font(Font::Title2)
            .a11y(|a| a.role(Role::Heading(2))),
        entry(Museum),
        entry(Department),
        entry(Accession),
        entry(Code),
        entry(Credit),
        entry(License),
        w.source
            .starts_with("https://")
            .then(|| link(tr::source_record(), w.source.clone())),
        w.url
            .starts_with("https://")
            .then(|| link(tr::source_image(), w.url.clone())),
        label(tr::file_section())
            .font(Font::Title2)
            .a11y(|a| a.role(Role::Heading(2))),
        value(tr::field_pixels(), pixels(w.width, w.height)),
        (w.download_width > 0 && w.download_height > 0).then(|| {
            value(
                tr::field_download(),
                pixels(w.download_width, w.download_height),
            )
        }),
        (w.bytes > 0).then(|| {
            value(
                tr::field_bytes(),
                tr::file_bytes(w.bytes.to_string()).format(),
            )
        }),
        entry(Id),
    ))
    .align(HAlign::Leading)
    .spacing(Space::M)
    .grow(Dimension::Width)
}

fn local(photo: Photo) -> impl Piece {
    let (source, identifier, is_device) = match &photo {
        Photo::Demo(i) => (
            tr::samples(),
            tr::photo_position((i + 1).to_string()).format(),
            false,
        ),
        Photo::Device(_, i) => (
            tr::device(),
            tr::photo_position((i + 1).to_string()).format(),
            true,
        ),
        Photo::Managed(id) => (tr::library(), id.clone(), false),
        Photo::Art(_) => unreachable!(),
    };
    let info = Signal::new(None);
    let scope = day::reactive::Scope::current();
    day::task(async move {
        let size = day::spawn_blocking(move || {
            if let Photo::Device(asset, _) = photo {
                let m = asset.metadata;
                return Some((m.width, m.height, 0, m.date, String::new(), String::new()));
            }
            let name = match &photo {
                Photo::Managed(id) => catalog::name(id).unwrap_or_default(),
                _ => String::new(),
            };
            let bytes = photo.bytes(false)?;
            let mime = catalog::format_name(&bytes).to_owned();
            let n = bytes.len();
            let (w, h) = image::ImageReader::new(std::io::Cursor::new(bytes))
                .with_guessed_format()
                .ok()?
                .into_dimensions()
                .ok()?;
            Some((w, h, n, String::new(), name, mime))
        })
        .await
        .ok()
        .flatten();
        if scope.is_alive() {
            info.set(Some(size));
        }
    });
    column((
        value(tr::photo_source(), source.format()),
        if catalog::valid_id(&identifier) {
            value(tr::field_id(), identifier).any()
        } else {
            label(identifier).any()
        },
        switch(
            move || info.get(),
            move |result| match result {
                Some(Some((w, h, n, date, name, mime))) => column((
                    (!name.is_empty()).then(|| value(tr::file_name(), name.clone())),
                    (!date.is_empty()).then(|| value(tr::field_date(), date.clone())),
                    (!mime.is_empty()).then(|| value(tr::file_type(), mime.clone())),
                    (*w > 0 && *h > 0).then(|| value(tr::field_pixels(), pixels(*w, *h))),
                    (!is_device)
                        .then(|| value(tr::field_bytes(), tr::file_bytes(n.to_string()).format())),
                ))
                .align(HAlign::Leading)
                .spacing(Space::M)
                .any(),
                Some(None) => label(tr::unavailable()).any(),
                None => label(tr::loading()).any(),
            },
        ),
    ))
    .align(HAlign::Leading)
    .spacing(Space::M)
    .grow(Dimension::Width)
}
pub(super) fn panel(s: Scene, visible: Signal<bool>) -> impl Piece {
    // Native panels can stay mounted when hidden. Only request metadata
    // while visible, and replace its scope as the viewed photo changes.
    switch(
        move || if visible.get() { s.current.get() } else { None },
        move |photo| {
            let body = match photo {
                Some(Photo::Art(work)) => artwork(s, visible, work).any(),
                Some(photo) => local(photo.clone()).any(),
                None => return spacer().any(),
            };
            body.padding(Space::M)
                .grow(Dimension::Width)
                .id(day::id!(details_page))
                .any()
        },
    )
    .grow(Dimension::Width)
}
