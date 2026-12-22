"""Synthetic fixture checks for the space-saving device gallery."""
import hashlib
from pathlib import Path
import tempfile
import unittest

from compact_museum import compact


class CompactTests(unittest.TestCase):
    def setUp(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest("Compaction requires Pillow")
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.dest = self.root / 'out'
        self.dest.mkdir()
        image = Image.effect_noise((1920, 1080), 80).convert('RGB')
        source = self.root / 'test.jpg'
        image.save(source, quality=95)
        key = hashlib.sha256(source.read_bytes()).hexdigest()
        self.work = dict(id=key, width=1920, height=1080, bytes=source.stat().st_size,
                         artist='Example', code='example')
        self.path = self.root / (key + '.jpg')
        source.rename(self.path)
        self.path.with_suffix('.thumb').write_bytes(b'synthetic preview')

    def test_derivative_preserves_source_and_preview(self):
        out = compact(self.work, self.root, self.dest)
        file = self.dest / (out['id'] + '.jpg')
        self.assertLess(out['bytes'], self.work['bytes'])
        self.assertEqual(out['code'], self.work['code'])
        self.assertEqual(out['width'], 1720)
        self.assertEqual(out['id'], hashlib.sha256(file.read_bytes()).hexdigest())
        self.assertEqual(file.with_suffix('.thumb').read_bytes(), b'synthetic preview')
        self.assertEqual(self.work['id'], hashlib.sha256(self.path.read_bytes()).hexdigest())

    def test_keep_featured_sources(self):
        for artist in ['Hieronymus Bosch', 'Pieter Bruegel the Elder']:
            work = {**self.work, 'artist': artist}
            self.assertEqual(work, compact(work, self.root, self.dest))
            self.assertEqual(self.path.read_bytes(), (self.dest / self.path.name).read_bytes())

    def test_corrupt_source(self):
        self.path.write_bytes(b'bad digest')
        with self.assertRaises(ValueError):
            compact(self.work, self.root, self.dest)
