"""A timeout, rejected rerun, or inventory mismatch cannot become a timing."""

import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from just.benchmarks._sympy_sweep_report import (
    profile_plan,
    qualifying_slowdowns,
    summarize,
)

REL = "core/tests/test_probe.py"
KEY = REL + "::TestProbe::test_parameter[zero]"


def write_attempt(root, engine, attempt, cold, warm):
    def sample(value):
        if isinstance(value, str):
            return {"status": value}
        return {"status": "pass", "wall_ns": value, "cpu_ns": value}

    path = root / "samples" / str(attempt) / engine / Path(REL).with_suffix(".json")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(
            {
                "items": [KEY],
                "exit": 0,
                "collection": [],
                "trials": {
                    KEY: {
                        "cold": sample(cold),
                        "warm": [sample(value) for value in warm],
                    }
                },
            }
        ),
        encoding="utf-8",
    )


def test_independent_cold_and_warm_medians_and_profile_selection(tmp_path):
    config = {"files": [REL], "samples": 3, "warm": 2}
    for i, cold in enumerate([100, 130, 1000]):
        write_attempt(tmp_path, "sympy_bela", i, cold, [90, 100])
        write_attempt(tmp_path, "sympy", i, 100, [100, 100])
    matched, unpaired, counts = summarize(tmp_path, config)
    assert not unpaired
    assert counts["sympy_bela", 0] == counts["sympy", 0] == 3
    assert matched[KEY]["cold"]["ratio"] == 1.3
    assert matched[KEY]["warm"]["ratio"] == 0.95
    assert profile_plan(tmp_path, config) == {REL: {KEY: "cold"}}


def test_missing_or_failing_repeat_is_not_averaged_away(tmp_path):
    config = {"files": [REL], "samples": 2, "warm": 2}
    for i in range(2):
        write_attempt(tmp_path, "sympy", i, 100, [100, 100])
    write_attempt(tmp_path, "sympy_bela", 0, 50, [50, 50])
    matched, unpaired, _ = summarize(tmp_path, config)
    assert not matched
    assert unpaired[KEY]["sympy_bela"] == "not measured"
    write_attempt(tmp_path, "sympy_bela", 1, 50, [50, "timeout"])
    matched, unpaired, _ = summarize(tmp_path, config)
    assert not matched
    assert unpaired[KEY] == {"sympy": "pass", "sympy_bela": "timeout"}
    assert profile_plan(tmp_path, config) == {}


def test_requested_but_uncollected_target_is_reported(tmp_path):
    write_attempt(tmp_path, "sympy", 0, 50, [50])
    write_attempt(tmp_path, "sympy_bela", 0, 60, [60])
    absent = REL + "::test_absent"
    config = {"files": [REL], "samples": 1, "warm": 1, "targets": {REL: [KEY, absent]}}
    matched, unpaired, _ = summarize(tmp_path, config)
    assert set(matched) == {KEY}
    assert unpaired == {absent: {"sympy": "not collected", "sympy_bela": "not collected"}}


def test_target_selection_deduplicates_phases_and_ignores_noise(tmp_path):
    from just.benchmarks.bench_sympy_sweep import target_selection

    targets = tmp_path / "targets.tsv"
    noise = REL + "::test_noise"
    targets.write_text(
        f"node\tphase\tlikely_noise\n{KEY}\tcold\t0\n{KEY}\twarm\t0\n"
        f"{noise}\twarm\t1\nother.py::test_other\tcold\t0\n",
        encoding="utf-8",
    )
    assert target_selection(targets, [REL]) == {REL: {KEY: None}}
    assert target_selection(targets, [REL], include_noise=True) == {
        REL: {KEY: None, noise: None}
    }


def test_qualifying_counts_use_phase_floor_and_deduplicate_items():
    def phase(sympy, sympy_bela):
        return {"sympy": {"wall_ns": sympy}, "sympy_bela": {"wall_ns": sympy_bela}}

    counts = qualifying_slowdowns(
        {
            "both": {
                "cold": phase(1_000_000, 3_000_000),
                "warm": phase(2_000_000, 4_000_000),
            },
            "fast_reference": {
                "cold": phase(999_999, 20_000_000),
                "warm": phase(1_000_000, 2_999_999),
            },
        }
    )
    assert counts == {
        "ge_2x": {"cold": 1, "warm": 2, "distinct_items": 2},
        "ge_3x": {"cold": 1, "warm": 0, "distinct_items": 1},
    }


def test_extension_path_rejects_other_worktree(tmp_path, monkeypatch):
    from importlib import machinery, util
    from types import SimpleNamespace

    from just.benchmarks.bench_sympy_sweep import extension_path

    package = tmp_path / "perf" / "sympy_bela"
    extension = package / "_sympy_bela.abi3.so"
    monkeypatch.setattr(
        util,
        "find_spec",
        lambda name: SimpleNamespace(submodule_search_locations=[str(package)]),
    )
    monkeypatch.setattr(
        machinery.PathFinder,
        "find_spec",
        lambda name, path: SimpleNamespace(origin=str(extension)),
    )
    assert extension_path(extension) == extension
    with pytest.raises(ValueError, match="found .*perf.*; expected .*gate"):
        extension_path(tmp_path / "gate" / extension.name)


def test_comparison_keeps_unavailable_items_out_of_threshold_counts(tmp_path):
    import csv

    from just.benchmarks.compare_sympy_sweeps import compare

    absent = REL + "::test_absent"
    config = {"files": [REL], "samples": 1, "warm": 1, "targets": {REL: [KEY, absent]}}
    before, after = tmp_path / "before", tmp_path / "after"
    for root, sympy_bela in [(before, 3_000_000), (after, 1_999_999)]:
        write_attempt(root, "sympy", 0, 1_000_000, [1_000_000])
        write_attempt(root, "sympy_bela", 0, sympy_bela, [sympy_bela])
        matched, unpaired, _ = summarize(root, config)
        if root == before:
            matched[absent] = matched[KEY]
            unpaired.pop(absent)
        (root / "summary.json").write_text(
            json.dumps(
                {
                    "matched": matched,
                    "unpaired": unpaired,
                }
            ),
            encoding="utf-8",
        )
        (root / "manifest.json").write_text(
            json.dumps(
                {
                    **config,
                    "extension_sha256": root.name,
                }
            ),
            encoding="utf-8",
        )

    output = tmp_path / "comparison.tsv"
    matched, unavailable, counts = compare(before, after, output)
    assert (matched, unavailable) == (1, 1)
    assert counts["before"]["ge_3x"] == {"cold": 1, "warm": 1, "distinct_items": 1}
    assert counts["after"]["ge_2x"] == {"cold": 0, "warm": 0, "distinct_items": 0}
    with output.open(newline="", encoding="utf-8") as stream:
        rows = {row["node"]: row for row in csv.DictReader(stream, delimiter="\t")}
    assert rows[absent]["before_status"] == "pass"
    assert json.loads(rows[absent]["after_status"])["sympy_bela"] == "not collected"
    assert rows[absent]["after_warm_bela_wall_ns"] == ""
    assert rows[KEY]["after_warm_bela_wall_ns"] == "1999999"

    with pytest.raises(ValueError, match="Incompatible benchmark manifests: warm"):
        (after / "manifest.json").write_text(
            json.dumps(
                {
                    **config,
                    "warm": 2,
                    "extension_sha256": "after",
                }
            ),
            encoding="utf-8",
        )
        compare(before, after, output)
