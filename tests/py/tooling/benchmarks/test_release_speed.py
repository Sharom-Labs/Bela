"""Release comparisons do not hide missing work or run downloaded programs."""

import pytest

from just.benchmarks.release_speed import collect, paired_order
from just.benchmarks.speed_corpora import mine
from just.benchmarks.speed_math import expression, judge
from just.benchmarks.speed_report import ipc_outliers, per_item
from just.benchmarks.speed_worker import CONFIGS


def test_miner_keeps_mathematics_but_not_executable_source_or_shadowed_calls():
    source = """
import sympy as m
from sympy import simplify as red
x = m.symbols('x', positive=True)
a = m.expand((x+1)**4)
b = red(__import__('os').system('no'))
red = f
c = red(x)
d = m.simplify(x + unresolved)
"""
    [(row, _)] = list(mine(source))
    assert row == {
        "op": "expand",
        "source": "(x + 1) ** 4",
        "symbols": {"x": {"positive": True}},
    }
    with pytest.raises(ValueError, match="mathematical expression"):
        expression("open('/etc/passwd')", {})


@pytest.mark.parametrize(
    ("candidate", "verdict"),
    [
        ("x**3/3", "agrees"),
        ("7+x**3/3", "agrees"),
        ("x**3", "disagreement"),
        ("y", "undecided"),
    ],
)
def test_antiderivative_judging_checks_the_derivative_not_the_printed_form(
    candidate, verdict
):
    row = {"op": "integrate", "source": "x**2", "variable": "x", "symbols": {"x": {}}}
    assert judge(row, "value", candidate)["status"] == verdict
    assert judge(row, "held", "Integral(x**2, x)")["status"] == "held"


def samples():
    for engine in CONFIGS:
        for i in range(3):
            yield {
                "event": "sample",
                "corpus": "simplify",
                "id": "A",
                "phase": "cold",
                "config": engine,
                "repeat": i,
                "instructions": 100_000,
                "cycles": 100_000,
                "ipc": 1,
                "kind": "value",
                "check": {"status": "agrees"},
            }


def test_only_equivalent_work_in_complete_four_way_pairs_is_timed():
    manifest = {"repeats": 3, "mode": "instructions"}
    key = ("simplify", "A", "cold")
    good, missing, _, _ = per_item(manifest, list(samples()))
    assert len(good[key]) == 4 and not missing
    good, missing, _, _ = per_item(manifest, list(samples())[:-1])
    assert not good and missing[key] == "unpaired repetitions"
    rows = list(samples())
    rows[2]["kind"] = "held"
    rows[2]["check"] = {"status": "held"}
    good, missing, _, _ = per_item(manifest, rows)
    assert not good and missing[key].startswith("not equivalent work")


def test_wall_ipc_flags_do_not_hide_raw_samples():
    rows = list(samples())
    rows[1]["ipc"] = 0.65
    rows[1]["cycles"] = 154_000
    assert ipc_outliers(rows[:3]) == [rows[1]]
    good, missing, flagged, _ = per_item({"mode": "wall", "repeats": 3}, rows)
    assert missing[("simplify", "A", "cold")] == "IPC outlier; rerun required"
    assert not good and flagged == [rows[1]]
    assert paired_order(0)[:2] == paired_order(1)[:2][::-1]


def test_guard_results_include_child_failure_not_a_silent_missing_row():
    request = {"file": "core/tests/test_symbol.py", "tests": ["test_symbol"]}
    [result] = collect(
        'RESULTS {"<import>":"error: missing"}',
        "",
        1,
        False,
        request,
        "dialect-rust",
        0,
    )
    assert result["event"] == "failure" and result["reason"] == "error: missing"


