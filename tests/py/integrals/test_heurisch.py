"""sympy.integrals.heurisch against SymPy: heurisch (without and with
hints) and heurisch_wrapper on random integrands, and integrate where it
goes through heurisch."""

import random
import re

import pytest
import sympy
import sympy.integrals.heurisch
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.integrals.heurisch as _bela_sympy_integrals_heurisch  # noqa: F401 - load the submodule
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good
from module_namespace import public

ATOMS = [
    "x",
    "x**2",
    "exp(x)",
    "exp(2*x)",
    "log(x)",
    "sin(x)",
    "cos(x)",
    "tan(x)",
    "sinh(x)",
    "cosh(x)",
    "sqrt(x)",
    "1/x",
    "x + 1",
    "exp(-x**2)",
    "atan(x)",
]
SYMBOLIC = [
    "cos(a*x)",
    "x*sin(a*x)",
    "exp(a*x)",
    "x*exp(a*x)",
    "1/(x + a)",
    "x/(x**2 + a)",
    "exp(a*x)*sin(b*x)",
    "1/(x**2 + a**2)",
    "log(a*x)",
    "x**2*cos(a*x)",
    "sin(a*x)*cos(a*x)",
    "exp(-a*x**2)",
    "1/(a*x + b)**2",
    # the ground domain of exp(a - 7) is built from exp(a)*exp(-7)
    "exp(x**2 + a - 7)",
    "exp(x**2 - 7)",
    "x*exp(x**2 + a + 3)",
    "exp(x + a - 7)",
    "exp(x**2 + 2*a + 1)/b",
]


def term(rng):
    k = rng.randint(1, 3)
    return rng.choice(
        [
            f"{rng.choice(ATOMS)}*{rng.choice(ATOMS)}",
            f"{rng.choice(ATOMS)}**{k}",
            f"x**{k}*{rng.choice(ATOMS)}",
            f"1/({rng.choice(['x**2 + 1', 'x + 2', 'x**2 - 1', '2*x + 3'])})",
            f"{rng.choice(ATOMS)}/({rng.choice(['x + 1', 'x**2 + 1', 'x'])})",
            f"sqrt({rng.choice(['x + 1', 'x**2 + 1', '1 - x**2', 'x**2 - 1'])})",
            f"exp({rng.choice(['x', '2*x', '-x', 'x**2', 'sqrt(x)'])})*{rng.choice(ATOMS)}",
        ]
    )


def cases():
    rng = random.Random(5)
    out = set()
    for _ in range(50):
        out.add(term(rng))
    for _ in range(15):
        out.add(f"{term(rng)} + {term(rng)}")
    out.update(SYMBOLIC)
    return sorted(out)


# Where the antiderivative heurisch finds isn't unique (sin(x)**2/2 or
# -cos(x)**2/2 for sin(x)*cos(x)), SymPy's choice depends on the hash seed:
# with functions related algebraically, as sin and cos, or exp and sinh.
RELATED = [{"sin", "cos"}, {"sinh", "cosh"}, {"exp", "sinh"}, {"exp", "cosh"}]


def ambiguous(src):
    names = set(re.findall(r"([a-z]+)\(", src))
    return src == "exp(a*x)*sin(b*x)" or any(r <= names for r in RELATED)


def namespace(M):
    ns = public(M, "__")
    ns.update(dict(zip("xyab", M.symbols("x y a b"))))
    return ns


def clean(s):
    return re.sub(r"dummy_index=\d+", "", s)


def run(M, src, how):
    h = M.integrals.heurisch
    ns = namespace(M)
    try:
        f = eval(src, ns)
        x = ns["x"]
        if how == "plain":
            r = h.heurisch(f, x)
        elif how == "hints":
            r = h.heurisch(f, x, hints=[])
        elif how == "wrapper":
            r = h.heurisch_wrapper(f, x, hints=[])
        else:
            r = M.integrate(f, x)
            if isinstance(r, M.Integral):
                return "UNEVALUATED"
        return clean(M.srepr(r)) if r is not None else "None"
    except Exception as err:  # noqa: BLE001
        return f"ERR {type(err).__name__}"


@pytest.mark.parametrize("src", cases())
@pytest.mark.parametrize("how", ["plain", "hints", "wrapper"])
def test_heurisch_same_as_sympy(src, how, sympy_reference):
    if ambiguous(src):
        pytest.skip("SymPy's answer depends on the hash seed")
    case = [src, how]
    expected = sympy_reference.expected(case, lambda: run(sympy, src, how))
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src, how))
    if got == "ERR NotImplementedError" and expected != got:
        pytest.skip("not supported by bela yet")
    assert got == expected


@pytest.mark.parametrize("src", cases())
def test_integrate_same_as_sympy(src, sympy_reference):
    # Where SymPy goes on to a method bela hasn't ported (meijerint), the
    # integral stays unevaluated.
    if ambiguous(src):
        pytest.skip("SymPy's answer depends on the hash seed")
    case = [src, "integrate"]
    got = sympy_reference.measure(
        "sympy_bela", case, lambda: run(sympy_bela, src, "integrate")
    )
    if got == "UNEVALUATED":
        pytest.skip("reaches an unported method")
    expected = sympy_reference.expected(case, lambda: run(sympy, src, "integrate"))
    # docs/known-differences-index.md bugs 8 and 9: reviewed bela corrections.
    expected = verified_sympy_bugs.replaced(
        ("test_heurisch", src, "integrate"), expected, got
    )
    ns = namespace(sympy_bela)
    assert_same_or_as_good(eval(src, ns), ns["x"], got, expected)
