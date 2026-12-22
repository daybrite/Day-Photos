# World art · 25,000 paintings and woodblock prints

Open **Art** to see the whole collection. The first six works are Hokusai’s *The Great Wave off Kanagawa*, Van Gogh’s *The Starry Night*, an Egyptian funerary portrait, Leonardo’s *Mona Lisa*, Raja Ravi Varma’s *Shakuntala* and Almeida Júnior’s *Caipira Picando Fumo*. The next six include Bosch’s *Garden of Earthly Delights* and *Ship of Fools*, Bruegel’s *Netherlandish Proverbs* and *The Peasant Wedding*, Clara Peeters and Bada Shanren. See [artist coverage and research](COVERAGE.md) for the 14,950 additions and remaining gaps.

Use the toolbar search with **All fields** or a specific field. In **Artist**, try `Hieronymus Bosch` or `Brueghel`. In **Culture or place**, try `Flemish`, `Dutch` or `Early Netherlandish`. This field includes selected school keywords alongside provider data. For a broader search, try `Ethiopia`, `Egypt`, `Nepal`, `Korea`, `Peru`, `Mexico`, `Uruguay`, `Philippines`, `Indonesia`, `New Zealand`, `Arnhem Land`, `Monet` or `woodblock print`. All words must match. Results reflect the wording and language of the source records. A place name can identify an artist, subject or collection. Search matches title words too. For an exact count by medium, filter the index’s `form` column.

## Using the gallery

- Use the top toolbar’s information button to see artist, title, date, form, medium, collection, accession, credit, reuse terms, source links, dimensions, file size and identifiers where available. Magnifier buttons search within the corresponding field. Search ignores case and accents.
- Scroll one continuous grid of square previews. Resize the window or rotate a device to change how many thumbnails fit per row. Opening an image shows its full aspect ratio.
- On desktop, use the arrows to move the highlight across columns and rows. Enter or Space opens a work. Home and End jump to the first and last result. In Search, use Down or Return to focus the first match.
- In the desktop viewer, Right or Down goes forward, Left or Up goes back and Escape returns to the selected row.
- At fit, swipe left to advance or right to go back. The Info inspector follows your selection. To pan instead, zoom in first.
- Pinch over a detail, drag to pan and use the middle zoom icon (**Fit**) to see the whole image. Double-tap to switch between fit and 4×. The upper limit is 32× relative to fit. Magnification past the available pixels enlarges the existing detail.
- Choose the pencil (**Edit**) and **Save copy** to add a new JPEG to Library. Only managed copies participate in sync. The art catalog is local and read-only. Browsing leaves your device photo library untouched.

## Selection

The [source index](catalog.csv) lists **20,091 paintings** and **4,909 woodblock prints**. The `form` column distinguishes these categories. The `medium` and `department` columns preserve the source technique and catalog context. A mixed department can hold both painting and sculpture. The selection uses object-level evidence. Painting includes oils, watercolors, gouache, tempera, frescoes, encaustic portraits, ink painting, painted scrolls and miniatures. Woodblock prints include woodcuts and Japanese color prints. Other print processes, sculpture, ceramics and photographs are outside this edition. A painting may depict a vase, a statue or a potter.

The opening selection and the subsequent interleaving aim to show many visual traditions. European, North American and East Asian art account for much of the catalog. African, Oceanian and Latin American collections have fewer public-domain high-resolution images in these sources. This is a sample of available works. It does not claim to rank all world art or to give every region equal representation.

Selection checked source records, file hashes, accession numbers, artist and title combinations, and visual similarity. Review of flagged thumbnails removed additional objects, alternate scans and impressions from the same woodblocks. Variations in attribution, translations, framing or cropping can still conceal duplicates. The index contains unique source and display digests, image URLs and record codes. It retains links, credits and reuse terms for each work.

## Sources and credits

