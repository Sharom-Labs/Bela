"""Independent real shadow checker audit; no changes to compatibility guards."""

import runpy
from pathlib import Path

import pytest
import sympy as s

T = runpy.run_path(
    str(Path(__file__).resolve().parents[3] / "just/checks/real_primitive.py")
)
check = T["check"]
parse = T["parse"]
inputs = T["input_expression"]
LogAbs = T["LogAbs"]
x = s.Symbol("x", real=True)


def data(source):
    return inputs(parse(source), x)


@pytest.mark.parametrize(
    ("name", "source", "good", "bad"),
    [
        ("wrong-factor", "Power[x,2]", x**3 / 3, 2 * x**3 / 3),
        ("wrong-sign", "Power[x,-2]", -1 / x, 1 / x),
        ("dropped-term", "Plus[x,1]", x**2 / 2 + x, x**2 / 2),
        ("flipped-log-sign", "Power[x,-1]", LogAbs(x), -LogAbs(x)),
        ("principal-log-narrows", "Power[x,-1]", LogAbs(x), s.log(x)),
        ("complex-log-branch", "Power[x,-1]", LogAbs(x), LogAbs(x) + s.I * s.pi),
        ("flipped-atan", "Power[Plus[1,Power[x,2]],-1]", s.atan(x), s.atan(-x)),
        (
            "atan-reciprocal-hole",
            "Power[Plus[1,Power[x,2]],-1]",
            s.atan(x),
            -s.atan(1 / x),
        ),
        (
            "wrong-radical",
            "Sqrt[x]",
            2 * x ** s.Rational(3, 2) / 3,
            -2 * x ** s.Rational(3, 2) / 3,
        ),
        ("off-domain-pole", "x", x**2 / 2, x**2 / 2 + s.Pow(x, -1, evaluate=False)),
        ("introduced-parameter", "x", x**2 / 2, x**2 / 2 + s.Symbol("z", real=True)),
        ("unevaluated-carrier", "x", x**2 / 2, s.Integral(x, x)),
    ],
    ids=lambda v: v if isinstance(v, str) else None,
)
def test_mutants(name, source, good, bad):
    f, domain = data(source)
    assert check(f, x, good, domain).level == "proved", name
    assert check(f, x, bad, domain).level == "refused", name


def test_radical_quotient_is_not_only_structural_identity():
    f, domain = data("Power[Plus[1,Power[x,2]],Times[-1,Power[2,-1]]]")
    # d/dx x/r = 1/r - x²/r³; r² = 1+x². Use a different target
    # to require quotient reduction rather than identical derivative trees.
    f = f**3
    verdict = check(f, x, x / s.sqrt(1 + x**2), domain)
    assert verdict.level == "proved"
    assert "radical quotient" in verdict.reason


def test_arb_requires_exhaustive_exact_zero_not_overlap():
    f, domain = data("x")
    zero = s.sin(0, evaluate=False)
    assert (
        check(f, x, s.Add(x**2 / 2, x * zero, evaluate=False), domain).level
        == "checked"
    )
    # equals() knows this familiar identity, but the independent enclosures
    # have width. Point agreement / interval overlap cannot admit it.
    uncertain = s.sin(s.pi, evaluate=False)
    assert (
        check(f, x, s.Add(x**2 / 2, x * uncertain, evaluate=False), domain).level
        == "refused"
    )


@pytest.mark.parametrize(
    "source",
    [
        "Times[Plus[Times[3,x],Times[9,Power[2,-1]]],Sqrt[Plus[x,1]],Sqrt[Plus[x,2]]]",
        "Times[Power[x,2],Sqrt[Plus[x,1]]]",
        "Power[Plus[1,Times[2,x],Power[x,2]],-1]",
        "Power[Plus[2,Times[2,x],Power[x,2]],-1]",
    ],
)
def test_product_producers_independent_proof_and_mutations(source):
    f, domain = data(source)
    candidate = T["produce"](f, x)
    assert check(f, x, candidate, domain).level == "proved"
    assert check(f, x, -candidate, domain).level == "refused"
    assert check(f, x, 2 * candidate, domain).level == "refused"
    new_pole = s.Pow(x - 7, -1, evaluate=False)
    assert (
        check(f, x, s.Add(candidate, new_pole, evaluate=False), domain).level
        == "refused"
    )


def test_symbolic_partial_fractions_do_not_assume_generic_parameters():
    f, domain = data("Times[x,Power[Plus[a,Times[b,x]],-1]]")
    candidate = T["produce"](f, x)
    assert (
        check(f, x, candidate, domain).reason
        == "branch/domain: candidate narrows original chart"
    )


def test_log_absolute_value_in_strict_carrier_does_not_allow_raw_positive_log():
    f, domain = data("Power[Plus[x,1],-1]")
    reader = T["read_strict"]
    assert (
        check(f, x, reader("log(Abs(Add(Symbol('x'), Integer(1))))"), domain).level
        == "proved"
    )
    assert (
        check(f, x, reader("log(Add(Symbol('x'), Integer(1)))"), domain).level
        == "refused"
    )
