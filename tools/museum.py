"""Verify or restore the optional, app-private Day Photos museum collection."""
import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import tempfile
import time
import unicodedata

ROOT = Path(__file__).resolve().parents[1] / "museum"
FIELDS = ("id code artist title date museum culture department medium form source credit "
          "accession license url width height bytes download_width download_height").split()

# Use object-level metadata. A department may include both painting and sculpture.
WOODBLOCK = re.compile(r"\bwood[ -]?(?:block|cut)s?\b|nishiki.e", re.I)
PAINT = re.compile(
    r"\b(?:oil|gouache|tempera|colou?rs?|oilpaint|encaustic|fresco|water-based pigment|"
    r"watercolou?rs?|ink|distemper|pigments?|acrylic|casein|painting|gold on|paint on|lacquer)\b",
    re.I,
)
EXCLUDED = re.compile(
    r"\b(?:ceramics?|pottery|porcelain|earthenware|stoneware|sculpture|statuette|"
    r"photogra\w*|bronze|vessel|lithogra\w*|etching|engraving|aquatint|screenprint|"
    r"drypoint|mezzotint|linocut|silkscreen|tapestry|relief|terracotta)\b", re.I,
)


def validate_index(rows):
    """Check the curated classification and uniqueness before changing local files."""
    seen = set()
    for row in rows:
        medium, form = row["medium"], row["form"]
        wood = WOODBLOCK.search(medium)
        if EXCLUDED.search(medium) or not (
            (form == "Woodblock print" and wood)
            or (form == "Painting" and not wood and PAINT.search(medium))
        ):
            raise ValueError(f"Check art form for {row['code']}: {form}, {medium}")
        for field in ("source_sha256", "id", "code", "url"):
            value = row[field]
            if not value or (field, value) in seen:
                raise ValueError(f"Missing or repeated {field} for {row['code']}")
            seen.add((field, value))
        if row["accession"]:
            key = (row["museum"], row["accession"])
            if key in seen:
                raise ValueError(f"Repeated accession for {row['code']}")
            seen.add(key)


def verify(path, expected):
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    if digest.hexdigest() != expected:
        raise ValueError(f"Unexpected contents of {path}")


def fetch(row, path, scratch):
    temp = scratch / "download"
    time.sleep(3 if "wikimedia.org/" in row["url"] else 1)
    subprocess.run(["curl", "--fail", "--location", "--silent", "--show-error",
                    "--proto", "=https", "--max-time", "900",
                    "--user-agent", "DayPhotos/0.1 (private art library; https://daybrite.dev)",
                    "--output", temp, "--url", row["url"]], check=True)
    verify(temp, row["source_sha256"])
    path.parent.mkdir(exist_ok=True)
    temp.replace(path)


def display_image(row, source, temp):
    if row["quality"]:
        from PIL import Image, ImageOps
        with Image.open(source) as original:
            original.draft("RGB", (1850, 1850))
            image = ImageOps.exif_transpose(original).convert("RGB")
        image.thumbnail((3400, 3400), Image.Resampling.LANCZOS)
        image.thumbnail((int(row["width"]), int(row["height"])), Image.Resampling.LANCZOS)
        image.save(temp, "JPEG", quality=int(row["quality"]))
    else:
        w, h = int(row["download_width"]), int(row["download_height"])
        length = int(max(w, h) * min(1, math.sqrt(31500000 / (w*h)), 11000 / max(w, h)))
        subprocess.run(["vips", "thumbnail", source, f"{temp}[Q=96,strip]", str(length),
                        "--output-profile", "srgb", "--size", "down",
                        "--fail-on", "error"], check=True)


def make_thumbnail(row, full, temp):
    if row["quality"]:
        from PIL import Image, ImageOps
        with Image.open(full) as image:
            ImageOps.fit(image, (360, 360), method=Image.Resampling.LANCZOS).save(
                temp, "JPEG", quality=87)
    else:
        subprocess.run(["vips", "thumbnail", full, f"{temp}[Q=88,strip]", "360",
                        "--crop", "centre", "--output-profile", "srgb",
                        "--fail-on", "error"], check=True)


def prepare(row, folder, scratch, download):
    if not re.fullmatch("[a-f0-9]{64}", row["id"]):
        raise ValueError(row["id"])
    full = folder / (row["id"] + ".jpg")
    # The original group retains its files on disk. Additional downloads are
    # temporary. Keep just their derivatives, source locations and checksums.
    if row["original"]:
        source = (folder.parent / row["original"]).resolve()
        if source.parent not in (folder.parent / "masters", folder):
            raise ValueError(row["original"])
        if not source.exists() and download:
            fetch(row, source, scratch)
        verify(source, row["source_sha256"])
    elif not full.exists():
        if not download:
            raise FileNotFoundError(full)
        source = scratch / "source"
        fetch(row, source, scratch)
    if not full.exists():
        temp = scratch / "view.jpg"
        display_image(row, source, temp)
        verify(temp, row["id"])
        temp.replace(full)
    elif not row["original"] or source != full:
        verify(full, row["id"])
    thumb = full.with_suffix(".thumb")
    if not thumb.exists():
        temp = scratch / "small.jpg"
        make_thumbnail(row, full, temp)
        temp.replace(thumb)
    if thumb.stat().st_size == 0:
        raise ValueError(thumb)
    return record(row)


def record(row):
    work = {key: row.get(key, "") for key in FIELDS}
    for key in ("width", "height", "bytes", "download_width", "download_height"):
        work[key] = int(work[key])
    terms = " ".join(work[k] for k in ("artist", "title", "museum", "date", "code",
                                       "accession", "culture", "form", "medium")).lower()
    # Keep the useful geographic terms in mixed department names.
    terms += " " + work["department"].lower().replace("painting and sculpture", "")
    tokens = terms.split()
    tokens += "".join(c for c in unicodedata.normalize("NFKD", terms)
                      if not unicodedata.combining(c)).split()
    if "cezanne" in tokens:
        tokens.append("cézanne")
    work["search"] = " ".join(dict.fromkeys(tokens))
    return work


def write_manifest(works, path):
    if not works or len({w["id"] for w in works}) != len(works):
        raise ValueError("Empty catalog or repeated image")
    if len({w["code"] for w in works}) != len(works):
        raise ValueError("Repeated object identifier")
    data = json.dumps(works, ensure_ascii=False, separators=(",", ":")).encode()
    if len(data) > 48 * 1024**2:
        raise ValueError("Manifest exceeds the app size limit")
    path.write_bytes(data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--download", action="store_true", help="Fetch missing sources over HTTPS")
    args = parser.parse_args()
    folder = ROOT / "museum-v1"
    folder.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder) as tmp, (ROOT / "catalog.csv").open(encoding="utf-8") as f:
        scratch = Path(tmp)
        rows = list(csv.DictReader(f))
        validate_index(rows)
        works = [prepare(row, folder, scratch, args.download) for row in rows]
        manifest = scratch / "catalog.json"
        write_manifest(works, manifest)
        manifest.replace(folder / "catalog.json")
        print(f"Verified {len(works)} artworks in {folder}")


if __name__ == "__main__":
    main()
