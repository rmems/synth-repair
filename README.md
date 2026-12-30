# synth-repair

Offline producer for reproducible software repair fixtures. The first pilot is
tracked in [Factory #499](https://github.com/rmems/synthetic-factory/issues/499).

## Stable priority sort pilot

Rust emits the three Python variants and writes a replay manifest. The seed chooses between two equivalent mutations that add a
name tie-breaker. The partial repair preserves ties only at the lowest numerical
priority. The full repair preserves input order within every tie.

| Variant | Public doctests | Independent checks |
| --- | --- | --- |
| Broken | Fail | Fail |
| Partial | Pass | Fail |
| Repaired | Pass | Pass |

The independent checks cover ties at a second priority, repeated names with
distinct payloads, and empty inputs. They live in `tests/replay.py` outside the
generated directory. All variants share one program ID and the `pilot_replay`
split. The manifest contains expected outcomes for offline verification.
There is no training export in this pilot.

## Offline replay

Run replay from the checkout on Unix with Python 3 installed. On Windows, use
WSL for replay. Native Windows still supports fixture generation and Cargo tests.

```sh
cargo test --locked
cargo run --locked -- replay pilot-replay
cargo run --locked -- 42 pilot-output
```

The replay runs seeds 42 and 43 twice each, checks byte equality across every
generated file, and verifies both sets of outcomes. Both replay commands verify
artifacts in private staging before copying them to new output directories.
Staging requires a root-owned /tmp directory, sticky if shared, with root-owned
ancestors that other accounts cannot write to.
The Rust command generates the cases itself and runs the bundled verifier with
the system `python3` launcher.

To replay the gate, use Python 3.15 on Linux or WSL and a separate full-history
Factory checkout at `db679c2785958aefe85ecf2042da043cf78a9253`:

```sh
cargo run --locked -- factory-replay /path/to/pinned/factory gate-replay
```

The adapter copies the pinned commit and its reachable objects into an isolated
Git repository, disconnects the source, and verifies the copy with strict Git
object checks. It extracts the archive privately and uses Factory's `pipelines/task_gate/{proposal,gate,harness,denylist}.py`
and the actual `config/eval-exclusion/eval-denylist.json` from that checkout.
The pinned gate replay for seed 42 returned `kept/mutant_failed_doctests` with
one failure across two public examples. The gate verdict concerns the mutation
proposal. The independent Python replay supplies repair evidence.

## Offline teacher handoff

Run from the repository root with Python 3 and the locked Cargo dependencies
available locally. Generate both seed directories before running the verifier.

```sh
mkdir pilot-output
cargo run --offline --locked -- 42 pilot-output/42
cargo run --offline --locked -- 43 pilot-output/43
python -B tests/repair_handoff.py pilot-output pilot-output/handoff
```

The default example destination, `pilot-output/`, is Git-ignored. For a
second verifier run, use the same seed directory and a new output directory.
Compare SHA-256 hashes for all three JSON files.

Share only `teacher_tasks.json` with the teacher. It contains seeds 42 and 43
from family `synth-repair-priority-sort-v1`, split `pilot_replay`.
Public examples contain calls only. Keep `verifier_evidence.json`,
`dpo_candidate.json`, and the recording and verifier sources on the evaluation
side of that boundary. Keep this family together and outside training and
held-out benchmark splits.

Two local runs produced byte-identical JSON. Each run scored eight simulated
proposals across the two seeds.

| Verdict | Count | Reason |
| --- | ---: | --- |
| Passing | 2 | Full repairs passed public and independent checks, including repeated names, ties, and empty input. |
| Rejected | 4 | Two partial repairs passed the public examples but failed the second-priority tie check. Two proposals had mismatched task digests. |
| Unverified | 2 | Unknown patch text was quarantined without execution. |

The verifier matches recorded replacement source to exact trusted local variants
before running the existing checks. It executes repair functions only from the
checkout. Generated files supply prompt text. Unknown text has a hash and an
unverified verdict. Each recording carries its original task digest. The replay
checks cross-seed rejection by submitting a full repair for the other seed. The
evidence records public and independent outcomes separately. The DPO candidate
and verifier evidence identify the pinned `rmems/synth-repair` source revision
and include content hashes for the fixture sources, Cargo inputs, and recorded
proposals. The handoff checks these inputs against the pinned revision's
manifest before scoring. Hashes use UTF-8
source with LF for text and compact, key-sorted JSON without a trailing newline
for task and evidence objects. The input hash omits its own field, and the
evidence hash omits its own field.

The single DPO candidate uses seed 42 and two simulated responses to the same
prompt. The partial repair appears only on the rejected side. No SFT examples
are produced. The shared Factory tool-world format uses episode messages,
captured tool actions and observations, and a terminal replay predicate. This
patch pair has replacement source and separate public and independent verdicts.
It carries source, rights, family, split and evidence references for handoff.
Teacher transport and admission remain separate.

## Source and rights

`fixtures/priority_sort.py` is original to the pilot in synth-repair revision
`c01bbc6832a705214ff409d8828abca8009820cc`. The separate Factory checkout
supplies only the gate replay code and exclusion input. No historical code
or catalog files were copied into this checkout. A permissive license for this
producer repository has not been established. The pilot supplies no second
licensed source for v2 and no basis for training or redistribution approval.
Factory v2 catalog assembly, catalog-wide overlap and provenance checks, and
release-card evidence remain tracked in #499.
