"""The differential fuzzer's table-driven case source (just/fuzzing/_fuzz_table.py,
just/fuzzing/_fuzz_table_run.py): generation, the JSON codec, mutation,
minimization and dispatch through both libraries' public API."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json
import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from just.fuzzing import _fuzz_table as t
from just.fuzzing._fuzz_gen import case
from just.fuzzing._fuzz_report import classify, module, regression_test
from just.fuzzing._fuzz_shrink import cost
from just.fuzzing._fuzz_table_run import outcome


def test_table_cases_are_deterministic_and_json():
    a = [case(11, i) for i in range(200)]
    assert a == [case(11, i) for i in range(200)]
    table = [c for c in a if c["kind"] in ("table", "table-c")]
    # The table gets real weight, the core kinds keep theirs.
    assert 60 < len(table) < 140
    assert sum(c["kind"] == "expr" for c in a) > 30
    for c in table:
        assert json.loads(json.dumps(c)) == c
        op, _args, _kwargs = t.decode_case(c["desc"])
        assert c["op"].removeprefix("@").removeprefix("C:") == op


def test_table_case_independent_of_its_neighbours():
    ops = t.fuzzable()
    one = t.case(random.Random("s:5"), ops)
    assert one == t.case(random.Random("s:5"), ops)
    assert len({json.dumps(t.case(random.Random(i), ops)) for i in range(50)}) > 45


def test_filters():
    ops = ["MatrixBase.det", "limit"]
    for i in range(30):
        c = case(4, i, [], table_ops=ops)
        assert c["op"] in ("@MatrixBase.det", "@limit", "@C:MatrixBase.det", "@C:limit")
    # Only hand-written operations: no table cases.
    assert all(case(4, i, ["diff"])["op"] == "diff" for i in range(30))
    assert t.select(["MatrixBase.r*"]) and all(
        o.startswith("MatrixBase.r") for o in t.select(["MatrixBase.r*"])
    )
    homes = {"Body.x": "sympy.physics.mechanics.body.Body.x", "f": "sympy.ntheory.f"}
    assert t.module_of("Body.x", homes) == "physics.mechanics"
    assert t.module_of("f", homes) == "ntheory"


def _kinds(v):
    if isinstance(v, (list, tuple)):
        return [type(v).__name__, *map(_kinds, v)]
    if isinstance(v, dict):
        return {k: _kinds(x) for k, x in v.items()}
    return type(v).__name__


def test_codec_round_trips_every_catalog_case():
    for op in t.fuzzable():
        for i, (args, kwargs) in enumerate(t.catalog()[op]):
            ea, ek = t.encode_case(op, i)
            _, da, dk = t.decode_case(["table", op, i, ea, ek])
            # Same values of the same argument kinds (E vs T vs RG, ...).
            assert t.py_repr(da) == t.py_repr(args), op
            assert t.py_repr(dk) == t.py_repr(kwargs), op
            assert _kinds(da) == _kinds(args), op


def test_mutation_keeps_sources_parseable():
    import ast

    rng = random.Random(1)
    texts = [
        "sin(x)/x",
        "((1, 2), (3, 4))",
        "x**2 + 2*x*y - Rational(1, 3)",
        "(2, 3, 5)",
    ]
    changed = 0
    for _ in range(300):
        src = rng.choice(texts)
        out = t.mutate_source(rng, src)
        ast.parse(out, mode="eval")
        changed += out != src
    assert changed > 200
    # Nested sources (names may be labels) only vary numbers.
    for _ in range(50):
        out = t.mutate_source(rng, "CoordSys3D('C')", names_ok=False)
        assert out in ("CoordSys3D('C')", 'CoordSys3D("C")')


def test_numeric_only_integer_mutation_never_resamples_its_only_literal():
    import ast

    original = ast.dump(ast.parse("x + 1", mode="eval"))
    for seed in range(100):
        mutated = t.mutate_source(random.Random(seed), "x + 1", names_ok=False)
        assert ast.dump(ast.parse(mutated, mode="eval")) != original


def test_excluded_operations():
    assert t.excluded("randprime") == "unseeded randomness"
    assert t.excluded("random_poly") is None  # seeded by the catalog runner
    assert t.excluded("is_random") is None
    assert t.excluded("init_printing")
    assert "randprime" not in t.fuzzable()


def test_shrink_reverts_unneeded_edits_and_simplifies():
    op = "limit"
    idx = 0
    args, kwargs = t.encode_case(op, idx)
    mutated = list(args)
    mutated[0] = ["$s", "str", "sin(cos(x) + 7*y)/x"]
    mutated[2] = 5
    c = {"desc": ["table", op, idx, mutated, kwargs], "kind": "table", "op": "@limit"}

    def fails(cand):  # "fails" while the first argument mentions y
        return "y" in cand["desc"][3][0][2]

    small, tries = t.shrink_case(c, fails)
    assert small["desc"][3][2] == args[2]  # the unneeded edit is reverted
    assert small["desc"][3][0][2] == "y"
    assert cost(small["desc"]) < cost(c["desc"])
    assert tries > 0


def test_known_and_reporting():
    assert classify(["known", "docs/known-differences.md"], ["ok", "x"]) is None
    c = case(11, next(i for i in range(200) if case(11, i)["kind"] == "table"))
    src = regression_test(c, ["ok", "a"], ["ok", "b"], "t0")
    compile(src, "<test>", "exec")
    assert module(c, ["ok", "a"], ["ok", "b"])


def _kind(r):
    return "err:" + r[0] if isinstance(r, tuple) else "ok"


def _sample_ops(n):
    ops = t.fuzzable()
    return random.Random(0).sample(ops, n)


@pytest.mark.parametrize("op", _sample_ops(120))
def test_every_sampled_operation_dispatches_like_the_catalog_runner(op):
    """The fuzzer's call of an unmutated catalog case reaches the same
    public operation as the catalog runner (same outcome kind in SymPy)."""
    import just.capi.gen_capi_native_tests as g

    ea, ek = t.encode_case(op, 0)
    c = {"desc": ["table", op, 0, ea, ek], "kind": "table", "op": "@" + op, "arg": None}
    ref = outcome(c, sympy)
    got = outcome(c, sympy_bela)
    assert ref[0] in ("ok", "err", "known") and got[0] in ("ok", "err")
    if ref[0] != "known":
        want = g.call(sympy, op, *t.decode_case(c["desc"])[1:])
        assert _kind(want) == ("ok" if ref[0] == "ok" else "err:" + ref[1])


@pytest.mark.parametrize("op", _sample_ops(25))
def test_c_adapter_path_runs(op):
    ea, ek = t.encode_case(op, 0)
    c = {
        "desc": ["table", op, 0, ea, ek],
        "kind": "table-c",
        "op": "@C:" + op,
        "arg": None,
    }
    assert outcome(c, sympy) == ["ok", "agree"]
    assert outcome(c, sympy_bela)[0] == "ok"