def test_meijer_guard_with_a_reviewed_decline_does_not_enter_speedups(tmp_path):
    import json

    from just.benchmarks.speed_report import write

    request = {
        "file": "integrals/tests/test_meijerint.py",
        "tests": ["test_issue_10681"],
    }
    corpus = "sympy-suite"
    ident = f"{request['file']}::{request['tests'][0]}"
    rows = []
    for config in CONFIGS:
        sample = {
            "event": "sample",
            "config": config,
            "repeat": 0,
            "corpus": corpus,
            "id": ident,
            "phase": "cold",
            "instructions": 1000,
            "cycles": 1000,
            "wall_ns": 200,
        }
        rows.extend(
            collect(
                "SPEED " + json.dumps(sample) + '\nRESULTS {"test_issue_10681":"pass"}',
                "",
                0,
                False,
                request,
                config,
                0,
            )
        )
    assert len(rows) == 4 and all(
        row["check"]["status"] == "guard-pass" for row in rows
    )
    good, missing, _, _ = per_item({"repeats": 1, "mode": "instructions"}, rows)
    assert not good
    assert missing[(corpus, ident, "cold")].startswith("not equivalent work")

    # Publishing the matched items is still valid: all four edited-guard
    # samples remain in the raw stream, but the omitted row is disclosed.
    unchanged = [
        row | {"id": "core/tests/test_symbol.py::test_ok", "kind": "guard-pass"}
        for row in rows
    ]
    for mode in ("instructions", "wall"):
        manifest = {
            "event": "manifest",
            "mode": mode,
            "repeats": 1,
            "partial": False,
            "inventory": {corpus: {"selected": 2}},
            "compiled": {
                "dialect-rust": {"sha256": "a"},
                "dialect-flint": {"sha256": "b"},
            },
            "plan_sha256": "p",
            "guard_roster_sha256": "r",
            "harness_sha256": "h",
        }
        (tmp_path / (mode + ".jsonl")).write_text(
            "".join(
                json.dumps(event) + "\n"
                for event in [
                    manifest,
                    *rows,
                    *unchanged,
                    {"event": "finished", "machine": {}},
                ]
            ),
            encoding="utf-8",
        )
    assert write(tmp_path) == 0
    assert "**Publication ready.**" in (tmp_path / "table.md").read_text()
    [omission] = (tmp_path / "wall-omissions.jsonl").read_text().splitlines()
    assert json.loads(omission)["id"] == ident


def test_recorded_sage_outputs_are_independently_corroborated():
    import re

    from just.benchmarks.speed_corpora import CORPORA, jsonl

    for row in jsonl(CORPORA / "sage/cases.jsonl"):
        result = row["sage_output"]
        if isinstance(result, str):
            result = re.sub(r"\be\b", "E", result.replace("^", "**"))
        verdict = judge(
            row, "collection" if isinstance(result, list) else "value", result
        )
        assert verdict["status"] == "agrees", (row["id"], verdict)


def test_instruction_only_table_is_not_publishable(tmp_path):
    import json

    from just.benchmarks.speed_report import write

    events = [
        {
            "event": "manifest",
            "mode": "instructions",
            "repeats": 3,
            "warm_calls": 1,
            "partial": False,
            "inventory": {"simplify": {"selected": 1}},
        },
        *samples(),
        *(
            event | {"corpus": "sympy-suite", "id": name + "::test_basic"}
            for name in ("core/tests/test_expr.py", "core/tests/test_symbol.py")
            for event in samples()
        ),
        {"event": "finished", "machine": {}},
    ]
    (tmp_path / "instructions.jsonl").write_text(
        "".join(json.dumps(event) + "\n" for event in events), encoding="utf-8"
    )
    assert write(tmp_path) == 0
    table = (tmp_path / "table.md").read_text(encoding="utf-8")
    assert "Not ready for publication" in table
    assert "SymPy/FLINT instructions" in table and "bela/FLINT ms" in table
    assert "| simplify (cold) | 1 / — | 0 / — | 100,000 |" in table
    assert "| suite/core.tests.test_expr (cold) | 1 / — |" in table
    assert "| suite/core.tests.test_symbol (cold) | 1 / — |" in table


