"""bela builds exactly SymPy's expressions: same structure, same argument order."""

import ast
import hashlib
import json
import random
import re
from pathlib import Path

import sympy_bela as _extensions
import sympy_bela._interop
import sympy_bela.sympy as s
import pytest
from case_batches import case_batches, run_cases
from sympy_exact import COMPLEX_FUNCS, FUNCS, build, native_raw, program

# Reviewed PR #30590 outcomes, including the documented rejection of master's
# imaginary-acoth zero regression. Keep the generated inputs and all structural,
# printing and srepr checks. Never calculate expected values with bela.
_ADOPTED_ROWS = json.loads(
    (Path(__file__).parent / "data/acot_master_programs.json").read_text()
)
ADOPTED = {ast.literal_eval(row["program"]): row for row in _ADOPTED_ROWS}
assert len(ADOPTED) == len(_ADOPTED_ROWS) == 5


def undummy(text):
    # Dummy indexes come from each library's hash of its own objects.
    return re.sub(r"dummy_index=-?\d+", "", text)


def _sympy_forms(theirs):
    import sympy
    from sympy_exact import raw

    # SymPy results that use features bela doesn't have yet.
    if theirs.has(sympy.AccumBounds):
        return None
    return {
        "raw": raw(theirs),
        "str": str(theirs),
        "srepr": undummy(sympy.srepr(theirs)),
    }


# One stored reference per generated family, read once per worker.
_FAMILIES = {}


def family(stored_reference_store, request, seed, n, **kw):
    key = repr((seed, n, sorted(kw.items())))
    if key not in _FAMILIES:
        progs = cases(seed, n, **kw)

        def reference():
            import sympy

            return [
                None if prog in ADOPTED else _sympy_forms(build(prog, sympy))
                for prog in progs
            ]

        _FAMILIES[key] = stored_reference_store.expected(
            "[{raw, str, srepr} of build(prog, sympy), or None"
            " (AccumBounds or reviewed adoption), for prog in cases(seed, n, **kw)]",
            {
                "seed": seed,
                "n": n,
                "kw": kw,
                "programs": hashlib.sha256(repr(progs).encode()).hexdigest(),
            },
            reference,
            test=request.node.nodeid,
        )
    return _FAMILIES[key]


def cases(seed, n, **kw):
    rng = random.Random(seed)
    return [program(rng, 4, **kw) for _ in range(n)]


def check(prog, expected):
    row = ADOPTED.get(prog)
    if row is None and expected is None:
        pytest.skip("needs AccumulationBounds")
    built = build(prog, s)
    if row:
        # A frozen srepr alone sorts Add/Mul arguments and cannot recover
        # their stored order. Pin the complete source structure separately;
        # the full srepr below also checks symbol assumptions and constants.
        expected = {
            "raw": row["structure"],
            "str": row["str"],
            "srepr": undummy(row["adopted"]),
        }
    assert native_raw(built) == expected["raw"]
    assert str(built) == expected["str"]
    assert undummy(s.srepr(built)) == expected["srepr"]


def family_test(seed, n, **kw):
    """A test of every program in ``cases(seed, n, **kw)``."""

    @pytest.mark.parametrize("batch", case_batches(enumerate(cases(seed, n, **kw))))
    def test(batch, stored_reference_store, request):
        expected = family(stored_reference_store, request, seed, n, **kw)
        run_cases(
            batch,
            lambda row: check(row[1], expected[row[0]]),
            case_id=lambda row: f"prog{row[0]}",
        )

    return test


def test_rejected_imaginary_acoth_rewrite_preserves_zero_value():
    # SymPy 1.14 gives -I*pi/2 here (data/acot_master_programs.json "legacy").
    row = _ADOPTED_ROWS[-1]
    assert "reject imaginary-acoth" in row["reason"]
    prog = ast.literal_eval(row["program"])
    adopted = build(prog, s)
    x, y, z = s.symbols("x y z")
    assert adopted.subs({x: 1, y: 0, z: 0}) == s.I * s.pi / 2


