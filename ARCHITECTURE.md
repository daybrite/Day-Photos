# Day Photos architecture and reusable image browsing

Day owns collection geometry, cell lifetimes and scrolling integration.
The [internal image browser](crates/day-piece-image-browser/src/lib.rs)
owns the grid recipe, thumbnail requests and interactive viewer. Day Photos
owns its sources, navigation, commands, localization and preferences.

## How the app works today

[`Scene`](src/lib.rs) holds shared Day signals. The gallery is the root of a
`nav_stack` with viewer, editor and sync destinations. Source selection and
search determine the ordered results. Opening a thumbnail sets the selection
and the current photo. Swiping changes the current photo in the same route.
Returning to the gallery reveals the selection and restores desktop focus.

| Source | How the app finds items | What the viewer receives |
| --- | --- | --- |
| [Art](src/museum.rs) | An in-memory index of the local manifest, filtered by [metadata field](src/details.rs) | A local JPEG, with a separate prebuilt square thumbnail |
| [Library](src/catalog.rs) | SQLite through `day-persistence`, queried in pages of 24 | Original bytes stored under their SHA-256 digest, with a generated JPEG thumbnail |
| [Device](crates/day-part-photo-library/src/lib.rs) | A read-only PhotoKit or Android MediaStore snapshot, displayed in a single scrolling collection | A platform-rendered preview requested at up to 2,048 pixels. The grid requests 256 pixels |
| [Landscapes](src/imaging.rs) | Twelve generated fixtures | An image rendered on demand |

The [grid adapter](src/grid.rs) supplies an immutable result snapshot and a
tile factory. A new search or source creates a new snapshot. Day uses stable item keys from
the source. The collection consumes an item count and a random-access lookup.
A layout signal supplies the preferred square size. Day places the new cells
and updates the scroll position in the same layout pass. On AppKit, Core
Animation moves and scales retained views. Reversing direction starts from
the current presentation. Other hosts interpolate frames on the Day clock.

Art exposes all 25,000 records in one scroll. The gallery preloads 0.8 screens
on either side on macOS and 0.45 elsewhere. During zoom Day keeps a bounded
set of nearby cells for reuse. The app holds Art metadata and filtered results
in memory. A worker filters and groups matches, preserving catalog order within
each heading. Only the latest request may publish. Day's `SectionIndex` maps
between image indices and display positions including supplementary views.
The collection maps keyboard movement through layout geometry. The app controls
focus and activation. Headings stay outside the viewer's image sequence.

Only the managed Library retains page controls and
provides a reorder callback. A native move updates the sequence numbers of the
visible result page in one SQLite transaction. Other rows keep their positions.
The session-only web library permutes the same subset of slots. Manual order
is local and independent of sync.

The [viewer](src/viewer.rs) decodes the current image into a Day bitmap.
Its camera tracks scale relative to aspect fit and a bounded offset. A canvas
draws the visible rectangle with `Draw::image_region`. Zoom changes which pixels
are drawn. It cannot recover detail beyond the decoded resolution.

When the whole image fits, horizontal motion pages through the filtered results.
When magnified, motion pans the image. The viewer prefetches uncropped previews
for the previous and next items, targeting 896 pixels. Square grid thumbnails
would cut off the edges during a swipe. A preview can appear immediately after
selection while the larger image loads. A single tap keeps the canvas mounted
while the app hides its controls and adjusts [native window chrome](src/chrome.rs).

The [editor](src/pages.rs) caches a working preview. An [edit recipe](src/imaging.rs)
describes crop, rotation, resize and filter choices. Saving renders a new JPEG
from the available source, which for Device is a preview. [Sync](src/sync.rs)
exchanges immutable managed images through `day-sync` and WebDAV. It is additive.
It does not replicate remote deletions, edits as recipes, the art dataset or
the system photo library.

## Choosing a layout

| Need | Day API | Who owns the views |
| --- | --- | --- |
| Intrinsic alignment, spans, or small wrapping palettes | `grid` with rows, or flat children with `columns` | All cells are built eagerly |
| Many tiles or a custom arrangement | `collection` with `grid_layout`, `section_layout` or a custom `CollectionLayout` | Day recycles individual cells in a native scroll view |
| Platform row editing, swipe actions and reorder | `list` | Native list implementation |

The native scroller supplies clipping, movement and the viewport offset.
Day computes the range and frames from the layout. It reserves matching
keys before rebinding departing cells of the same template and disposes any
excess. This keeps a surviving tile mounted even when a width change moves
it to another row. The app no longer groups photos into artificial list rows.

## Browser boundary

- [The photo library](crates/day-part-photo-library/src/lib.rs) owns authorization,
  independent read-only snapshots, opaque local asset IDs, revisions and metadata.
  It observes native changes and coalesces notifications into a revision counter.
  While Device is active, the [adapter](src/device.rs) checks for changes each
  second. A changed revision triggers a fresh enumeration and ID-based diff on a
  worker. The adapter restores the selected photo by ID. Losing access cancels
  requests, clears the cache and leaves Device.
- [ImageSource](crates/day-piece-image-browser/src/source.rs) describes a
  content key and asynchronous requests for thumbnails, uncropped previews
  and the best available display image. Day Photos implements it for each
  source. Day can subsample previews on Apple and Android. Managed originals
  and Art still use a full decode for viewing.
- The shared loader coalesces matching requests, keeps four active jobs and
  prioritizes the current page, visible tiles, neighbors and overscan in that
  order. Dropping the last subscription cancels delivery. PhotoKit and Android
  thumbnail requests also support native cancellation. A blocking read already
  in progress can finish. The bitmap cache evicts least recently used entries
  using estimated decoded bytes, up to 128 MiB on macOS and 48 MiB elsewhere.
  Live views, in-flight reads and platform caches can hold additional memory.
- [The gallery](crates/day-piece-image-browser/src/gallery.rs) builds the
  collection and reschedules thumbnail work as cells move. The app supplies
  accessibility, localization, activation and drag policy.
- `image_viewer` provides standalone viewing. `image_pager` also loads adjacent
  previews. Both use the same camera and gesture handling. The app's
  [viewer adapter](src/viewer.rs) resolves page boundaries and connects toolbar
  actions, inspector, immersive mode and desktop shortcuts.

## Remaining work

1. Add continuous indexed queries and cross-page moves to the managed Library.
2. Measure sustained scrolling and memory pressure on low-memory devices.
3. Add tiled region rendering for originals that exceed the decode budget.
4. Expand virtual accessibility traversal beyond mounted cells.