def test_resume_does_not_repeat_a_committed_four_way_job(tmp_path, monkeypatch):
    import json
    from contextlib import nullcontext
    from types import SimpleNamespace

    from just.benchmarks import release_speed
    from just.benchmarks.speed_report import inputs

    def wheel(directory, variant):
        return {"git_sha": "fixture", "sha256": variant, "root": str(directory)}

    invocations = []

    def timing_child(python, request, config, repeat, warm, timeout):
        file, [test] = request["file"], request["tests"]
        invocations.append((file, config))
        sample = {
            "event": "sample",
            "config": config,
            "repeat": repeat,
            "corpus": "sympy-suite",
            "id": f"{file}::{test}",
            "phase": "cold",
            "call": 0,
            "instructions": 5,
            "cycles": 10,
        }
        return (
            f"SPEED {json.dumps(sample)}\nRESULTS {json.dumps({test: 'pass'})}",
            "",
            0,
            False,
        )

    monkeypatch.setattr(release_speed.speed_wheels, "verify", wheel)
    monkeypatch.setattr(release_speed, "command_output", timing_child)
    monkeypatch.setattr(release_speed.slots, "allot", lambda *_: nullcontext())
    monkeypatch.setattr(release_speed, "machine", dict)
    args = SimpleNamespace(
        wheels=tmp_path,
        output=tmp_path,
        rerun_ipc=False,
        mode="instructions",
        python=tmp_path / "python",
        quiet_max_load=2.0,
        warm=1,
        repeats=1,
        timeout=1,
        seed=7,
        wall_window=None,
        resume=False,
        job_budget=1,
    )
    plan = {
        "rows": [],
        "suite": {"core/a.py": ["test_a"], "core/b.py": ["test_b"]},
        "inventory": {"sympy-suite": {"selected": 2}},
        "partial": True,
        "guard_roster_sha256": "fixture",
    }
    raw = release_speed.run(args, plan)
    assert len(invocations) == 4 and not inputs(raw)[2]
    with raw.open("ab") as stream:
        stream.write(b'{"event":"job"')  # simulate an interrupted append
    args.resume = True
    release_speed.run(args, plan)
    _, rows, complete = inputs(raw)
    assert complete and len(rows) == 8
    assert len(invocations) == len(set(invocations)) == 8


def test_job_order_survives_saving_the_plan_with_sorted_keys():
    import json

    from just.benchmarks.release_speed import jobs

    plan = {"rows": [], "suite": {"z.py": ["x"], "d.py": ["y"], "a.py": ["z"]}}
    saved = json.loads(json.dumps(plan, sort_keys=True))
    assert jobs(plan, 1206) == jobs(saved, 1206)


def test_simplify_stress_fixture_accepts_the_large_exact_rational():
    import runpy

    from just.benchmarks.speed_corpora import CORPORA

    case = next(
        c
        for c in runpy.run_path(str(CORPORA / "simplify/cases.py"))["CASES"]
        if c.id == "rational-high-gcd-05"
    )
    row = {
        "corpus": "simplify",
        "op": "simplify",
        "source": case.expression,
        "symbols": {"x": {"real": True}},
    }
    assert judge(row, "value", case.target)["status"] == "agrees"


def test_native_partial_fractions_preserve_the_dialect_variable(tmp_path):
    from just.benchmarks.speed_corpora import native_rows

    source = tmp_path / "apart.py"
    source.write_text(
        '[("apart", [E("1/(x*y + 1)")], {}),'
        '("apart", [E("(x+y)/(x*x-y*y)"), E("y")], {})]',
        encoding="utf-8",
    )
    [(case, _)] = native_rows(source)
    assert case == {
        "op": "apart",
        "source": "(x+y)/(x*x-y*y)",
        "symbols": {"x": {}, "y": {}},
        "variable": "y",
    }


@pytest.mark.parametrize("assumptions", [{}, {"integer": True}])
def test_multivariate_corroboration_does_not_check_one_affine_slice(assumptions):
    row = {
        "op": "simplify",
        "source": "x-y",
        "symbols": {"x": assumptions, "y": assumptions},
    }
    guessed_difference = "-1" if assumptions else "-1/17"
    assert judge(row, "value", guessed_difference)["status"] == "disagreement"


def test_identity_claim_is_checked_against_both_operands_not_a_zero_label():
    row = {
        "op": "identity",
        "source": "x+1",
        "rhs": "x-1",
        "expected": "0",
        "symbols": {"x": {}},
    }
    assert judge(row, "value", "0")["status"] == "disagreement"
    assert judge(row, "value", "2")["status"] == "agrees"


@pytest.mark.parametrize(
    ("source", "rhs"),
    [
        ("exp(exp(a)*exp(b))", "exp(exp(a+b))"),
        ("d**(c**a*c**b)", "d**(c**(a+b))"),
    ],
)
def test_nested_exponent_identity_is_not_rejected_after_numeric_cancellation(
    source, rhs
):
    from just.benchmarks.release_review import corroborate

    row = {
        "corpus": "known_good",
        "op": "identity",
        "source": source,
        "rhs": rhs,
        "expected": "0",
        "symbols": {name: {} for name in "abcd"},
    }
    assert corroborate(row, "value", "0")["status"] == "agrees"
    # A changed exponent is not a rounding error.
    row["rhs"] = rhs.replace("a+b", "a+b+1")
    assert corroborate(row, "value", "0")["status"] == "disagreement"


