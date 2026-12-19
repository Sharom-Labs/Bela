"""Domains against SymPy: conversions between domains, from and to
expressions, unification and the associated rings and fields (the reprs
of the results, or the exception's type)."""

import itertools

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

DOMAINS = [
    "ZZ",
    "QQ",
    "ZZ_I",
    "QQ_I",
    "FF(7)",
    "GF(5)",
    "RR",
    "CC",
    "EX",
    "EXRAW",
    "QQ.algebraic_field(sqrt(2))",
    "QQ.algebraic_field(sqrt(2), sqrt(3))",
    "QQ.algebraic_field(I)",
]

EXPRS = [
    "0",
    "1",
    "-3",
    "Rational(5, 7)",
    "2 + 3*I",
    "Rational(1, 2) - I/3",
    "sqrt(2)",
    "1 + sqrt(2)/3",
    "sqrt(3)",
    "Float(1.5)",
    "x",
]


def _run(mod, code):
    ns = {
        name: getattr(mod, name)
        for name in ("sqrt", "I", "Rational", "Float", "Symbol", "S")
    }
    ns.update(
        {
            name: getattr(mod, name)
            for name in ("ZZ", "QQ", "ZZ_I", "QQ_I", "RR", "CC", "EX")
        }
    )
    ns["EXRAW"] = mod.polys.domains.EXRAW
    ns["FF"] = mod.polys.domains.FF
    ns["GF"] = mod.polys.domains.GF
    ns["x"] = mod.Symbol("x")
    try:
        return repr(eval(code, ns))
    except Exception as e:  # noqa: BLE001 - the error is part of the result
        return type(e).__name__


def _check(code):
    assert _run(sympy_bela, code) == _run(sympy, code), code


@pytest.mark.parametrize(("k", "e"), list(itertools.product(DOMAINS, EXPRS)))
def test_from_sympy(k, e):
    _check(f"({k}).from_sympy(S({e}))")
    _check(f"({k}).to_sympy(({k}).from_sympy(S({e})))")


@pytest.mark.parametrize(("k0", "k1"), list(itertools.product(DOMAINS, DOMAINS)))
def test_convert_from(k0, k1):
    for e in ("1", "Rational(-2, 3)", "sqrt(2)", "I"):
        _check(f"({k1}).convert_from(({k0}).from_sympy(S({e})), {k0})")
        _check(f"({k1}).convert(({k0}).from_sympy(S({e})))")


@pytest.mark.parametrize(("k0", "k1"), list(itertools.product(DOMAINS, DOMAINS)))
def test_unify(k0, k1):
    _check(f"({k0}).unify({k1})")


@pytest.mark.parametrize("k", DOMAINS)
def test_structure(k):
    for attr in (
        "get_field()",
        "get_ring()",
        "characteristic()",
        "is_Field",
        "is_Ring",
        "is_Exact",
        "is_Numerical",
        "has_assoc_Ring",
        "has_assoc_Field",
        "is_PID",
        "zero",
        "one",
    ):
        _check(f"({k}).{attr}")


@pytest.mark.parametrize("k", DOMAINS)
def test_arithmetic(k):
    a, b = f"({k}).from_sympy(Rational(3, 1))", f"({k}).from_sympy(Rational(2, 1))"
    for op in ("gcd", "lcm", "quo", "rem", "div", "exquo"):
        _check(f"({k}).{op}({a}, {b})")
    for op in ("sqrt", "exsqrt", "is_square", "is_positive", "is_negative"):
        _check(f"({k}).{op}({a})")
    _check(f"({k}).pow({a}, 3)")
