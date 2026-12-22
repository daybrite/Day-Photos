"""Synthetic fixture tests for the optional art collection index."""
import unittest

import museum


def fixture(**fields):
    row = dict(
        form="Painting", medium="Oil on canvas", department="Painting and Sculpture",
        code="example", accession="test", museum="Exhibition", artist="Example",
        id="a" * 64, source_sha256="b" * 64, url="https://example.org/test.jpg",
        width="1010", height="2010", bytes="12345", download_width="1010",
        download_height="2010",
    )
    return {**row, **fields}


class IndexTests(unittest.TestCase):
    def test_approved_media(self):
        for medium in ["Oil on panel", "Opaque watercolor and gold", "Ink on silk", "Fresco"]:
            museum.validate_index([fixture(medium=medium)])
        for medium in ["Color woodblock print", "Chiaroscuro woodcut", "Wood cut on paper"]:
            row = fixture(form="Woodblock print", medium=medium)
            museum.validate_index([row])
            self.assertIn("woodblock", museum.record(row)["search"])

    def test_reject_objects_and_other_printmaking(self):
        for medium in ["", "Ceramic with painted decoration", "Ink on pottery",
                       "Oil on bronze", "Etching with watercolor", "Color lithograph",
                       "Wood engraving", "Photographic print", "Color woodblock print"]:
            with self.subTest(medium=medium), self.assertRaises(ValueError):
                museum.validate_index([fixture(medium=medium)])
        with self.assertRaises(ValueError):
            museum.validate_index([fixture(form="Woodblock print", medium="Print")])

    def test_mixed_department_does_not_misclassify_paintings(self):
        row = fixture(department="European Painting and Sculpture", title="Vase of Tulips")
        museum.validate_index([row])
        search = museum.record(row)["search"]
        self.assertIn("european", search)
        self.assertIn("vase", search)
        self.assertNotIn("sculpture", search)

    def test_different_views_of_the_same_work(self):
        first = fixture()
        second = fixture(code="another", id="c" * 64, source_sha256="d" * 64,
                         url="https://example.org/another.jpg", accession="second")
        museum.validate_index([first, second])
        for key in ["source_sha256", "id", "url", "code", "accession"]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                museum.validate_index([first, {**second, key: first[key]}])


if __name__ == "__main__":
    unittest.main()
