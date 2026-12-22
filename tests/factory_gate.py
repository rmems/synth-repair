"""Replay the pilot through the pinned Factory task gate with its real denylist."""

import json
import subprocess
import sys
from pathlib import Path

FACTORY_REVISION = "db679c2785958aefe85ecf2042da043cf78a9253"
STABLE = "return sorted(items, key=lambda item: item[0])"


def verify_factory_checkout(factory):
    revision = subprocess.check_output(["git", "-C", factory, "rev-parse", "HEAD"], text=True)
    if revision.strip() != FACTORY_REVISION:
        raise SystemExit(f"Factory must be checked out at {FACTORY_REVISION}")

    status = subprocess.check_output(
        ["git", "-C", factory, "status", "--porcelain", "--untracked-files=all"], text=True,
    )
    if status:
        raise SystemExit(f"Factory checkout must be clean:\n{status}")


def mutation_replacement(original, broken):
    count = original.count(STABLE)
    if count != 1:
        raise SystemExit(f"Expected one stable sort statement, found {count}")
    prefix, suffix = original.split(STABLE, 1)
    start = len(prefix)
    end = len(broken) - len(suffix)
    error = "Broken fixture must change only the stable sort statement"
    if end < start:
        raise SystemExit(error)
    if (broken[:start], broken[end:]) != (prefix, suffix):
        raise SystemExit(error)
    return broken[start:end]


def check(factory, output):
    verify_factory_checkout(factory)
    pipelines = factory / "pipelines"
    previous_path = sys.path[:]
    try:
        sys.path.insert(0, str(pipelines))
        from task_gate import dedup_index, denylist, gate, harness, proposal, vocabulary
    finally:
        sys.path[:] = previous_path
    if Path(gate.__file__).resolve() != pipelines / "task_gate/gate.py":
        raise SystemExit(f"Task gate was imported from another checkout: {gate.__file__}")

    deny_path = factory / "config/eval-exclusion/eval-denylist.json"
    rules = gate.Rules(denylist.load_denylist(deny_path), dedup_index.PriorIndex.empty())
    manifest = json.loads((output / "manifest.json").read_text(encoding="utf-8"))
    original = (output / "repaired.py").read_text(encoding="utf-8")
    broken = (output / "broken.py").read_text(encoding="utf-8")
    replacement = mutation_replacement(original, broken)

    program_id = manifest["program_id"]
    program = proposal.GateProgram(program_id, original, "sort_by_priority")
    item = proposal.GateProposal(
        f"pilot-{manifest['seed']}", program_id, replacement, source=vocabulary.SOURCE_PROCEDURAL,
        original_text=STABLE,
    )
    decision = gate.Gate({program_id: program}, rules, harness.SubprocessHarness()).decide(item)
    if (decision.verdict, decision.detail) != (
        vocabulary.VERDICT_KEPT, vocabulary.DETAIL_MUTANT_FAILED_DOCTESTS,
    ):
        raise SystemExit(f"Unexpected gate verdict: {decision}")
    if decision.doctests != {"attempted": 2, "failed": 1}:
        raise SystemExit(f"Unexpected doctest counts: {decision}")
    print(f"{program_id}: {decision.verdict}/{decision.detail} {decision.doctests}")


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
