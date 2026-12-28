"""Reviewed master PRs #28562 and #30569, not 1.14's missing-cdir error.

The 20 drift cases use isolated 1.14 outcomes with those two PRs and the
previously adopted #28148 applied. Their interaction still exposes the
existing LazyExceptionMessage AttributeError in one oscillatory case, which
is returned as an unevaluated Limit here. Successful Min/Max limits also have independent branch oracles.
Five regular local Min/Max series now have independently proved values,
beyond pinned master's signature-only correction. Genuine pole/unsupported
cases and unrelated omitted-cdir method signatures remain unchanged, except
where a divergent real oscillation is returned as an unevaluated Limit.
"""

import importlib
import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as S
from module_namespace import public
from support.adoptions.gruntz_adoptions import ACCUMBOUNDS_NSERIES

CASES = json.loads((Path(__file__).parent / "data/gruntz_adoptions.json").read_text())


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_original_drift_case(row):
    importlib.import_module("sympy_bela.sympy.core.cache").clear_cache()
    ns = public(S)
    ns["x"] = S.Symbol("x")
    try:
        result = eval(row["source"], ns)
        outcome = ["ok", S.srepr(result)]
    except Exception as error:  # noqa: BLE001 - compare exact corrected errors
        outcome = ["err", type(error).__name__, str(error)]
    # Exact local identities; retain the immutable original source/outcome.
    local_values = {
        "fb16bfae21ba104da": "1 + 4*(x-1) + 2*(x-1)**2",
        "f39e006170fc02593": "x + O(x**3)",
        "fe7309be736ccd125": "1 - x**2/2 + O(x**3)",
        "f4acdbb74d2d2d56a": "x + O(x**3)",
        "f7a26d1c1da5b8124": "x - x**3/3 + O(x**4)",
    }
    expected = row["expected"]
    if row["id"] in local_values:
        assert expected[:2] == ["err", "NotImplementedError"]
        expected = ["ok", S.srepr(eval(local_values[row["id"]], ns))]
    if row["id"] == "fce79a50fe0afa83f":
        # Keep the original post-cdir error on record. No limit exists:
        # x**sin(x) grows like x or decays like 1/x along different sequences.
        assert expected == ["err", "NotImplementedError", ACCUMBOUNDS_NSERIES]
        x = ns["x"]
        expected = ["ok", S.srepr(S.Limit(x**S.sin(x), x, S.oo))]
    if row["id"] == "f1894d0540de325a4":
        # An error inside the computation isn't an answer about the limit.
        assert expected[:2] == ["err", "AttributeError"]
        x = ns["x"]
        expected = ["ok", S.srepr(S.Limit((x**S.cos(x))**(S.E*x), x, -S.oo))]
    assert outcome == expected


@pytest.mark.parametrize(
    ("source", "point", "expected"),
    [
        ("Min(x, x**2)", "0", "0"),
        ("Max(x, sin(x))", "0", "0"),
        ("Min(exp(x), exp(2*x))", "oo", "oo"),
        ("Max(1/x, 1/x**2)", "oo", "0"),
        ("log(x)", "oo", "oo"),
        ("exp(x)", "oo", "oo"),
        ("x**2", "oo", "oo"),
    ],
)
@pytest.mark.parametrize("direction", ["+", "-"])
def test_upstream_analytic_limits(source, point, expected, direction):
    ns = public(S)
    ns["x"] = S.Symbol("x", real=True)
    result = S.limit(eval(source, ns), ns["x"], eval(point, ns), dir=direction)
    assert S.srepr(result) == S.srepr(S.sympify(eval(expected, ns)))


@pytest.mark.parametrize(
    ("source", "expected"),
    [
        ("Min(x, x**2)", "oo"),
        ("Max(1/x, 1/x**2)", "0"),
        ("Max(x, x**2)/x**2", "1"),
        ("Min(exp(x), exp(2*x))/exp(x)", "1"),
    ],
)
def test_direct_limitinf_uses_the_mrv_minmax_rewrite(source, expected):
    ns = public(S)
    ns["x"] = S.Symbol("x", positive=True)
    limitinf = importlib.import_module("sympy_bela.sympy.series.gruntz").limitinf
    result = limitinf(eval(source, ns), ns["x"])
    assert S.srepr(result) == S.srepr(S.sympify(eval(expected, ns)))


def test_gruntz_only_pre_rewrites_minmax_not_unrelated_abs_rules():
    x = S.Symbol("x")
    a = S.Symbol("a", real=True)
    result = S.limit(S.Min(x, 1) + S.sign(a), x, S.oo)
    assert S.srepr(result) == S.srepr(1 + S.sign(a))


def test_shrunk_minmax_entry_rewrite_limit_has_an_independent_branch_oracle():
    # Actual legacy-fuzzer shrink: the surrounding -1 reaches Gruntz rather
    # than the direct Min/Max limit shortcut. PR #30569 rewrites at entry too.
    x = sympy.Symbol("x")
    q = sympy.Symbol("q", rational=True)
    with pytest.raises(NotImplementedError):
        sympy.limit(sympy.Max(x, q) - 1, x, 0, dir="-")
    native_x = S.Symbol("x")
    native_q = S.Symbol("q", rational=True)
    result = S.limit(S.Max(native_x, native_q) - 1, native_x, 0, dir="-")
    reviewed = native_q * S.sign(native_q) / 2 + native_q / 2 - 1
    assert S.srepr(result) == S.srepr(reviewed)
    # Max is continuous on real arguments: the limit is Max(0,q)-1.
    # Positive, negative and zero exhaust all rational q, not sampled points.
    actual = sympy.sympify(S.srepr(result))
    t = sympy.Symbol("branch_t", positive=True)
    assert sympy.simplify(actual.subs(q, t) - (t - 1)) == 0
    assert sympy.simplify(actual.subs(q, -t) + 1) == 0
    assert actual.subs(q, 0) == -1


@pytest.mark.parametrize("direction", ["+", "-", "+-"])
def test_minmax_entry_limit_preserves_both_real_branches(direction):
    x = S.Symbol("x")
    q = S.Symbol("q", rational=True)
    result = S.limit(S.Max(x, q) - 1, x, 0, dir=direction)
    expected_q = sympy.Symbol("q", rational=True)
    actual = sympy.sympify(S.srepr(result))
    assert sympy.simplify(actual - (expected_q + sympy.Abs(expected_q)) / 2 + 1) == 0


def test_original_oscillatory_limit_stays_unevaluated():
    x = S.Symbol("x")
    # Along successive cosine extrema the values tend to opposite infinities.
    pending = S.Limit(S.log(x) * S.cos(x), x, S.oo, dir="-")
    assert pending.doit() == pending
