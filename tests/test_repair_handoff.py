"""Regression checks for the offline stable-sort handoff."""

import hashlib
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import repair_handoff
from replay import evaluate


class RepairHandoffTests(unittest.TestCase):
    def test_prompt_reports_missing_docstring(self):
        with TemporaryDirectory() as scratch:
            fixture = Path(scratch) / "missing_docstring.py"
            fixture.write_text(
                "def sort_by_priority(items):\n    return list(items)\n",
                encoding="utf-8",
            )
            with self.assertRaisesRegex(ValueError, "Expected a fixture docstring"):
                repair_handoff.teacher_task(42, fixture)

    def test_verifier_requires_two_public_examples(self):
        def no_examples(items):
            """Return the items."""
            return list(items)

        with self.assertRaisesRegex(ValueError, "two public examples"):
            evaluate(no_examples)

    def test_full_fixture_preserves_ties_in_a_one_shot_iterable(self):
        path = repair_handoff.ROOT / "fixtures/priority_sort.py"
        sort_by_priority = runpy.run_path(str(path))["sort_by_priority"]
        items = [(2, "z", 0), (1, "a", 1), (2, "a", 2), (2, "a", 3)]
        self.assertEqual(
            sort_by_priority(iter(items)),
            [items[1], items[0], items[2], items[3]],
        )

    def test_candidate_evidence_uses_proposal_labels(self):
        verify_seed = repair_handoff.verify_seed

        def reverse_results(*args):
            task, results = verify_seed(*args)
            return task, dict(reversed(list(results.items())))

        with (
            TemporaryDirectory() as scratch,
            patch.object(repair_handoff, "verify_seed", side_effect=reverse_results),
        ):
            generated = Path(scratch)
            original = (repair_handoff.ROOT / "fixtures/priority_sort.py").read_text(
                encoding="utf-8",
            )
            for seed, key in ((42, "(item[0], item[1])"), (43, "item[:2]")):
                path = generated / str(seed)
                path.mkdir()
                (path / "broken.py").write_text(
                    original.replace("key=lambda item: item[0]", f"key=lambda item: {key}"),
                    encoding="utf-8",
                )
            artifacts = repair_handoff.handoff(generated)

        candidate = artifacts["dpo_candidate.json"]
        evidence = {
            proposal["evidence_sha256"]: proposal
            for proposal in artifacts["verifier_evidence.json"]["proposals"]
        }
        for role, verdict in (("chosen", "passing"), ("rejected", "rejected")):
            with self.subTest(role=role):
                proposal = evidence[candidate[f"{role}_evidence_sha256"]]
                self.assertEqual(proposal["input_sha256"], candidate["input_sha256"])
                self.assertEqual(proposal["verdict"], verdict)
                digest = hashlib.sha256(candidate[role].encode("utf-8")).hexdigest()
                self.assertEqual(proposal["proposal_sha256"], digest)


if __name__ == "__main__":
    unittest.main()