def test_definite_integral_without_a_recorded_answer_uses_independent_quadrature():
    row = {
        "op": "definite",
        "source": "sqrt(x*(1-x))",
        "symbols": {"x": {}},
        "variable": "x",
        "lower": "0",
        "upper": "1",
    }
    assert judge(row, "value", "pi/8")["status"] == "agrees"
    assert judge(row, "value", "pi/4")["status"] == "disagreement"


def test_known_good_hypergeometric_identity_uses_inert_parameter_lists():
    row = {
        "corpus": "known_good",
        "op": "identity",
        "source": "atan(z)",
        "rhs": "z*hyper([1,1/2],[3/2],-z**2)",
        "symbols": {"z": {}},
    }
    assert judge(row, "value", "0")["status"] == "agrees"
    assert judge(row, "value", "1")["status"] == "disagreement"
    with pytest.raises(ValueError, match="supported mathematical expression"):
        expression(row["rhs"], row["symbols"])


def test_slowdown_triage_names_the_work_item_contributing_to_a_slow_row(tmp_path):
    import csv
    import json

    from just.benchmarks.speed_report import write

    records = [
        {
            "event": "manifest",
            "mode": "instructions",
            "repeats": 3,
            "warm_calls": 1,
            "partial": False,
            "inventory": {"simplify": {"selected": 2}},
        }
    ]
    for event in samples():
        records.append(event | {"id": "baseline"})
        records.append(
            event
            | {
                "id": "large-polynomial",
                "instructions": 105_000
                if event["config"] == "dialect-rust"
                else 100_000,
            }
        )
    records.append({"event": "finished", "machine": {}})
    (tmp_path / "instructions.jsonl").write_text(
        "".join(json.dumps(event) + "\n" for event in records), encoding="utf-8"
    )
    assert write(tmp_path) == 0
    with (tmp_path / "slowdowns.tsv").open(encoding="utf-8", newline="") as stream:
        [slowdown] = csv.DictReader(stream, delimiter="\t")
    assert slowdown["config"] == "dialect-rust"
    assert slowdown["largest positive paired deltas"] == "large-polynomial (+5,000)"


def test_piecewise_judge_checks_the_exceptional_branch_not_just_open_intervals():
    row = {
        "corpus": "simplify",
        "op": "simplify",
        "source": "Piecewise((3,Eq(x,1)),((x**2-1)/(x-1),True))",
        "symbols": {"x": {"real": True}},
    }
    assert (
        judge(row, "value", "Piecewise((3,Eq(x,1)),(x+1,True))")["status"] == "agrees"
    )
    assert judge(row, "value", "x+1")["status"] == "disagreement"
    assert judge(row, "value", "(x**2-1)/(x-1)")["status"] == "disagreement"


def test_held_square_root_fixture_keeps_both_real_signs():
    row = {
        "corpus": "simplify",
        "op": "simplify",
        "source": "Pow(x**2,Rational(1,2),evaluate=False)",
        "symbols": {"x": {"real": True}},
    }
    assert judge(row, "value", "Abs(x)")["status"] == "agrees"
    assert judge(row, "value", "x")["status"] == "disagreement"


