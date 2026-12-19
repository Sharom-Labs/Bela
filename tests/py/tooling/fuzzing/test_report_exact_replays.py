"""Reporting invariants for overlapping exact replay ledgers."""


def test_exact_replay_report_updates_one_descriptor_without_replacing_its_cohort(
    tmp_path,
):
    import json

    from just.fuzzing.report_adversarial import (
        summarize_exact_replays,
        unresolved_replay_rows,
    )

    def row(n, proof):
        case = {"kind": "expr", "op": "simplify", "arg": None, "desc": ["int", n]}
        native = {"value": ["ok", f"Integer({n})"], "proof": {"kind": proof}}
        reference = {"value": ["ok", "Integer(10)"], "proof": {"kind": "refuted"}}
        return {
            "case": case,
            "backends": {"native": native, "dialect": native, "reference": reference},
        }

    before, after = tmp_path / "before.jsonl", tmp_path / "after.jsonl"
    before.write_text(
        "\n".join(map(json.dumps, [row(1, "refuted"), row(2, "unknown")])) + "\n"
    )
    after.write_text(json.dumps(row(1, "proven-by-exact-check")) + "\n")
    counts = summarize_exact_replays([before, after])["simplify"]
    assert (
        counts["cases"],
        counts["sympy_bela"],
        counts["sympy"],
        counts["unresolved"],
    ) == (2, 0, 2, 1)
    assert list(unresolved_replay_rows([before, after])) == [row(2, "unknown")]


def test_campaign_report_cannot_replace_a_slice_with_an_unrelated_replay(tmp_path):
    import json

    import pytest

    from just.fuzzing.report_adversarial import summarize

    initial, replay = tmp_path / "a.json", tmp_path / "b.json"
    key = "limit/regression-shapes"

    def write(path, *, seed=873, count=2, offset=0):
        path.write_text(
            json.dumps(
                {
                    "seed": seed,
                    "offset": offset,
                    "per_family": 2,
                    "rows": {key: {"same-rendering": count}},
                }
            )
        )
        path.with_suffix(".jsonl").touch()

    write(initial)
    for settings in ({"seed": 877}, {"count": 1}, {"offset": 1}):
        write(replay, **settings)
        with pytest.raises(ValueError, match="not complete matching slices"):
            summarize([initial, replay], replace_rows=True)
    write(replay)
    assert summarize([initial, replay], replace_rows=True)["limit"]["cases"] == 2


def test_distinct_audit_does_not_count_duplicate_draws(tmp_path):
    import json

    from just.fuzzing.report_adversarial import audit_distinct

    path = tmp_path / "sample.json"
    path.write_text(
        json.dumps(
            {
                "seed": 853,
                "offset": 0,
                "per_family": 40,
                "rows": {"trigsimp/assumptions-branches": {"same-rendering": 40}},
            }
        )
    )
    assert list(audit_distinct(path)) == [
        ("trigsimp", "assumptions-branches", 853, 40, 5)
    ]


def test_focused_trig_draws_do_not_repeat_the_original_five_shapes():
    from just.fuzzing._fuzz_adversarial import case

    descriptors = {
        repr(case(907, i, "trigsimp", "trig-near-cancel")["desc"]) for i in range(2000)
    }
    assert len(descriptors) == 2000


def test_dense_root_slice_is_distinct():
    from just.fuzzing._fuzz_adversarial import case

    draws = [case(911, i, "roots", "roots-close-multiplicities") for i in range(2000)]
    assert len({repr(c["desc"]) for c in draws}) == len(draws)
    assert all("expand(" not in c["desc"][3][0][2] for c in draws)


def test_ode_forcing_slice_is_distinct():
    from just.fuzzing._fuzz_adversarial import case

    descriptors = {
        repr(case(919, i, "dsolve", "ode-large-forcing")["desc"]) for i in range(2000)
    }
    assert len(descriptors) == 2000


def test_rendering_differences_are_not_unresolved_values(tmp_path):
    import json

    from just.fuzzing.report_adversarial import summarize_exact_replays

    backends = {
        side: {"value": ["ok", text], "proof": None}
        for side, text in zip(("native", "dialect", "reference"), ("x", "x", "(x)"))
    }
    rows = [
        {
            "case": {"kind": "expr", "op": op, "desc": ["sym", "x"], "arg": None},
            "backends": backends,
        }
        for op in ("str", "simplify")
    ]
    path = tmp_path / "renderings.jsonl"
    path.write_text("\n".join(map(json.dumps, rows)) + "\n")
    counts = summarize_exact_replays([path])
    assert counts["str"]["rendering"] == 1
    assert counts["str"]["unresolved"] == 0
    assert counts["simplify"]["rendering"] == 0
    assert counts["simplify"]["unresolved"] == 1


