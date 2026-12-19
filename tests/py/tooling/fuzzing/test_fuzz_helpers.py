"""The differential fuzzer's pure helpers (just/fuzzing/fuzz.py): generation,
construction source, minimization, classification and test emission."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy
from module_namespace import public

from just.fuzzing._fuzz_allow import normalize
from just.fuzzing._fuzz_gen import KINDS, build, case, source, symbols_used
from just.fuzzing._fuzz_report import classify, regression_test, signature
from just.fuzzing._fuzz_shrink import cost, nodes, replace, shrink, shrink_case


def test_cases_are_deterministic_and_independent():
    assert case(3, 17) == case(3, 17)
    assert [case(5, i) for i in range(50)] == [case(5, i) for i in range(50)]
    assert len({repr(case(5, i)) for i in range(50)}) > 40
    assert case(3, 17) != case(4, 17)


def test_continuous_batch_arguments_replace_seed_and_output():
    from just.fuzzing import fuzz

    argv = ["--continuous", "--continuous-pause", "3", "--seed", "4", "--count", "7"]
    output = Path("target/fuzz/continuous-9.json")
    assert fuzz._continuous_batch_argv(argv, 9, output) == [
        "--seed",
        "9",
        "--count",
        "7",
        "--out",
        str(output),
    ]


def test_ops_restriction():
    for i in range(40):
        assert case(1, i, ["diff", "det"])["op"] in ("diff", "det")


def _sympy_namespace(desc, kind="expr"):
    import importlib

    from just.fuzzing._fuzz_gen import SYMBOLS
    from just.fuzzing._fuzz_mods import SQ_INDICES, SUBMODULES, sq_symbols

    ns = public(sympy)
    # The newer modules' kinds build with names from their submodules.
    for path in SUBMODULES.get(kind, []):
        ns.update(public(importlib.import_module("sympy." + path)))
    for name in symbols_used(desc):
        ns[name] = sympy.Symbol(name, **SYMBOLS[name])
    for name in sq_symbols(desc):
        kw = {SQ_INDICES[name]: True} if SQ_INDICES[name] else {}
        ns[name] = sympy.Symbol(name, **kw)
    ns["x"] = ns.get("x", sympy.Symbol("x"))
    return ns


def _from_source(c):
    """The object ``source`` describes (a beam's source is statements)."""
    ns = _sympy_namespace(c["desc"], c["kind"])
    if c["kind"] == "beam":
        exec(source(c["desc"]), ns)  # noqa: S102 - the source is ours
        return ns["E"]
    return eval(source(c["desc"]), ns)


@pytest.mark.parametrize(
    ("seed", "count", "newer"), [(2, 80, False), (9, 400, True)], ids=["kinds", "newer"]
)
def test_source_builds_the_same_object(seed, count, newer):
    from just.fuzzing._fuzz_mods import GENERATORS

    kinds = list(GENERATORS) if newer else [k for _, k in KINDS if k != "table"]
    checked = []
    for i in range(count):
        c = case(seed, i, kinds=kinds)
        try:
            want = sympy.srepr(build(c["desc"], sympy))
        except Exception:  # noqa: BLE001, S112 - invalid cases raise in both
            continue
        assert sympy.srepr(_from_source(c)) == want, c
        checked.append(c["kind"])
    if newer:
        assert set(checked) == set(kinds)
    else:
        assert len(checked) > 50


def test_shrink_finds_the_minimal_failing_subtree():
    big = ["add", ["mul", ["int", 7], ["fn", "sin", ["pow", ["sym", "y"], ["rat", 1, 3]]]],
           ["fn", "cos", ["sym", "z"]]]  # fmt: skip

    def fails(d):
        return any(n[0] == "fn" and n[1] == "sin" for _, n in nodes(d))

    small, tries = shrink(big, fails)
    assert small == ["fn", "sin", ["int", 0]]
    assert 0 < tries < 100
    assert cost(small) < cost(big)


def test_shrink_respects_budget_and_matrix_paths():
    m = [
        "matrix",
        2,
        2,
        [["int", 5], ["sym", "y"], ["int", 0], ["fn", "exp", ["sym", "x"]]],
    ]
    paths = [p for p, _ in nodes(m)]
    assert (3, 3) in paths and (3, 3, 2) in paths
    assert replace(m, (3, 1), ["int", 1])[3][1] == ["int", 1]
    assert m[3][1] == ["sym", "y"]  # replace copies
    same, tries = shrink(m, lambda d: False, max_tries=3)
    assert (same, tries) == (m, 3)
    assert shrink(m, lambda d: True)[0] == ["int", 0]


def test_shrink_case_shrinks_the_subs_value():
    c = {"desc": ["sym", "x"], "kind": "expr", "op": "subs",
         "arg": [["sym", "x"], ["add", ["int", 7], ["const", "pi"]]]}  # fmt: skip

    def fails(c2):
        return any(n == ["const", "pi"] for _, n in nodes(c2["arg"][1]))

    small, _ = shrink_case(c, fails)
    assert small["arg"] == [["sym", "x"], ["const", "pi"]]


def test_classify_severities():
    ok = ["ok", "Integer(1)"]
    assert classify(ok, ok) is None
    assert classify(["timeout"], ok) is None
    assert classify(ok, ["crash", -11, ""]) == "crash"
    assert classify(ok, ["err", "PanicException"]) == "crash"
    assert classify(ok, ["ok", "Integer(2)"]) == "wrong-result"
    assert classify(["err", "TypeError"], ["err", "ValueError"]) == "wrong-exception"
    assert classify(["err", "TypeError"], ok) == "wrong-exception"
    assert classify(ok, ["err", "TypeError"]) == "bela-error"
    assert classify(ok, ["timeout"]) == "timeout"


def test_signature_and_allowlist():
    c = {
        "desc": ["fn", "sin", ["sym", "x"]],
        "op": "expand",
        "kind": "expr",
        "arg": None,
    }
    sig = signature(c, ["ok", "Add(x)"], ["ok", "Mul(x)"])
    assert sig == "wrong-result|expand|Add vs Mul|fn:sin"
    assert normalize("Dummy('x', dummy_index=-123)") == "Dummy('x', dummy_index=N)"


def test_regression_test_is_valid_python():
    c = {"desc": ["fn", "sin", ["sym", "p"]], "op": "subs", "kind": "expr",
         "arg": [["sym", "p"], ["int", 2]]}  # fmt: skip
    src = regression_test(c, ["ok", "sin(2)"], ["err", "TypeError"], "fuzz_demo")
    ns = {"sympy": sympy, "sympy_bela": sympy}
    exec(compile(src, "<fuzz>", "exec"), ns)  # noqa: S102
    ns["test_fuzz_demo"]()  # SymPy against itself passes