@pytest.mark.parametrize(
    ("mode", "metric", "ratio_count"),
    [("instructions", "instructions", 12), ("wall", "wall_ns", 6)],
)
def test_histogram_export_joins_items_and_summarizes_ratios_within_repeats(
    tmp_path, mode, metric, ratio_count
):
    import csv
    import hashlib
    import json

    from just.benchmarks.release_items import export

    plan = {
        "rows": [{"corpus": "simplify", "id": "A"}, {"corpus": "simplify", "id": "B"}],
        "suite": {"core/tests/test_subs.py": ["test_Subs_subs", "test_Subs_subs"]},
    }
    manifest = {
        "event": "manifest",
        "mode": mode,
        "repeats": 3,
        "plan_sha256": hashlib.sha256(
            json.dumps(plan, sort_keys=True).encode()
        ).hexdigest(),
    }
    observed = []
    for row in samples():
        engine, repeat = row["config"], row["repeat"]
        costs = {
            "sympy-python": [100, 400, 900],
            "dialect-rust": [100, 100, 300],
        }
        observed.append(
            row | {"wall_ns": 1} | {metric: costs.get(engine, [200, 200, 200])[repeat]}
        )
        observed.append(row | {"id": "B", "kind": "held", "check": {"status": "held"}})
    raw = tmp_path / f"{mode}.jsonl"
    raw.write_text(
        "".join(json.dumps(r) + "\n" for r in [manifest, *observed]), encoding="utf-8"
    )
    assert export(tmp_path, plan) == (12, ratio_count)
    items = [
        json.loads(line) for line in (tmp_path / "items.jsonl").read_text().splitlines()
    ]
    assert {(row["id"], row["config"]) for row in items} == {
        (item, engine)
        for item in ("A", "B", "core/tests/test_subs.py::test_Subs_subs")
        for engine in CONFIGS
    }
    assert all(
        row["modes"][mode]["phases"]["cold"]["paired_checked"] == (row["id"] == "A")
        for row in items
    )
    with (tmp_path / "item-ratios.tsv").open(newline="", encoding="utf-8") as stream:
        ratios = list(csv.DictReader(stream, delimiter="\t"))
    assert all(r["id"] == "A" and r["mode"] == mode for r in ratios)
    assert {r["metric"] for r in ratios} == (
        {metric, "cycles"} if mode == "instructions" else {metric}
    )
    [pair] = [
        r
        for r in ratios
        if (r["metric"], r["baseline"], r["candidate"])
        == (metric, "sympy-python", "dialect-rust")
    ]
    assert [
        float(pair[k])
        for k in (
            "speedup_min",
            "speedup_q1",
            "speedup_median",
            "speedup_q3",
            "speedup_max",
        )
    ] == [1, 2, 3, 3.5, 4]


def test_new_pause_sha_can_collect_wall_first_without_mixing_instruction_cohorts(
    tmp_path, monkeypatch
):
    from contextlib import nullcontext
    from types import SimpleNamespace

    from just.benchmarks import release_speed
    from just.benchmarks.speed_report import inputs, write

    settings = SimpleNamespace(
        mode="wall",
        rerun_ipc=False,
        wall_first=True,
        wheels=tmp_path,
        output=tmp_path,
        repeats=4,
        warm=3,
        seed=1,
        timeout=1,
        quiet_max_load=2,
        python=tmp_path / "python",
        resume=False,
        wall_window="reserved test window",
    )
    plan = {
        "rows": [],
        "suite": {},
        "inventory": {},
        "partial": False,
        "guard_roster_sha256": "fixture",
    }
    monkeypatch.setattr(
        release_speed.speed_wheels, "verify", lambda *_: {"git_sha": "pause-sha"}
    )
    monkeypatch.setattr(release_speed.slots, "allot", lambda *_: nullcontext())
    monkeypatch.setattr(release_speed, "quiet_window", lambda *_: nullcontext())
    monkeypatch.setattr(release_speed, "machine", dict)
    older_baseline = tmp_path / "instructions.jsonl"
    older_baseline.write_text("an older measurement", encoding="utf-8")
    with pytest.raises(ValueError, match="separate output"):
        release_speed.run(settings, plan)
    assert not (tmp_path / "wall.jsonl").exists()
    older_baseline.unlink()
    settings.wall_first = False
    with pytest.raises(ValueError, match="paired instruction run"):
        release_speed.run(settings, plan)
    settings.wall_first = True
    wall = release_speed.run(settings, plan)
    header, _, complete = inputs(wall)
    assert complete and header["quiet_window"] == "reserved test window"
    assert not older_baseline.exists()
    assert write(tmp_path) == 0
    assert "Not ready for publication" in (tmp_path / "table.md").read_text(
        encoding="utf-8"
    )


def test_printed_rounding_does_not_hide_an_incorrect_polynomial_primitive():
    from just.benchmarks.release_review import corroborate

    row = {
        "op": "integrate",
        "source": "0.0108593074616794*x**2 + 9.3725745846565*x",
        "symbols": {"x": {}},
        "variable": "x",
    }
    actual = "0.00361976915389313*x**3 + 4.68628729232825*x**2"
    assert corroborate(row, "value", actual)["status"] == "agrees"
    assert (
        corroborate(row, "value", actual.replace("4.68628729232825", "4.68628"))[
            "status"
        ]
        == "disagreement"
    )
    assert (
        corroborate(row | {"source": "x**2"}, "value", "0.333333333333333*x**3")[
            "status"
        ]
        == "disagreement"
    )
