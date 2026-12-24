"""Over RR/CC a sparse polynomial's terms are visited in SymPy's dict
insertion order, and powers use SymPy's square/multinomial algorithms, so
coefficient sums round bit for bit as in SymPy (and a pseudo-remainder's
leading term cancels, or fails to, the same way)."""

import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import is_antiderivative, plain_integral
from module_namespace import public
from reference_outcome import expected_outcome
from regular_rational_adoptions import regular_rational_expected

COEFFS = [0.1, 0.3, 1.7, 2.2, -0.7, 1e-3, 3.3, 1 / 3]


def ring_products(module, seed, terms, ground):
    rings = __import__(module.__name__ + ".polys.rings", fromlist=["ring"])
    domains = __import__(module.__name__ + ".polys.domains", fromlist=["RR"])
    dom = domains.RR if ground == "RR" else domains.CC
    R, x, y, z = rings.ring("x,y,z", dom)
    rng = random.Random(seed)

    def rp():
        p = R.zero
        for _ in range(rng.randint(2, terms)):
            c = rng.choice(COEFFS)
            if ground == "CC":
                c = complex(c, rng.choice(COEFFS))
            m = R.one
            for g in (x, y, z):
                m = m * g ** rng.randint(0, 2)
            p = p + dom(c) * m
        return p

    out = []
    for _ in range(4):
        p, q = rp(), rp()
        for value in (p * q, (p + q) ** 2, (p - q) ** 3, (p + q) ** 4, p * q * p):
            # Every coefficient exactly.
            out.append(sorted((tuple(k), repr(v)) for k, v in value.items()))
    return out


@pytest.mark.parametrize("ground", ["RR", "CC"])
@pytest.mark.parametrize("terms", [4, 7])
@pytest.mark.parametrize("seed", range(4))
def test_ring_arithmetic_rounds_as_sympy(seed, terms, ground, sympy_reference):
    case = ("ring_products", seed, terms, ground)
    expected = sympy_reference.expected_value(
        case, lambda: ring_products(sympy, seed, terms, ground)
    )
    assert ring_products(sympy_bela, seed, terms, ground) == expected


def names(module):
    ns = public(module)
    for name, kw in [
        ("x", {}),
        ("y", {}),
        ("z", {}),
        ("k", {"integer": True}),
        ("n", {"negative": True}),
        ("r", {"real": True}),
    ]:
        ns[name] = module.Symbol(name, **kw)
    return ns


def outcome(module, source):
    try:
        return module.srepr(eval(source, names(module)))
    except Exception as error:  # noqa: BLE001 - compare the error
        return f"ERR {type(error).__name__}"


@pytest.mark.parametrize(
    "source",
    [
        # risch's splitfactor gcd: the PRS over RR(y, z) reduces in SymPy's
        # product order (sorted order fails to cancel the leading term).
        "integrate(x/(Rational(-1, 2)*((Float('1e-20') + z)*log(x))*((z + y) + (Rational(1, 3)*y))), x)",
        "integrate(x/((Float('0.1') + z)*log(x)*(z + y)), x)",
        "integrate(x/((Float('1e-20') + z)*log(x)*(z + 4*y/3)), x)",
        "integrate(x**2/((Float('0.5') + y)*log(x)*(y + z)), x)",
        "integrate(1/((Float('1e-20') + z)*log(x)*(z + y)*x), x)",
        # ratint over RR(k): the Sturm sequence's PRS.
        "integrate(((-oo)/(x + k + x))*rf((x*x*Float('0.5')), -1)*acsc((Rational(1, 3) + 6 + n)), x)",
        "integrate(1/((2*x + k)*(x**2*Float('0.5') + 1)), x)",
        "integrate(1/((2*x + k)*(x**2*Float('0.5') - 1)), x)",
        "integrate(1/((x + k)*(x**2*Float('0.25') + 1)), x)",
    ],
)
def test_float_integrals_match_sympy(source, sympy_reference):
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    expected = regular_rational_expected(("inexact_term_order", source), expected)
    actual = outcome(sympy_bela, source)
    if expected == "ERR PolynomialDivisionFailed" and actual != expected:
        # Solved, with exact numbers for the Floats.
        f, x = plain_integral(source, names(sympy_bela))
        # An infinite factor of the integrand is one of the answer.
        f = f.xreplace({-sympy_bela.oo: -sympy_bela.S.One})
        assert is_antiderivative(f, x, sympy_bela.integrate(f, x))
    else:
        assert actual == expected


@pytest.mark.parametrize(
    "source",
    [
        "Poly(x**2 - sqrt(2), x, domain=QQ.algebraic_field(sqrt(2))).count_roots()",
        "Poly(x**2 - sqrt(2), x, domain=EX).count_roots()",
        "Poly(x**2 - 2, x, domain=QQ_I).count_roots()",
        "Poly(x**2 - E, x).count_roots()",
        "Poly(x**2 - pi + 3, x).count_roots()",
        "Poly(x**2 - y, x).count_roots()",
        "Poly(x**2 - Float('0.5')*k, x, domain='RR(k)').count_roots()",
        "Poly(x**2 - Float('0.5'), x).count_roots()",
        "Poly(x**2 - I, x, domain=QQ.algebraic_field(I)).count_roots()",
    ],
)
def test_count_roots_domains(source, sympy_reference):
    """count_roots counts sign variations only over the domains SymPy does."""
    expected = expected_outcome(sympy_reference, source, lambda: outcome(sympy, source))
    assert outcome(sympy_bela, source) == expected
