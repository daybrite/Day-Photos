//! Optional, downloaded art collection. Display it separately from the sync catalog.
use super::*;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub(super) fn folded(text: &str) -> String {
    let mut normalized = if text.is_ascii() {
        text.to_ascii_lowercase()
    } else {
        text.nfd()
            .filter(|&c| !is_combining_mark(c))
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    if normalized.contains("bruegh") || normalized.contains("breug") {
        normalized = normalized
            .replace("brueghel", "bruegel")
            .replace("breughel", "bruegel")
            .replace("breugel", "bruegel");
    }
    normalized
}

#[derive(Default, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Work {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub date: String,
    pub museum: String,
    pub width: u32,
    pub height: u32,
    pub search: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub culture: String,
    #[serde(default)]
    pub department: String,
    #[serde(default)]
    pub medium: String,
    #[serde(default)]
    pub form: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub credit: String,
    #[serde(default)]
    pub accession: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub download_width: u32,
    #[serde(default)]
    pub download_height: u32,
}

impl Work {
    fn indexed(mut self) -> Arc<Self> {
        use std::fmt::Write;
        // The portable index already includes the provider’s title, medium, place and
        // alternate spellings. Avoid a Unicode pass over long URLs and file IDs.
        self.search = folded(&self.search);
        let _ = write!(
            self.search,
            " {} {} {} {} {} {} {}×{} {}×{} {}",
            folded(&self.department),
            folded(&self.credit),
            folded(&self.license),
            self.source.to_lowercase(),
            self.url.to_lowercase(),
            self.id,
            self.width,
            self.height,
            self.download_width,
            self.download_height,
            self.bytes
        );
        Arc::new(self)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn bytes(&self, small: bool) -> Option<Vec<u8>> {
        if !catalog::valid_id(&self.id) {
            return None;
        }
        let suffix = if small { "thumb" } else { "jpg" };
        let path = folder()?.join(format!("{}.{suffix}", self.id));
        if path.metadata().ok()?.len() > imaging::FILE_LIMIT as u64 {
            return None;
        }
        std::fs::read(path).ok()
    }
    #[cfg(target_arch = "wasm32")]
    pub fn bytes(&self, _: bool) -> Option<Vec<u8>> {
        None
    }

    pub fn caption(&self) -> String {
        if self.date.trim().is_empty() {
            return res::str::art_undated(res::str::ArtUndated {
                artist: self.artist.clone(),
                title: self.title.clone(),
            })
            .format();
        }
        res::str::art_caption(res::str::ArtCaption {
            artist: self.artist.clone(),
            title: self.title.clone(),
            date: self.date.clone(),
        })
        .format()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn folder() -> Option<std::path::PathBuf> {
    Some(day_part_filesystem::data_dir().ok()?.join("museum-v1"))
}

pub fn load() -> Option<Vec<Arc<Work>>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let file = folder()?.join("catalog.json");
        if file.metadata().ok()?.len() > 48 * 1024 * 1024 {
            return None;
        }
        let data: Vec<Work> = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        if data.is_empty()
            || data.iter().any(|i| {
                !catalog::valid_id(&i.id)
                    || i.width == 0
                    || i.height == 0
                    || i.width > 16384
                    || i.height > 16384
                    || u64::from(i.width) * u64::from(i.height) > 32_000_000
            })
        {
            return None;
        }
        Some(data.into_iter().map(Work::indexed).collect())
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Group {
    pub first: usize,
    pub title: String,
    pub count: usize,
}

// Sort groups by normalized spelling. Preserve catalog order inside a group.
// Keep provider text for display. Missing values share one final group.
fn grouped(works: Vec<Arc<Work>>, field: details::Field) -> (Vec<Photo>, Vec<Group>) {
    if field == details::Field::All {
        return (works.into_iter().map(Photo::Art).collect(), Vec::new());
    }
    let mut result = Vec::with_capacity(works.len());
    let mut buckets = std::collections::BTreeMap::<_, (String, Vec<Arc<Work>>)>::new();
    for work in works {
        let title = field.text(&work).trim();
        let key = (title.is_empty(), folded(title));
        buckets
            .entry(key)
            .or_insert_with(|| (title.to_owned(), Vec::new()))
            .1
            .push(work);
    }
    let mut groups = Vec::with_capacity(buckets.len());
    for (title, works) in buckets.into_values() {
        groups.push(Group {
            first: result.len(),
            title,
            count: works.len(),
        });
        result.extend(works.into_iter().map(Photo::Art));
    }
    (result, groups)
}

impl Scene {
    pub fn filter_art(self) {
        let query = folded(&self.query.get_untracked());
        let field = self.field.get_untracked();
        let group = self.grouping.get_untracked();
        let art = self.art.get_untracked();
        let selected = self
            .selected
            .get_untracked()
            .and_then(|i| self.photos.with_untracked(|photos| photos.get(i).cloned()));
        let ticket = self.generation.get_untracked() + 1;
        self.generation.set(ticket);
        day::task(async move {
            let result = day::spawn_blocking(move || {
                let words: Vec<_> = query.split_whitespace().collect();
                let filtered = art
                    .iter()
                    .filter(|work| field.matches(work, &words))
                    .cloned()
                    .collect();
                let (photos, groups) = grouped(filtered, group);
                let selection = selected.and_then(|photo| photos.iter().position(|p| p == &photo));
                (photos, groups, selection)
            })
            .await;
            if self.generation.get_untracked() != ticket
                || self.source.get_untracked() != Source::Art
            {
                return;
            }
            let Ok((photos, groups, selection)) = result else {
                self.message.set(res::str::failed().format());
                return;
            };
            self.total.set(photos.len());
            self.sections.set(SectionIndex::new(
                photos.len(),
                groups.iter().map(|g| g.first).collect(),
            ));
            self.groups.set(Arc::new(groups));
            self.selected.set(selection);
            self.jump.set(None);
            if !photos.is_empty() {
                self.reveal(selection.unwrap_or(0));
            }
            self.photos.set(Arc::new(photos));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::details::Field;
    #[test]
    fn groups_are_stable_and_missing_values_come_last() {
        let fixture = |artist: &str, id: &str| {
            Arc::new(Work {
                artist: artist.into(),
                id: id.into(),
                ..Work::default()
            })
        };
        let works = vec![
            fixture("Zulu", "z"),
            fixture("", "missing"),
            fixture("Éva", "first"),
            fixture("eva", "second"),
        ];
        let (photos, groups) = grouped(works, Field::Artist);
        assert_eq!(
            groups
                .iter()
                .map(|g| (g.title.as_str(), g.first, g.count))
                .collect::<Vec<_>>(),
            vec![("Éva", 0, 2), ("Zulu", 2, 1), ("", 3, 1)]
        );
        assert!(matches!(&photos[1],Photo::Art(w) if w.id=="second"));
    }
    // Synthetic metadata for exercising scope boundaries and spelling variants.
    #[test]
    fn multilingual_fields_and_dimensions() {
        let w = Work {
            artist: "Jan Brueghel".into(),
            title: "Étude".into(),
            search: "jan brueghel étude 1598".into(),
            credit: "Musée de l’Est".into(),
            code: "TEST-1".into(),
            width: 3400,
            height: 1800,
            download_width: 6800,
            download_height: 3600,
            ..Work::default()
        }
        .indexed();
        assert!(Field::Artist.matches(&w, &["jan", "bruegel"]));
        assert!(Field::All.matches(&w, &["bruegel", "etude", "musee"]));
        assert!(!Field::Title.matches(&w, &["bruegel"]));
        assert!(Field::Pixels.matches(&w, &["6800", "1800"]));
        assert!(Field::Code.matches(&w, &["test-1"]));
        assert_eq!(folded("BREUGHEL"), "bruegel");
        assert_eq!(w.artist, "Jan Brueghel");
    }

    #[test]
    fn original_catalog_without_additional_fields() {
        let w: Work=serde_json::from_str(r#"{"artist":"Test","title":"1","date":"","museum":"","id":"fixture","width":2,"height":3,"search":"test 1"}"#).unwrap();
        assert!(w.medium.is_empty());
        assert!(Field::All.matches(&w.indexed(), &["test"]));
    }
}
