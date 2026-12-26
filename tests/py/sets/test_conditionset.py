"""``ConditionSet`` over tuples of symbols, matrix symbols and function
applications against SymPy: construction, nesting, membership,
``as_relational``, substitution and ``as_dummy``."""

import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display

CASES = [
    "ConditionSet((x, y), x < y, S.Integers**2)",
    "ConditionSet((x,), x < 1)",
    "ConditionSet((x,), x < 1).base_set",
    "ConditionSet((x, y), x <= y, S.Reals**2).bound_symbols",
    "ConditionSet((x, y), x <= y, S.Reals**2).free_symbols",
    "ConditionSet((x, y), x <= y + z, S.Reals**2).free_symbols",
    "ConditionSet((x, y), x <= y, S.Reals**2).as_dummy()",
    "ConditionSet((y, x), y <= x, S.Reals**2).as_dummy()",
    "ConditionSet((x, y), {x + 1, x + y}, S.Reals**2)",
    "ConditionSet(x, {x + 1}, S.Reals)",
    "ConditionSet((x, x), x < 0)",
    "ConditionSet((x, (y, x)), x < 0)",
    "ConditionSet((x, y + 1), x < 0)",
    "ConditionSet(x + 1, x < 1, S.Integers)",
    "ConditionSet((x, y), x < y, FiniteSet((1, 2), (2, 1), (z, 3)))",
    "ConditionSet((x, y), x < y, ConditionSet((x, y), y < 3, S.Integers**2))",
    "ConditionSet((z, w), z < w, ConditionSet((x, y), y < 3, S.Integers**2))",
    "ConditionSet((x, y), x < 1, ConditionSet((z, w), z < x, S.Integers**2))",
    "ConditionSet((x, y), x < y, ConditionSet(z, z < 3, S.Integers))",
    "ConditionSet(f(x), f(x) < 1, ConditionSet(y, y < 3, S.Integers))",
    "(0, 1) in ConditionSet((x, y), x + y < 3, S.Integers**2)",
    "ConditionSet((x, y), x + y > 1, S.Integers**2).contains(1)",
    "ConditionSet((x, y), x + y > 1, S.Integers**2).contains((2, 1))",
    "ConditionSet((x, y), x + y > 1, S.Integers**2).contains((0, 1))",
    "ConditionSet((x, y), x + y > 1, S.Integers**2).contains((z, 1))",
    "ConditionSet((w, (x, y)), w + x + y > 1, S.Integers*S.Integers**2).contains((1, (3, 4)))",
    "ConditionSet((w, (x, y)), w + x + y > 1, S.Integers*S.Integers**2).contains(((1, 2), 3))",
    "ConditionSet(x, x > 1, S.Integers).contains((1, 2))",
    "ConditionSet(f(x), f(x) > 1, S.Reals).contains(2)",
    "ConditionSet((x, y), x > 1, S.Integers**2).as_relational((x, y))",
    "ConditionSet((x, y), x > 1, S.Integers**2).as_relational((z, w))",
    "ConditionSet((x, y), x > 1, S.Integers**2).as_relational(z)",
    "ConditionSet((x, y), x > 1, S.Integers**2).as_relational((z,))",
    "ConditionSet(x, x > 1, S.Integers).as_relational(x)",
    "ConditionSet((x, y), x < z, S.Reals**2).subs(x, 1)",
    "ConditionSet((x, y), x < z, S.Reals**2).xreplace({x: w})",
    (
        "ConditionSet((x, y), x < y, S.Reals**2).dummy_eq("
        "ConditionSet((z, w), z < w, S.Reals**2))"
    ),
    (
        "ConditionSet((x, y), x < y, S.Reals**2).dummy_eq("
        "ConditionSet((x, y), x < y, S.Complexes**2))"
    ),
    "ConditionSet(X, Eq(X*Matrix([[1, 1], [1, 1]]), X))",
    "ConditionSet(X, Eq(X*Matrix([[1, 1], [1, 1]]), X)).contains(Matrix([[0, 0], [0, 0]])).doit()",
    "ConditionSet(X, Eq(X*Matrix([[1, 1], [1, 1]]), X)).contains(Matrix([[1, 2], [3, 4]])).doit()",
    "ConditionSet((x, y), x < y, S.Integers**2).kind",
    "str(ConditionSet((x, y), x < y, S.Integers**2))",
]


def run(M, c):
    ns = public(M)
    x, y, z, w = M.symbols("x y z w")
    ns.update(S=M.S, x=x, y=y, z=z, w=w, f=M.Function("f"), X=M.MatrixSymbol("X", 2, 2))
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, M.Basic):
        return M.srepr(v)
    return repr(v) if not isinstance(v, (set, frozenset)) else sorted(map(str, v))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert_relational_display(run(sympy_bela, src), run(sympy, src))


# Intentional dialect difference: docs/known-differences/substitution-captures-bound-variables.md
# (SymPy returns the set unchanged).
def test_subs_replaces_a_free_symbol_by_a_number():
    actual = run(sympy_bela, "ConditionSet((x, y), x < z, S.Reals**2).subs(z, 1)")
    assert actual == run(sympy_bela, "ConditionSet((x, y), x < 1, S.Reals**2)")


@pytest.mark.parametrize(
    "src",
    [
        "ConditionSet((x, y), {x + 1, x + y}, S.Reals**2)",
        "S.EmptySet.is_EmptySet",
        "FiniteSet(1).is_EmptySet",
        "ProductSet(FiniteSet(s) for s in range(2))",
    ],
)
def test_deprecations_warn(src):
    for M in (sympy, sympy_bela):
        ns = public(M)
        ns.update(S=M.S, x=M.Symbol("x"), y=M.Symbol("y"))
        with pytest.warns(DeprecationWarning) as record:
            eval(src, ns)
        assert len(record) == 1


def test_false_condition_does_not_specialize_irrelevant_base():
    s = sympy_bela
    x, a = s.symbols("x a")
    condition = s.ConditionSet(x, a >= 0, s.Interval(-s.sqrt(a), s.sqrt(a)))
    assert condition.subs(a, -1) == s.S.EmptySet
    assert condition.subs(a, 4) == s.Interval(-2, 2)
