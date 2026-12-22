# Day Photos

Day Photos is a prototype local photo library and editor built with Day. With the [optional world art collection](museum/README.md) installed, it opens Art. Otherwise it opens Library, falling back to 12 generated landscapes if the library is empty.

See the [architecture and internal image browser](ARCHITECTURE.md) for how the gallery, viewer and image sources fit together.

The gallery uses square thumbnails. Resizing the window changes how many fit across it. Use the two magnifiers on the gallery toolbar to change the preferred size. Desktop users can also use **View → Larger Thumbnails** (⌘+), **Smaller Thumbnails** (⌘−) and **Actual Thumbnail Size** (⌘0). Other desktops use Ctrl. The nine sizes range from 52 to 360 points, with 126 as the default. The column count changes in whole steps. The grid animates the change unless reduced motion is enabled.

In Art, choose **Group by** beside the search filter to group the results by artist, medium, museum, culture, form, department, date or license. The heading of the current group stays visible while scrolling. **None** restores catalog order. Search, arrow navigation and viewer swipes follow the displayed order.

In Library, drag an imported image onto another to move it to that position within the current page. A filtered move leaves hidden entries in place. The order is local to this catalog and lasts only for the current tab on the web. Art, Device and Landscapes are read-only.

On desktop and web, click once to highlight a thumbnail and double-click to open it. The native mobile apps open on a single tap. Desktop users can also press arrow keys to move the highlight and Enter or Space to open the selection. In the viewer, Right or Down moves forward, Left or Up moves back and Escape returns to the grid. While searching, Left and Right move the text cursor. Down or Return transfers focus to the results.

Use the gear in the gallery toolbar to open Settings. Choose System, Light or Dark appearance, select the app language, hide artwork captions or choose **Double-Tap behavior**. Fill is the default. Fixed zoom choices are 2×, 4×, 5×, 8× and 10×. Day saves these choices on the device.

Tap or click once to hide the controls. The same canvas expands into the space left by the toolbars, captions and inspector. At fit, black margins preserve the photograph’s proportions. Zoom in to fill the screen. The Mac stays in its current window or full-screen Space. Swipe, pinch, double-tap, pan and desktop arrow keys still work. Tap or click again to restore controls and any open inspector. On desktop, Escape leaves photo-only mode first.

When the whole picture fits, swipe left for the next picture or right for the previous one. Two-finger horizontal trackpad swipes work the same way. An uncropped preview of the neighboring picture slides in as you drag. Release to glide at your swipe speed, with a minimum of 2.5 viewer widths per second. A half-complete swipe takes at most 200 ms to finish. Pause before releasing to ease into place. A short drag slides back to the same picture. Reduce Motion skips the glide. The caption and inspector change only when you switch pictures. Navigation follows the filtered result order and crosses Library and Device page boundaries. Pinch to zoom from fit to 32×. While zoomed in, drag or use two fingers on the trackpad to pan. Double-tap a detail to fill the available space without stretching the picture. Fill crops only the excess along one axis, up to the 32× zoom limit. Double-tap again to fit the whole picture. Both directions animate over 210 ms unless Reduce Motion is enabled. The middle zoom icon fits the whole picture. Use the arrows to switch pictures and the pencil to open the editor. On a generated landscape, try a square crop, Mono and 50% size. The result should be 450 × 450 pixels. Save copy adds a JPEG to Library. Export JPEG opens the host save dialog.

Use the top toolbar for search and actions. In Art, choose a field or search all fields. Try **Artist** with `Hieronymus Bosch` or `Brueghel`. Toggle Info in the viewer to show a scrollable inspector on the right. It follows the current picture and preserves zoom when toggled. Compact windows use Day’s half-sheet presentation. Magnifiers next to artwork fields take you back to the matching works. Source and image links open the provider’s pages.

Library searches file names, formats, dimensions and identifiers. Device searches the current snapshot by date, dimensions or photo number where available. Device shows one scrolling grid and follows native library changes. Information for private images depends on the file or platform provider. The app does not attempt a full EXIF or location inventory.

## Running it

This development version uses Day's new collection API. Until a Day release includes it, use `day patch --local ../day` with the sibling Day checkout, then run `day launch -t macos-appkit`. The local patch and development lock stay separate from the crates.io release lock. Substitute any target listed in [Day.toml](Day.toml). The optional deprecated `windows-xaml` backend also works when selected explicitly. Use the Day CLI matching the framework in Cargo.lock for release work. This prototype has no release pipeline. See [VALIDATION.md](VALIDATION.md) for tested environments and limitations.

| Control | Behavior |
| --- | --- |
| Art | Browse 20,091 paintings and 4,909 woodblock prints in one grid. See the [artist coverage report](museum/COVERAGE.md) for the changes from 10,050 works. Only copies explicitly saved to Library participate in sync. |
| Library | Open the private catalog. Native hosts persist it under the app data directory in `photos-v1`. Browsers keep a tab-local collection with a 128 MiB limit on source bytes. |
| Import | Select JPEG, PNG or WebP files. The native app keeps the original bytes, generates square thumbnails and indexes unique content in SQLite. Importing the same file twice reuses one record. |
| Device | On Apple platforms or Android, ask for photo access and open a snapshot of readable images. Changes refresh automatically while Device is active. Some assets may be unavailable locally. |
| Landscapes | Open generated examples. Save copy explicitly to keep an example. |
| Sync | On native hosts, exchange all managed images with a dedicated HTTPS WebDAV folder. |

