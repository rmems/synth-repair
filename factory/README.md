# Factory code for synth-repair

This directory owns the Python implementation and regression tests for contract migration, code review, debugging, flaky tests and long-horizon programming. The packages are `acm`, `code_leftover3`, `crp`, `ffd`, `flk`, `lhc`, `lhc_w4cl`, `lll`, `mdb`, `pbc`.

The 104 Python files came unchanged from [Synthetic Factory at 94f7a20a](https://github.com/rmems/synthetic-factory/tree/94f7a20a1a437fe615a89a53b3aed39b3e8902cc). Their paths below this directory match the original paths. Factory supplies the shared Python runtime, catalogs, schemas and test helpers. The [Apache license](LICENSE) and [notice](NOTICE) apply to this directory. The original data restrictions still apply. Replay gives no training or publication permission.

## Run the 29 test modules offline

Use Python 3.15 on Linux or WSL. From this repository's root, point `factory` at a local full clone with the pinned commit. The commands create a separate temporary checkout and copy this repository's Python code over the historical version. Local edits to the Python files are included.

```sh
set -eu
factory=../synthetic-factory
work=$(mktemp -d)
git clone --quiet --no-hardlinks --no-checkout "$factory" "$work/replay"
git -C "$work/replay" checkout --quiet --detach 94f7a20a1a437fe615a89a53b3aed39b3e8902cc
cp -R factory/pipelines factory/tests "$work/replay/"
(
    cd "$work/replay"
    PYTHONPATH=.:tests python3.15 -B -m unittest -q -b test_acm_cli_branches test_acm_contract_row_counts test_acm_extract_helpers \
        test_code test_code_leftover3_cli_branches test_contract_drift \
        test_crp test_crp_cli_branches test_crp_leftover3_prior \
        test_crp_public_branches test_crp_r432 test_crp_r538 \
        test_crp_r729 test_crp_r817 test_crp_r995 \
        test_ffd_catalog test_ffd_cli test_ffd_generate \
        test_flk test_flk_public_branches test_lhc \
        test_lhc_catalog_binding test_lhc_w4cl test_lll \
        test_lll_branches test_mdb test_mdb_public_branches \
        test_pbc_mill_usage_burst test_pbc_refusals
)
```

For a source-only comparison, run `git -C "$work/replay" diff --exit-code -- pipelines tests` after the first import. Optional archive checks need Factory's `origin/legacy-mill-lane` or local AST fixtures. Never run historical publisher scripts. Use [Factory's domain assembly command](https://github.com/rmems/synthetic-factory/blob/main/docs/domain-sources.md) to test the current integration against the other repositories.
