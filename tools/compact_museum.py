"""Stage a space-saving delta for an iPad with an older gallery already installed.

Given the installed manifest and a verified new gallery, emit just the additional
files and a complete replacement manifest. Copy images before activating the
manifest. Never mutate the source gallery or the transferred files in place.
"""
import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import shutil
from concurrent.futures import ThreadPoolExecutor

import museum


def compact(work, source, dest):
    from PIL import Image
    key = work['id']
    if not re.fullmatch('[a-f0-9]{64}', key):
        raise ValueError(key)
    full = source / (key + '.jpg')
    raw = full.read_bytes()
    if hashlib.sha256(raw).hexdigest() != key:
        raise ValueError(key)
    result = dict(work)
    # Preserve dedicated high-resolution selections. Other already-small files
    # also keep their original JPEG stream without an extra lossy encoding.
    if len(raw) > 305000 and not re.search(
            r'Hieronymus Bosch|Pieter Bruegel the Elder', work['artist']):
        with Image.open(io.BytesIO(raw)) as image:
            image.thumbnail((1720, 1720), Image.Resampling.LANCZOS)
            for quality in (83, 77, 72, 67):
                stream = io.BytesIO()
                image.save(stream, 'JPEG', quality=quality)
                if stream.tell() <= 285000:
                    break
            if stream.tell() < len(raw):
                raw = stream.getvalue()
                result.update(id=hashlib.sha256(raw).hexdigest(),
                              width=image.width, height=image.height, bytes=len(raw))
    new = result['id']
    path = dest / (new + '.jpg')
    if not path.exists():
        path.write_bytes(raw)
    if path.stat().st_size != len(raw):
        raise ValueError(path)
    thumb = dest / (new + '.thumb')
    if not thumb.exists():
        shutil.copyfile(source / (key + '.thumb'), thumb)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('installed', type=Path, help='Earlier catalog.json')
    parser.add_argument('output', type=Path, help='New staging directory')
    parser.add_argument('--source', type=Path, default=museum.ROOT / 'museum-v1')
    args = parser.parse_args()
    old = {r['id'] for r in json.loads(args.installed.read_bytes())}
    works = json.loads((args.source / 'catalog.json').read_bytes())
    if not old.issubset({w['id'] for w in works}):
        parser.error('The installed gallery contains images outside the new catalog')
    args.output.mkdir(parents=True, exist_ok=False)

    def stage(work):
        return work if work['id'] in old else compact(work, args.source, args.output)

    with ThreadPoolExecutor(max_workers=4) as workers:
        result = list(workers.map(stage, works))
    museum.write_manifest(result, args.output / 'catalog.json')
    print(f'{len(result)} works, {len(result)-len(old)} additions')


if __name__ == '__main__':
    main()
