"""Do not destroy integer-order polynomial extensions with gamma quotients."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from support.references.factorial_gamma_reference import (
    reference_factorial_gamma_domain,
)
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_run import _clear

DATA = json.loads(
    (Path(__file__).parent / "data/factorial_nonfinite_gamma.json").read_text()
)
CASES = DATA["cases"]


@pytest.mark.parametrize("name", CASES)
def test_whole_original_and_actual_minimum(name):
    row = CASES[name]
    actual = outcome(row["case"], R)
    _clear(S)
    old = outcome(row["case"], S)
    assert old == row["old"] == ["ok", "Integer(1)"]
    assert row["before_native"] == ["ok", "nan"]
    assert actual == row["expected"]
    assert tuple(actual) == corrected(("factorial.nonfinite-gamma", name), old)
    with reference_factorial_gamma_domain() as hits:
        assert outcome(row["case"], S) == actual
        assert hits
    assert outcome(row["case"], S) == old


@pytest.mark.parametrize("name", CASES)
def test_held_constructor_is_not_changed_or_retargeted(name):
    row = CASES[name]
    case = dict(row["case"], op="srepr")
    assert outcome(case, S) == outcome(case, R) == row["construction"]


@pytest.mark.parametrize("name", CASES)
@pytest.mark.parametrize("p", [1, 4, 9])
def test_valid_positive_integer_order_specializations_are_still_poles(name, p):
    for lib in (S, R):
        expr = build(CASES[name]["case"]["desc"], lib)
        point = {
            symbol: lib.Integer(
                p if str(symbol) == "p" else -2 if str(symbol) == "n" else 1
            )
            for symbol in expr.free_symbols
        }
        assert lib.srepr(expr.subs(point, simultaneous=True)) == "zoo"
        if lib is S:
            with reference_factorial_gamma_domain():
                result = lib.simplify(expr)
        else:
            result = lib.simplify(expr)
        assert lib.srepr(result.subs(point, simultaneous=True)) == "zoo"
    # A monic degree m polynomial has a pole at complex infinity:
    # |z|>2m implies each |z +/- j|>=|z|/2 for 0<=j<m.
    # This is a definition/meromorphic-extension proof, NOT an Arb point
    # sample at infinity; scalar numeric self-checks correctly skip it.


@pytest.mark.parametrize("shape", ["rf", "ff"])
@pytest.mark.parametrize("operation", ["simplify", "combsimp", "gammasimp", "gamma"])
@pytest.mark.parametrize("nested", [False, True])
def test_shared_shapes_preserve_the_nonfinite_domain(shape, operation, nested):
    results = []
    for lib in (R, S):
        k = lib.Symbol("k")
        expr = getattr(lib, shape)(lib.zoo, k)
        if nested:
            expr = expr + lib.gamma(k)
        if lib is S:
            _clear(S)
            with reference_factorial_gamma_domain() as hits:
                value = (
                    expr.rewrite(lib.gamma)
                    if operation == "gamma"
                    else getattr(lib, operation)(expr)
                )
                assert hits
        else:
            value = (
                expr.rewrite(lib.gamma)
                if operation == "gamma"
                else getattr(lib, operation)(expr)
            )
        assert lib.srepr(value) == lib.srepr(expr)
        assert value.free_symbols == expr.free_symbols
        results.append(lib.srepr(value))
    assert results[0] == results[1]


@pytest.mark.parametrize("shape", ["rf", "ff"])
@pytest.mark.parametrize("degree", [1, 2, 3, 4])
def test_polynomial_definition_and_complex_infinity_extension(shape, degree):
    for lib in (S, R):
        z = lib.Symbol("z")
        polynomial = lib.Poly(getattr(lib, shape)(z, degree), z)
        assert polynomial.degree() == degree and polynomial.LC() == 1
        assert getattr(lib, shape)(lib.zoo, degree) == lib.zoo


@pytest.mark.parametrize("shape", ["rf", "ff"])
@pytest.mark.parametrize("base", [-3, 2, 5])
def test_finite_gamma_routes_and_safety_scope_do_not_change(shape, base):
    outcomes = []
    for lib in (R, S):
        k = lib.Symbol("k", integer=True, positive=True)
        expr = getattr(lib, shape)(lib.Integer(base), k)
        if lib is S:
            _clear(S)
            before = S.srepr(S.combsimp(expr))
            with reference_factorial_gamma_domain() as hits:
                value = S.combsimp(expr)
                assert not hits
            assert S.srepr(value) == before
        else:
            value = lib.combsimp(expr)
        outcomes.append(lib.srepr(value))
    assert outcomes[0] == outcomes[1]