### Photo access and privacy

The internal [day-part-photo-library](crates/day-part-photo-library) crate wraps PhotoKit on iOS and macOS, and MediaStore on Android. Both adapters are read-only. PhotoKit uses the system read/write permission for enumeration and disables network access for image requests. The app issues no Photos change requests. Grant only the access you want it to have. The Android picker for limited access depends on the OS version.

Device reads previews. Editing a device picture uses a rendered image requested at up to 2,048 pixels, or a smaller thumbnail on older Android releases. **Save copy makes a new JPEG in Day Photos.** Use Import with an original file to preserve its exact bytes. The prototype has no automatic backup or system library write-back. No device identifiers or device photo bytes go into the catalog just from browsing.

The grid and editor preview use Day’s `async_image`. The viewer uses `day::decode_image` and draws a region of the resulting bitmap on a Day canvas. Magnification changes the visible rectangle. It does not request more pixels. The Art collection provides local JPEGs. Import, edits, JPEG thumbnail generation and the fallback for swipe previews use the Rust `image` crate with JPEG, PNG and WebP support.

Rust file decoding is limited to 64 MiB of compressed data, 16,384 pixels per side and 32 million pixels, with further decoder memory limits. Rotation, center crop presets, three output sizes and basic filters operate on still images. Exported JPEGs are flattened renders without the original metadata. Keep the originals elsewhere. There is no undo history after leaving the editor.

### Optional WebDAV exchange

Use a dedicated, trusted, existing HTTPS collection and an app password. Enter the same folder on both native hosts. Choose **Send and receive copies** on the first, then on the second, then again on the first to receive the second host’s contributions. A sync includes **every managed original and saved copy**, including any location metadata embedded in imported files. Changing the folder can copy the entire managed collection there. The server can read the files. Credentials are entered per session and the app does not persist them.

The protocol is an append-only union of content hashes under `day-photos-v1`. It uses a shared space descriptor, an index of asset references, day-sync chunk transfers, an upload journal, staging files and hash checks before installation. Interrupted exchanges can be retried. There is no propagation of deletions, conflict handling for mutable records, automatic background transfer, quota management or end-to-end encryption. It assumes a trusted collection with enough local space to download every remote image. Never point this prototype at a production backup.

## Development

The [CI workflow](.github/workflows/ci.yml) calls [daybrite/actions](https://github.com/daybrite/actions) for every target in `Day.toml`. Pushes to `main` and pull requests exercise Day main. Nightly runs check published dependencies. Tags, releases and default manual runs use the checked-in crates.io lock and matching Day CLI. Select **day-main** on a manual branch run to test the development framework.

CI captures the generated Landscapes walkthrough in English and French, in light and dark appearances. It needs neither a device photo library nor the optional artwork downloads.

- `cargo metadata --locked --format-version 1`
- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked -- --nocapture` requires permission to bind an ephemeral loopback WebDAV test server. Tests use temporary libraries.
- `day lint --strict --allow store-missing-field` allows the missing store privacy URL while the prototype is unpublished.
- `day launch -t macos-appkit --script dayscript/demo.yaml --capture-size window` exercises the generated gallery and checks the rendered dimensions. Use a dedicated test host for `dayscript/save.yaml`, which adds a generated copy. Run `dayscript/device.yaml` on a populated simulator with Photos access. Neither script captures the device library. On macOS GTK, `DAY_DATA_DIR="$PWD/build/test-catalog" day launch -t macos-gtk --script dayscript/files.yaml` verifies a round trip with scripted dialogs and an isolated catalog.

- With the complete optional collection installed, use `dayscript/art.yaml` to test scrolling to the last artwork, zooming and filtering. Use `dayscript/double-tap.yaml` for Fill, return to fit and interruption in the viewer. At tablet or desktop width, run `dayscript/swipe.yaml` for the inspector and gesture checks, `dayscript/immersive.yaml` for the photo-only view, `dayscript/trackpad.yaml` for incremental two-finger panning and paging, and `dayscript/settings.yaml` for preferences. The walkthroughs expect the default viewer preferences. Use `dayscript/metadata.yaml` to test the information view, field search and artist credits. On AppKit, `dayscript/immersive-keys.yaml` checks the arrow keys and Escape with the controls hidden. `dayscript/keys.yaml` checks selection, navigation, search focus and the opening Hokusai and Van Gogh works.

### Read-only PhotoKit benchmark

Build a debug AppKit bundle, then run the following command from the project folder. Only macOS can grant access. The debug probe requests up to 256 evenly distributed local previews, one at a time, before reporting aggregate metrics. It saves no photos and calls no sync logic.

```sh
day build -t macos-appkit
open -n --env DAY_PHOTOS_PROBE=1 --stderr "$PWD/build/photokit.log" build/day/macos-appkit/Debug/DayPhotos.app
grep 'PhotoKit' build/photokit.log
```

Wait for the request to finish before reading the log. The authorization wait expires after 120 seconds. After a grant, rerun the same built app to measure without human response time. The probe holds an independent, read-only snapshot. The probe also runs on an iOS simulator with the same environment variable.

Original app artwork, generated landscape fixtures and translations are by The Daybrite Project under CC-BY-SA-4.0. The Apple string catalogs mirror the translations in `resource/locales`. Third-party dependencies retain their own licenses. The [artwork credits](museum/catalog.csv) identify third-party artwork separately.
