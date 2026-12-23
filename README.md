# synth-repair

Offline producer for reproducible software repair fixtures. The first pilot is
tracked in [Factory #499](https://github.com/rmems/synthetic-factory/issues/499).

## Stable priority sort pilot

Rust generates three Python variants from one original fixture and writes a
replay manifest. The seed chooses between two equivalent mutations that add a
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

## Source and rights

`fixtures/priority_sort.py` is original to this pilot. The Factory revision
above supplies only the replay code and exclusion input. No historical code
or catalog files were copied into this checkout. A permissive license for this
producer repository has not been established. The pilot supplies no second
licensed source for v2 and no basis for training or redistribution approval.
Factory v2 catalog assembly, catalog-wide overlap and provenance checks, and
release-card evidence remain tracked in #499.
