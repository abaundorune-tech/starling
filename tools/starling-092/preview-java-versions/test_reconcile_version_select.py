"""Offline regression fixtures for the static verifier, not tests of the Rust client or a join."""
import contextlib
import io
import unittest
from unittest.mock import patch

import reconcile_version_select as reconcile


def rust_gate(arms):
    return "pub const fn transport_admitted(self) -> bool { match self {" + arms + "} }"


class AdmissionParser(unittest.TestCase):
    def test_exhaustive_boolean_match_with_or_and_newline(self):
        source = rust_gate("Self::A |\n Self::B => true, Self::C => false,")
        self.assertEqual(reconcile.transport_admission(source, ["A", "B", "C"]),
                         {"A": True, "B": True, "C": False})

    def test_missing_variant_fails_closed(self):
        with self.assertRaises(AssertionError):
            reconcile.transport_admission(rust_gate("Self::A => true,"), ["A", "B"])

    def test_duplicate_variant_fails_closed(self):
        with self.assertRaises(AssertionError):
            reconcile.transport_admission(rust_gate("Self::A => true, Self::A => false,"), ["A"])

    def test_unknown_variant_fails_closed(self):
        with self.assertRaises(AssertionError):
            reconcile.transport_admission(rust_gate("Self::B => true,"), ["A"])

    def test_non_boolean_or_wildcard_fails_closed(self):
        for arms in ("Self::A => enabled(),", "_ => true,"):
            with self.subTest(arms=arms), self.assertRaises(AssertionError):
                reconcile.transport_admission(rust_gate(arms), ["A"])


class CurrentGate(unittest.TestCase):
    def setUp(self):
        self.addCleanup(reconcile.failures.clear)
        self.variants, self.recognized = reconcile.protocol_table()
        self.source = reconcile.read(reconcile.ADAPTER)
        self.policy = reconcile.transport_admission(self.source, self.variants)
        self.admitted = {name: row for name, row in self.recognized.items() if self.policy[name]}
        with contextlib.redirect_stdout(io.StringIO()):
            self.data = reconcile.rust_registers()

    def test_recognition_is_not_admission(self):
        self.assertEqual(self.recognized["V1_20_1"], (763, "1.20.1"))
        self.assertFalse(self.policy["V1_20_1"])
        self.assertEqual(sorted(at for at, _ in self.admitted.values()), list(range(764, 778)))

    def test_candidate_choice_store_and_rows(self):
        classify = reconcile.classify(self.data, self.admitted)
        state = reconcile.state_layer(self.data, self.admitted)
        for text in ("763", "1.20.1", "1.20"):
            with self.subTest(text=text):
                self.assertEqual(classify(text), ("unknown", None))
                self.assertEqual(state["store"]("auto", text), ("auto", False))
                self.assertNotIn(763, [r[2] for r in state["rows"](None, text) if r[0] == "Release"])
                self.assertEqual(state["rows"](None, text)[-1][0], "Refused")

    def test_auto_never_translates_candidate(self):
        decide = reconcile.verdict(self.data, self.admitted)
        for older in (False, True):
            self.assertEqual(decide("auto", 763, older), (False, ("Native",)))
            self.assertEqual(decide("763", 763, older), (False, ("Refusal", "Unknown")))
        self.assertEqual(decide("auto", 764, True), (True, ("Translate", "V1_20_2")))
        self.assertEqual(decide("auto", 764, False), (False, ("Native",)))

    def test_parser_cannot_hide_a_candidate_gate_change(self):
        # A changed text fixture, never a change to the actual Rust source.
        changed = self.source.replace("Self::V1_20_1 => false,", "Self::V1_20_1 => true,")
        self.assertNotEqual(changed, self.source)
        read = reconcile.read
        with patch.object(reconcile, "read", side_effect=lambda path: changed if path == reconcile.ADAPTER else read(path)), \
                contextlib.redirect_stdout(io.StringIO()):
            reconcile.section_table()
        self.assertIn("the 1.20.1 candidate is recognized but not admitted", reconcile.failures)
        self.assertIn("only 764..777 are admitted", reconcile.failures)


if __name__ == "__main__":
    unittest.main()
