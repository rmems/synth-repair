"""Replay the pilot through the pinned Factory task gate with its real denylist."""

import json
import subprocess
import sys
from pathlib import Path

FACTORY_REVISION = "db679c2785958aefe85ecf2042da043cf78a9253"
STABLE = "return sorted(items, key=lambda item: item[0])"


def check(factory, output):
    revision = subprocess.check_output(["git", "-C", factory, "rev-parse", "HEAD"], text=True)
    if revision.strip() != FACTORY_REVISION:
        raise SystemExit(f"Factory must be checked out at {FACTORY_REVISION}")

    sys.path.insert(0, str(factory / "pipelines"))
    from task_gate import dedup_index, denylist, gate, harness, proposal, vocabulary

    deny_path = factory / "config/eval-exclusion/eval-denylist.json"
    rules = gate.Rules(denylist.load_denylist(deny_path), dedup_index.PriorIndex.empty())
    manifest = json.loads((output / "manifest.json").read_text(encoding="utf-8"))
    original = (output / "repaired.py").read_text(encoding="utf-8")
    broken = (output / "broken.py").read_text(encoding="utf-8")
    prefix, suffix = original.split(STABLE)
    assert broken.startswith(prefix) and broken.endswith(suffix)
    replacement = broken[len(prefix) : len(broken) - len(suffix)]

    program_id = manifest["program_id"]
    program = proposal.GateProgram(program_id, original, "sort_by_priority")
    item = proposal.GateProposal(
        f"pilot-{manifest['seed']}", program_id, replacement, source=vocabulary.SOURCE_PROCEDURAL,
        original_text=STABLE,
    )
    decision = gate.Gate({program_id: program}, rules, harness.SubprocessHarness()).decide(item)
    assert (decision.verdict, decision.detail) == (
        vocabulary.VERDICT_KEPT, vocabulary.DETAIL_MUTANT_FAILED_DOCTESTS,
    ), decision
    assert decision.doctests == {"attempted": 2, "failed": 1}, decision
    print(f"{program_id}: {decision.verdict}/{decision.detail} {decision.doctests}")


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