def test_document_coverage_separates_provenance_from_dispatch(tmp_path):
    import json

    from just.fuzzing._fuzz_document_seeds import replay_coverage

    docs = tmp_path / "docs" / "known-differences"
    docs.mkdir(parents=True)
    (docs / "seen.md").touch()
    (docs / "missing.md").touch()
    source = "docs/known-differences/seen.md:tests/py/example.json"
    seed = {
        "source": source,
        "kind": "expr",
        "op": "simplify",
        "desc": ["int", 1],
        "arg": None,
    }
    mutation = dict(seed, desc=["int", 2], mutation="literal")
    partial = {
        "native": {"value": ["ok", "1"]},
        "reference": {"value": ["err", "RuntimeError"]},
    }
    complete = {
        key: {"value": ["ok", "2"]} for key in ("native", "reference", "dialect")
    }
    ledger = tmp_path / "ledger.jsonl"
    ledger.write_text(
        "\n".join(
            map(
                json.dumps,
                [
                    seed,
                    {"case": seed, "backends": partial},
                    {"case": mutation, "backends": complete},
                ],
            )
        )
        + "\n"
    )
    assert list(replay_coverage(tmp_path, [ledger])) == [
        ("docs/known-differences/missing.md", 0, 0, 0),
        ("docs/known-differences/seen.md", 2, 1, 1),
    ]


def test_dyadic_eigen_slice_varies_the_trace_and_preserves_the_determinant():
    from just.fuzzing._fuzz_adversarial import case

    diagonal = set()
    for i in range(2000):
        entries = case(929, i, "MatrixBase.eigenvals", "eigen-dyadic-cancellation")[
            "desc"
        ][3]
        a, b, c, d = (int(entries[k][1]) for k in (0, 1, 3, 4))
        assert a == d and a * d - b * c == 1
        diagonal.add(a)
    assert len(diagonal) == 2000


def test_retry_uses_latest_observation_before_filtering_for_disagreements(tmp_path):
    import json

    from just.fuzzing.hunt_adversarial import saved_disagreements

    def row(n, resolved):
        case = {"kind": "expr", "op": "simplify", "arg": None, "desc": ["int", n]}
        return {
            "case": case,
            "backends": {
                b: {
                    "value": ["ok", str(n if resolved or b != "reference" else 10)],
                    "proof": None,
                }
                for b in ("native", "dialect", "reference")
            },
        }

    before, after = tmp_path / "before.jsonl", tmp_path / "after.jsonl"
    before.write_text(
        "\n".join(map(json.dumps, [row(1, False), row(2, True), row(3, False)])) + "\n"
    )
    after.write_text("\n".join(map(json.dumps, [row(1, True), row(2, False)])) + "\n")
    assert [c["desc"] for c in saved_disagreements([before, after])] == [
        ["int", 2],
        ["int", 3],
    ]


def test_near_unit_exponential_slice_varies_base_slope_and_infinite_end():
    import re
    from fractions import Fraction

    from just.fuzzing._fuzz_adversarial import case

    bases, combinations = set(), set()
    for index in range(2000):
        c = case(937, index, "limit", "limit-near-unit-exponential")
        expression, _, point = [arg[2] for arg in c["desc"][3]]
        match = re.fullmatch(
            r"Rational\((\d+),(\d+)\)\*\*\((-?\d+)\*x\+Rational\((-?\d+),(\d+)\)\)",
            expression,
        )
        assert match is not None
        num, den, slope, _, _ = map(int, match.groups())
        base = Fraction(num, den)
        assert 0 < abs(base - 1) < Fraction(1, 10**6)
        bases.add(base)
        combinations.add((base > 1, slope > 0, point))
    assert len(bases) == 2000
    assert len(combinations) == 8


def test_exact_partial_proofs_do_not_erase_value_disagreement(tmp_path):
    import json

    from just.fuzzing.report_adversarial import (
        summarize_exact_replays,
        unresolved_replay_rows,
    )

    row = {
        "case": {
            "kind": "expr",
            "op": "limit",
            "desc": ["sym", "x"],
            "arg": ["0", "+"],
        },
        "backends": {
            side: {
                "value": ["ok", value],
                "proof": {
                    "kind": "proven-by-exact-check",
                    "scope": "one-parameter-fiber",
                },
            }
            for side, value in (("native", "0"), ("dialect", "0"), ("reference", "1"))
        },
    }
    path = tmp_path / "ledger.jsonl"
    path.write_text(json.dumps(row) + "\n", encoding="utf-8")
    assert summarize_exact_replays([path])["limit"]["unresolved"] == 1
    assert list(unresolved_replay_rows([path])) == [row]
