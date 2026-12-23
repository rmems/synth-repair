"""Offline, simulated repair handoff for the existing priority-sort pilot."""

import argparse
import ast
from collections import Counter
import doctest
import hashlib
import json
from pathlib import Path
import runpy
import subprocess
from tempfile import TemporaryDirectory

from replay import PROGRAM_ID, evaluate

ROOT = Path(__file__).resolve().parents[1]
SEEDS = (42, 43)
SPLIT = "pilot_replay"
SOURCE_REVISION = "c01bbc6832a705214ff409d8828abca8009820cc"
RIGHTS = "README.md#source-and-rights"
TRUSTED_REPAIRS = ("fixtures/priority_sort.py", "fixtures/priority_sort_partial.py")


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=True, separators=(",", ":"))


def sha256(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def implementation(path):
    source = path.read_text(encoding="utf-8")
    function = ast.parse(source).body[0]
    if ast.get_docstring(function) is None:
        raise ValueError(f"Expected a fixture docstring in {path}")
    docstring = function.body[0]
    lines = source.splitlines(keepends=True)
    return "".join(lines[: docstring.lineno - 1] + lines[docstring.end_lineno :])


def teacher_task(seed, broken):
    public_examples = doctest.DocTestParser().get_examples(
        ast.get_docstring(ast.parse(broken.read_text(encoding="utf-8")).body[0])
    )
    if len(public_examples) != 2:
        raise ValueError(f"Expected two public examples in {broken}")
    return {
        "task_id": f"{PROGRAM_ID}-{seed}",
        "seed": seed,
        "family": PROGRAM_ID,
        "split": SPLIT,
        "prompt": {
            "implementation": implementation(broken),
            "requirement": (
                "Repair sort_by_priority to return a list of (priority, name, payload) "
                "tuples in ascending priority order, preserving input order for every "
                "equal priority. Accept an iterable, including empty input. "
                "Return the complete replacement function as Python source."
            ),
            "public_examples": [example.source.strip() for example in public_examples],
        },
    }


def score(task, submission, patches, verifier_hashes):
    submitted_digest = submission["input_sha256"]
    proposal = patches[submission["patch"]]
    trusted = {implementation(ROOT / name): ROOT / name for name in TRUSTED_REPAIRS}
    task_digest = sha256(canonical(task))
    evidence = {
        "task_id": task["task_id"],
        "input_sha256": task_digest,
        "submitted_input_sha256": submitted_digest,
        "proposal_sha256": sha256(proposal),
        "response_origin": "simulated",
        "public": None,
        "independent": None,
        "verifier_file_sha256": verifier_hashes,
    }
    if submitted_digest != task_digest:
        evidence.update(verdict="rejected", reason="task_digest_mismatch")
    elif proposal not in trusted:
        evidence.update(verdict="unverified", reason="unknown_patch_quarantined")
    else:
        # Only source files from the trusted checkout reach run_path.
        function = runpy.run_path(str(trusted[proposal]))["sort_by_priority"]
        public, independent = evaluate(function)
        passed = public == {"attempted": 2, "failed": 0} and all(independent.values())
        if public != {"attempted": 2, "failed": 0}:
            reason = "public_examples_failed"
        else:
            reason = next((name for name, ok in independent.items() if not ok), "all_checks_passed")
        evidence.update(
            verdict="passing" if passed else "rejected",
            reason=reason,
            public=public,
            independent=independent,
        )
    return {**evidence, "evidence_sha256": sha256(canonical(evidence))}


def verify_seed(seed, generated, recorded, verifier_hashes):
    subprocess.run(
        ["cargo", "run", "--quiet", "--offline", "--locked", "--", str(seed), str(generated)],
        cwd=ROOT,
        check=True,
    )
    task = teacher_task(seed, generated / "broken.py")
    input_sha = sha256(canonical(task))
    submissions = recorded["submissions"][str(seed)]
    other_seed = SEEDS[1] if seed == SEEDS[0] else SEEDS[0]
    proposals = {
        "full": (submissions["full"], "passing", "all_checks_passed"),
        "partial": (submissions["partial"], "rejected", "higher-priority ties"),
        "unknown": (submissions["unknown"], "unverified", "unknown_patch_quarantined"),
        "wrong_digest": (
            recorded["submissions"][str(other_seed)]["full"],
            "rejected",
            "task_digest_mismatch",
        ),
    }
    results = {}
    for label, (submission, verdict, reason) in proposals.items():
        result = score(task, submission, recorded["patches"], verifier_hashes)
        if (result["verdict"], result["reason"]) != (verdict, reason):
            raise RuntimeError(f"Seed {seed}, {label}: unexpected evidence {result}")
        results[label] = result
    return {**task, "input_sha256": input_sha}, results


def handoff(scratch):
    recorded = json.loads((ROOT / "fixtures/recorded_repairs.json").read_text(encoding="utf-8"))
    verifier_hashes = {
        name: sha256((ROOT / name).read_text(encoding="utf-8"))
        for name in (*TRUSTED_REPAIRS, "tests/repair_handoff.py", "tests/replay.py")
    }
    runs = {
        seed: verify_seed(seed, scratch / str(seed), recorded, verifier_hashes)
        for seed in SEEDS
    }
    tasks = [task for task, _ in runs.values()]
    evidence = [result for _, results in runs.values() for result in results.values()]
    candidate_task, candidate_results = runs[42]
    candidate = {
        **candidate_task,
        "source_repository": "rmems/synth-repair",
        "source_revision": SOURCE_REVISION,
        "rights_reference": RIGHTS,
        "response_origin": "simulated",
        "training_admission": "not_requested",
        "chosen": recorded["patches"]["full"],
        "rejected": recorded["patches"]["partial"],
        "ranking_reason": (
            "Both repairs pass the public examples. The partial repair changes "
            "input order for equal-priority records in the second priority group."
        ),
        "chosen_evidence_sha256": candidate_results["full"]["evidence_sha256"],
        "rejected_evidence_sha256": candidate_results["partial"]["evidence_sha256"],
    }

    counts = Counter(result["verdict"] for result in evidence)
    return {
        "teacher_tasks.json": tasks,
        "verifier_evidence.json": {
            "source_revision": SOURCE_REVISION,
            "rights_reference": RIGHTS,
            "family": PROGRAM_ID,
            "split": SPLIT,
            "counts": dict(counts),
            "proposals": evidence,
        },
        "dpo_candidate.json": candidate,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory for local artifacts")
    output = parser.parse_args().output
    if output.exists():
        parser.error("output directory must be new")
    with TemporaryDirectory() as scratch:
        artifacts = handoff(Path(scratch))
    output.mkdir()
    for filename, value in artifacts.items():
        (output / filename).write_bytes((canonical(value) + "\n").encode("utf-8"))
    print(canonical(artifacts["verifier_evidence.json"]["counts"]))


if __name__ == "__main__":
    main()