| Source | Works | Selection |
| --- | ---: | --- |
| [Rijksmuseum](https://data.rijksmuseum.nl/about/) | 8,777 | Public Domain Mark records, including paintings, watercolors, miniatures and woodcuts |
| [Minneapolis Institute of Art](https://new.artsmia.org/copyright-and-image-access) | 1,569 | Public-domain paintings and woodblock prints |
| [Cleveland Museum of Art](https://www.clevelandart.org/open-access) | 3,184 | CC0 images |
| [National Gallery of Art, Washington](https://www.nga.gov/artworks/free-images-and-open-access) | 4,283 | [Open collection data](https://github.com/NationalGalleryOfArt/opendata) and public-domain images |
| [Smithsonian Open Access](https://www.si.edu/openaccess) | 4,162 | CC0 images from the National Museum of Asian Art, Smithsonian American Art Museum, National Portrait Gallery and Cooper Hewitt |
| [The Metropolitan Museum of Art](https://www.metmuseum.org/hubs/open-access) | 638 | Public-domain works in the Open Access collection |
| [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Van_Gogh_-_Starry_Night_-_Google_Art_Project.jpg) | 1,520 | Public-domain reproductions, with a link to the file page for each image |
| [The Eclectic Light Company](https://eclecticlight.co/painting-topics-2-2/) | 867 | Historical works credited in Howard Oakley’s essays to Commons, linked to the article and image |

Source totals count each work once by acquisition channel. A Commons page or article may show a work held by another listed institution.

The Daybrite Project’s original selection and arrangement are licensed under CC-BY-SA-4.0 (SPDX-License-Identifier: CC-BY-SA-4.0). Source works and third-party records retain the terms and credits in the index. Links to essays give context. Their prose is outside the collection.

## Local files

- `museum-v1/` is the portable collection, about 20.30 GB. It contains the manifest, 25,000 JPEGs and 25,000 square previews. The JPEG filename stem equals the SHA-256 digest in the `id` column. Thumbnails use the same stem and a `.thumb` extension.
- 1,048 works retain local source files. The `original` column gives the path relative to this directory, including larger files under `masters/`. The other works retain display copies, source URLs and source hashes.
- Display images range from 1,500 to 7,477 pixels on the long edge. Larger masters stay outside the viewer. Compare `width` and `height` to `download_width` and `download_height` in the index.

The Mini edition uses the same catalog order and credits. With the previous 10,050-work edition installed, `python3 tools/compact_museum.py /path/to/previous/catalog.json /path/to/new-staging-directory` creates the extra files and the complete new manifest. Copy the extra images and previews first, verify their sizes and switch manifests last. This is a delta for the earlier gallery. On an empty device transfer the full collection. The compact edition preserves the earlier files and all Bosch and Pieter Bruegel the Elder display copies. It recompresses 13,256 other additions at up to 1,720 pixels on the long edge. File sizes, dimensions and display identifiers reflect each device’s actual files.

Both image directories are local and ignored by Git. Back up this folder to preserve the exact collection independently of the app. Uninstalling a mobile app can remove its private copy.

## Verify or restore

From Day-Photos run `python3 tools/museum.py` to verify local display files and retained sources, generate missing previews and rebuild the manifest. The artwork index is the source of truth. For a fresh checkout or missing artwork use `python3 tools/museum.py --download`. This can transfer tens of gigabytes from third-party HTTPS sources. It stops if a download fails or a hash changes. Respect each provider’s retry guidance. The command reuses existing files on the next run.

Run `python3 -B -m unittest discover -s tools` to test the selection safeguards. The collection used Python with Pillow 13.0.0, curl and libvips 8.19.0. Encoded JPEGs can vary between builds. New thumbnails regenerated from a display copy may have small compression differences from those generated from the source. Keep a backup, since providers can change or withdraw downloads.

To restore a Mac install, quit Day Photos, run these commands from Day-Photos and reopen the app.

```sh
destination="$HOME/Library/Application Support/dev.daybrite.dayphotos/museum-v1"
mkdir -p "$destination"
rsync -a museum/museum-v1/ "$destination/"
```

On iOS the same relative directory lives under the app container’s Library/Application Support. On Android it is `files/museum-v1` inside the app container. Transfer the portable collection separately from `photos-v1`. The [art walkthrough](../dayscript/art.yaml) expects this edition’s count and opens the last work. The [desktop walkthrough](../dayscript/keys.yaml) checks keyboard focus and the opening works.