test_exact = family_test(6, 400)
test_exact_with_constants = family_test(7, 200, constants=True)
test_exact_complex_parts = family_test(8, 200, funcs=FUNCS + COMPLEX_FUNCS)
test_exact_expand = family_test(9, 200, expand=True)
test_exact_assumptions = family_test(10, 300, assumptions=True)
test_exact_diff = family_test(11, 300, diff=True, undefined=True)
test_exact_subs = family_test(13, 300, subs=True)
test_exact_subs_assumptions = family_test(
    14, 150, subs=True, assumptions=True, diff=True
)
test_exact_diff_assumptions = family_test(12, 150, diff=True, assumptions=True)


@pytest.mark.parametrize(
    ("assumptions", "fact", "expected"),
    [
        ({"positive": True}, "is_nonnegative", True),
        ({"positive": True}, "is_zero", False),
        ({"integer": True}, "is_rational", True),
        ({"integer": True}, "is_positive", None),
        ({"even": True}, "is_odd", False),
        ({"prime": True}, "is_positive", True),
        ({}, "is_real", None),
        ({}, "is_commutative", True),
    ],
)
def test_symbol_facts(assumptions, fact, expected):
    assert getattr(s.Symbol("t", **assumptions), fact) is expected


def test_assumptions_are_part_of_identity():
    assert s.Symbol("x", positive=True) != s.Symbol("x")
    assert s.Symbol("x", positive=True) == s.Symbol("x", positive=True, real=True)
    with pytest.raises(ValueError):
        s.Symbol("x", positive=True, negative=True)
    p = s.Symbol("p", positive=True)
    assert (
        _extensions._interop.from_sympy_package(_extensions._interop.to_sympy_package(p))
        == p
    )


@pytest.mark.parametrize(
    "src",
    [
        "2*(x + y)",
        "2*y*(x + y)",
        "-(x - y)",
        "sqrt(12)",
        "sqrt(-8)",
        "(-8)**Rational(1, 3)",
        "sqrt(8*I)",
        "(1 - I)**-1",
        "(3 + 4*I)**Rational(3, 2)",
        "sin(-x + y)",
        "cos(pi/8)",
        "sin(7*pi/5)",
        "tan(pi/12)",
        "acos(Rational(1, 2))",
        "atan(sqrt(3))",
        "log(1 + I)",
        "log(-2)",
        "exp(x + log(y))",
        "Abs(x*(1 - y))",
        "Abs(1/(2*x))",
        "zoo*(x + 1)",
        "x**y*x**(2*y)",
        "2**x*3**x",
        "sqrt(2)*sqrt(6)",
        "2**Rational(1, 3)*6**Rational(1, 4)",
        "re(exp(x + I*y))",
        "im((x + I)**2)",
        "arg(x**3 - x/4)",
        "arg(1 + I)",
        "Abs(exp(x))",
        "conjugate(x + I*y)",
        "sign(-2*x)",
        "expand((x + y)**3*(x - 1))",
        "expand(log(2*x))",
        "expand(exp(x + y))",
        "expand((2*x)**y)",
        "factor_terms(x/2 + y/3)",
        "factor_terms(exp(2*x) + 3*exp(x))",
        "tan(z - pi/2)",
        "atan(cot(Rational(1, 4)))",
        "acosh(I*oo)",
        "exp(-oo*I)",
        "oo/0",
        "sqrt(-1.5)",
    ],
)
def test_known_forms(src, stored_sympy_reference):
    def namespace(lib):
        return {**vars(lib), **{k: lib.Symbol(k) for k in ("x", "y", "z")}}

    def reference():
        import sympy

        return _sympy_forms(eval(src, namespace(sympy)))

    expected = stored_sympy_reference(
        "{raw, str, srepr} of eval(src) in SymPy's namespace with symbols x, y, z",
        {"src": src},
        reference,
    )
    ours = eval(src, namespace(s))
    assert native_raw(ours) == expected["raw"]
    assert undummy(s.srepr(ours)) == expected["srepr"]
