"""Runs the shared test data on the Python package. Needs no database."""
import datetime
import json
import pathlib
import unittest

from everyname import KEY_VERSION, InvalidName, PersonName

ROOT = pathlib.Path(__file__).resolve().parents[3]


def load(name):
    return json.loads((ROOT / f"testdata/{name}.json").read_text(encoding="utf-8"))


def build(fields):
    return PersonName(**{k: v for k, v in fields.items() if k != "variant_of"})


class SharedTestData(unittest.TestCase):
    def test_names(self):
        golden = load("keys")
        self.assertEqual(golden["key_version"], KEY_VERSION)
        for case in load("names")["cases"]:
            with self.subTest(case["id"]):
                name, want = build(case["name"]), case["expected"]
                for field, value in case["name"].items():
                    if field != "variant_of":
                        self.assertEqual(getattr(name, field), value)
                self.assertEqual(name.flags, want["flags"])
                self.assertEqual(name.sort_text, want["sort_as"])
                self.assertEqual(name.legacy, (want["legacy"]["first_name"], want["legacy"]["last_name"]))
                self.assertEqual([list(k) for k in name.keys], golden["keys"][case["id"]])
                for query in want["found_by"]:
                    self.assertTrue(name.matches(query), query)
                for query in want["not_found_by"]:
                    self.assertFalse(name.matches(query), query)

    def test_invalid(self):
        for case in load("invalid")["cases"]:
            if "input_hex" in case:
                continue  # bytes; a Python text is already decoded
            text = case["input"] if "input" in case else case["input_repeat"][0] * case["input_repeat"][1]
            with self.subTest(case["id"]), self.assertRaises(InvalidName) as e:
                PersonName(text)
            self.assertEqual(e.exception.code, case["expected_error"])

    def test_hostile(self):
        for case in load("hostile")["cases"]:
            with self.subTest(case["id"]):
                name = PersonName(case["input"])
                self.assertEqual((name.full_name, name.flags), (case["input"], case["flags"]))


class Fields(unittest.TestCase):
    def test_errors_and_repr_hide_the_name(self):
        for bad in ("Secret\n", "Secret\ud800"):
            with self.assertRaises(InvalidName) as e:
                PersonName(bad)
            self.assertNotIn("Secret", repr(e.exception))
            self.assertIsNone(e.exception.__context__)
        self.assertNotIn("Secret", repr(PersonName("Secret Anna")))

    def test_empty_fields_are_left_out(self):
        name = PersonName("Anna", locale="", name_order="", call_me="", reading="", sort_as="", parts={"given": "", "surname": None})
        self.assertEqual(name, PersonName("Anna"))

    def test_wrong_fields(self):
        for fields in ({"locale": "hu_HU"}, {"name_order": "x"}, {"name_use": "x"}, {"origin": "x"}, {"parts": {"middle": "x"}}):
            with self.subTest(fields), self.assertRaises(ValueError):
                PersonName("Anna", **fields)
        with self.assertRaises(TypeError):
            PersonName("Anna", parts={"given": 1})

    def test_dates(self):
        name = PersonName("Anna", valid_from=datetime.date(987, 1, 2), valid_to=datetime.datetime(2020, 3, 4, 5))
        self.assertEqual((name.valid_from, name.valid_to), (datetime.date(987, 1, 2), datetime.date(2020, 3, 4)))


if __name__ == "__main__":
    unittest.main()
