"""#30562: compose sinc series in the requested expansion variable."""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import load_adoptions
from module_namespace import public

SINC_ADOPTIONS = load_adoptions("sinc_fuzz_adoptions.json")


@pytest.mark.parametrize("key", SINC_ADOPTIONS)
def test_original_core_constant_argument_series_literals(key):
    item = SINC_ADOPTIONS[key]
    setup, call = key.split(" ;; ")
    for module in (sympy, sympy_bela):
        ns = public(module)
        ns.update(x=module.Symbol("x"), y=module.Symbol("y"))
        try:
            ns["E"] = eval(setup, ns)
            actual = module.srepr(eval(call, ns))
        except Exception as error:  # noqa: BLE001 - retain the old exception
            actual = f"ERR {type(error).__name__}"
        assert actual == item["old" if module is sympy else "expected"]
        assert module.srepr(eval(item["expression"], ns)) == item["expected"]
    x, y = sympy.symbols("x y")
    # Independent branch certificate: neither constant ratio depends on x.
    assert sympy.diff(sympy.sin(y) / y, x) == 0
    assert sympy.sin(sympy.I) / sympy.I == sympy.sinh(1)


def test_composite_sinc_exact_master_series():
    x = sympy_bela.Symbol("x")
    assert sympy_bela.sinc(x**2).series(x, 0, 6) == (1 - x**4 / 6 + sympy_bela.O(x**6, x))
    assert sympy_bela.sinc(2 * x).series(x, 0, 6) == (
        1 - 2 * x**2 / 3 + 2 * x**4 / 15 + sympy_bela.O(x**6, x)
    )
    assert sympy_bela.sinc(sympy_bela.sin(x)).series(x, 0, 6) == (
        1 - x**2 / 6 + sympy_bela.Rational(23, 360) * x**4 + sympy_bela.O(x**6, x)
    )


def test_sinc_expansion_uses_requested_symbol_not_argument_symbol():
    x, y = sympy_bela.symbols("x y")
    assert sympy_bela.sinc(y).series(x, 0, 3) == sympy_bela.sinc(y)
    assert sympy_bela.sinc(y)._eval_nseries(x, 3, None) == sympy_bela.sinc(y)
    # The selected branch is constant in x; y is still allowed to be zero.
    piece = sympy_bela.Piecewise((sympy_bela.sinc(y), x > 0), (x, True))
    jet = piece.nseries(x, 0, 3)
    assert jet == piece
    assert jet.subs(y, 0).subs(x, 1) == 1


def test_finite_argument_limit_preserves_rational_parameter_branch():
    # Pinned master regresses here after #30562: principal q**(2/3)
    # need not equal Abs(q)**(2/3) for a negative rational parameter.
    x = sympy_bela.Symbol("x")
    q = sympy_bela.Symbol("q", rational=True)
    value = sympy_bela.limit(sympy_bela.sinc(x + (q**2) ** sympy_bela.Rational(1, 3)), x, 0)
    assert value == sympy_bela.sin(sympy_bela.Abs(q) ** sympy_bela.Rational(2, 3)) / sympy_bela.Abs(
        q
    ) ** sympy_bela.Rational(2, 3)
    assert value.subs(q, -1) == sympy_bela.sin(1)
    assert value.subs(q, -8) == sympy_bela.sin(4) / 4
    assert sympy_bela.limit(sympy_bela.sinc(x), x, 0) == 1
    # At a known zero away from the origin, don't introduce a false
    # constant-zero leading term. Leave the existing 1.14 fallback intact;
    # #30562 changes series composition, not that separate method contract.
    ref_x = sympy.Symbol("x")
    assert sympy_bela.srepr(sympy_bela.sinc(sympy_bela.pi + x).as_leading_term(x)) == sympy.srepr(
        sympy.sinc(sympy.pi + ref_x).as_leading_term(ref_x)
    )


def _arguments():
    rng = random.Random(30562)
    return [
        [rng.randrange(-3, 4) for _ in range(rng.randrange(1, 4))]
        + [rng.choice([-2, -1, 1, 2])]
        for _ in range(20)
    ]


@pytest.mark.parametrize("coeffs", _arguments())
def test_sinc_composition_against_independent_ratio_series(coeffs):
    # Analytic sin(g)/g expansion in 1.14 does not have sinc's overwritten-
    # variable bug. Compare entire exact series, not numerical samples.
    results = []
    for s in (sympy, sympy_bela):
        x = s.Symbol("x")
        g = sum(c * x**i for i, c in enumerate(coeffs))
        value = ((s.sin(g) / g) if s is sympy else s.sinc(g)).series(x, 0, 6)
        results.append(s.srepr(value))
    assert results[0] == results[1]
