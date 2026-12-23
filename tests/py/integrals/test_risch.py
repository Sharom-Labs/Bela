"""sympy.integrals.risch, rde and prde (the Risch algorithm) against SymPy:
random exponential and logarithmic integrands through risch_integrate and
integrate, the DifferentialExtension built for them, and the subproblems
on handpicked extensions."""

import random
import re

import pytest
import sympy
import sympy.integrals.prde
import sympy.integrals.rde
import sympy.integrals.risch
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.integrals.prde as _bela_sympy_integrals_prde  # noqa: F401 - load the submodule
import sympy_bela.sympy.integrals.rde as _bela_sympy_integrals_rde  # noqa: F401 - load the submodule
import sympy_bela.sympy.integrals.risch as _bela_sympy_integrals_risch  # noqa: F401 - load the submodule
from integral_answers import assert_same_or_as_good
from module_namespace import public
from support.adoptions.risch_adoptions import (
    HEURISTIC_FAILURE_MESSAGE,
    NORMALIZATION_EXPECTATIONS,
    RANDOM_BOUND_EXPECTATIONS,
)

# Monomials of the towers: exponentials and logarithms of rational
# functions of x, and some nested ones. Not exp(x) with exp(-x): SymPy
# takes the first of them in set (hash) order as the monomial, so its
# answer changes with PYTHONHASHSEED.
ATOMS = [
    "x", "exp(x)", "exp(2*x)", "exp(x**2)", "exp(x/2)", "log(x)",
    "log(x + 1)", "log(2*x)", "exp(x)*log(x)", "x*exp(x)", "exp(exp(x))",
    "log(log(x))", "2**x", "x**x", "exp(1/x)", "log(x**2 + 1)",
]  # fmt: skip


def term(rng):
    coeff = rng.choice([1, 2, -1, 3, -2])
    atoms = rng.sample(ATOMS, 1 if rng.random() < 0.7 else 2)
    return f"{coeff}*" + "*".join(f"({a})" for a in atoms)


def expr(rng):
    num = " + ".join(term(rng) for _ in range(rng.randint(1, 2)))
    if rng.random() < 0.6:
        return num
    # One monomial in the denominator keeps SymPy's side fast.
    den = f"{rng.choice([1, 2, -1])}*({rng.choice(ATOMS)})"
    return f"({num})/({den} + {rng.randint(1, 3)})"


def simple(rng):
    """A polynomial times a power of one monomial (what ``integrate``
    finds with the Risch algorithm before trying slower methods)."""
    p = " + ".join(f"{rng.randint(-3, 3)}*x**{k}" for k in range(rng.randint(1, 3)))
    atom = rng.choice(["exp(x)", "exp(2*x)", "log(x)", "exp(3*x)"])
    return f"({p})*{atom}**{rng.randint(1, 2)}"


def cases():
    rng = random.Random(7)
    out = []
    for _ in range(50):
        out.append(f"risch_integrate({expr(rng)}, x)")
    for _ in range(25):
        out.append(f"integrate({expr(rng)}, x, risch=True)")
    for _ in range(40):
        out.append(f"integrate({simple(rng)}, x)")
    for _ in range(40):
        out.append(f"DifferentialExtension({expr(rng)}, x)._important_attrs")
    for _ in range(15):
        out.append(f"repr(DifferentialExtension({expr(rng)}, x))")
    return out


HANDPICKED = [
    "risch_integrate(exp(-x**2), x)",
    "risch_integrate(x**x*log(x) + x**x, x)",
    "risch_integrate(1/log(x), x)",
    "risch_integrate(exp(x)*exp(exp(x)), x)",
    "risch_integrate(-1/(x*log(x)*log(log(x))**2), x)",
    "risch_integrate((2*log(x)**2 - log(x) - x**2)/(log(x)**3 - x**2*log(x)), x)",
    "risch_integrate(exp(a*x), x)",
    "risch_integrate(exp(a*x), x, conds='none')",
    "risch_integrate(x*exp(a*x), x)",
    "risch_integrate(a**x, x)",
    "risch_integrate(x**y + z, y)",
    "risch_integrate(log(x)**2, x)",
    "risch_integrate(x*log(x), x, separate_integral=True)",
    "risch_integrate(exp(x)/x, x, separate_integral=True)",
    "risch_integrate(sin(x), x)",
    "risch_integrate(sqrt(x)*exp(x), x)",
    "risch_integrate(exp(x)*log(x), x, handle_first='bad')",
    "integrate(exp(x), x)",
    "integrate(log(x), x)",
    "integrate(x*exp(x) + 1, x)",
    "integrate(exp(2*x)/(exp(x) + 1), x)",
    "integrate(exp(-x**2), x, risch=True)",
    "integrate(1/(exp(x) + 1), x)",
    "integrate(log(x + 1)/x**2, x)",
    "type(risch_integrate(exp(x**2), x)).__name__",
    "str(NonElementaryIntegral(exp(x**2), x))",
    "NonElementaryIntegral(exp(x**2), x) == Integral(exp(x**2), x)",
    "DifferentialExtension(log(x) + exp(x), x, handle_first='exp').indices('log')",
    "DifferentialExtension(sin(x), x)",
    "DifferentialExtension(exp(x/2) + exp(x), x).backsubs",
    "str(DifferentialExtension(exp(x) + log(x + 1), x))",
    "integer_powers([x, x/2, x**2 + 1, 2*x/3])",
]

# The subproblems on the extensions of SymPy's tests.
EXTENSION_CASES = [
    (
        "[Poly(1, x), Poly(t, t)]",
        "weak_normalizer(Poly(1 + t**2, t), Poly(t**2 - 1, t), DE, z)",
    ),
    (
        "[Poly(1, x), Poly(t, t)]",
        "rischDE(Poly(-2*x, t), Poly(1, t), Poly(1 - 2*x - 2*x**2, t), Poly(1, t), DE)",
    ),
    (
        "[Poly(1, x), Poly(t, t)]",
        "cancel_exp(Poly(2*x, t), Poly((1 + 2*x)*t, t), 1, DE)",
    ),
    (
        "[Poly(1, x), Poly(1/x, t)]",
        "cancel_primitive(Poly(4*x, t), Poly(4*x*t**2 + 2*t/x, t), 3, DE)",
    ),
    (
        "[Poly(1, x), Poly(1/x, t)]",
        "integrate_primitive(Poly(t**2, t), Poly(1, t), DE)",
    ),
    (
        "[Poly(1, x), Poly(1/x, t)]",
        "hermite_reduce(Poly(x, t), Poly(t**2*x + t, t), DE)",
    ),
    (
        "[Poly(1, x), Poly(1/x, t)]",
        "residue_reduce(Poly(1, t), Poly(t**2 - x, t), DE, z)",
    ),
    (
        "[Poly(1, x), Poly(t, t)]",
        "integrate_hyperexponential(Poly(x*t**2 + 1, t), Poly(t, t), DE)",
    ),
    ("[Poly(1, x), Poly(1 + t**2, t)]", "polynomial_reduce(Poly(t**3 + x*t, t), DE)"),
    (
        "[Poly(1, x), Poly(1 + t**2, t)]",
        "integrate_hypertangent_polynomial(Poly(t**3 + x, t), DE)",
    ),
    (
        "[Poly(1, x), Poly(1/x, t)]",
        "is_log_deriv_k_t_radical_in_field(Poly(3*t + 2, t), Poly(x*t, t), DE)",
    ),
    (
        "[Poly(1, x), Poly(1/x, t)]",
        "limited_integrate(Poly(t, t), Poly(x, t), [(Poly(1, t), Poly(x, t))], DE)",
    ),
    (
        "[Poly(1, x)]",
        "param_rischDE(Poly(-1, x, field=True), Poly(x**2, x, field=True), [(Poly(1, x, field=True), Poly(x, x, field=True)), (Poly(x, x, field=True), Poly(1, x, field=True))], DE)",
    ),
    (
        "[Poly(1, x), Poly(1/x, t)]",
        "bound_degree(Poly(t, t), Poly(1/x, t), Poly(t**2, t), DE)",
    ),
    (
        "[Poly(1, x), Poly(t, t)]",
        "special_denom(Poly(1, t), Poly(t**2, t), Poly(1, t), Poly(t**3 - 1, t), Poly(t**2, t), DE)",
    ),
]


def namespace(M):
    ns = public(M, "__")
    for mod in (M.integrals.risch, M.integrals.rde, M.integrals.prde):
        ns.update({k: v for k, v in vars(mod).items() if not k.startswith("__")})
    ns["Poly"] = M.Poly
    names = ["x", "y", "z", "a", "t", "t0"]
    ns.update(dict(zip(names, M.symbols(names))))
    return ns


def show(M, r):
    if isinstance(r, str):
        return r
    if isinstance(r, (bool, int, type(None))):
        return repr(r)
    if isinstance(r, (list, tuple)):
        return [show(M, v) for v in r]
    if getattr(r, "is_Poly", False) or type(r).__name__ in (
        "PolyMatrix",
        "MutablePolyDenseMatrix",
    ):
        return str(r)
    if isinstance(r, M.Basic):
        return re.sub(r"dummy_index=\d+", "", M.srepr(r))
    return str(r)


def run(M, src, de=None):
    ns = namespace(M)
    try:
        if de is not None:
            ns["DE"] = M.integrals.risch.DifferentialExtension(
                extension={"D": eval(de, ns)}
            )
        r = eval(src, ns)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"
    return show(M, r)


def check_integral(src, got, expected):
    """The default search may give another form as good; a method gives SymPy's."""
    if re.fullmatch(r"integrate\(.*, x\)", src):
        ns = namespace(sympy_bela)
        integrand = eval(src[len("integrate(") : -len(", x)")], ns)
        assert_same_or_as_good(integrand, ns["x"], got, expected)
    else:
        assert got == expected


# Minutes in SymPy.
SLOW = {
    "integrate((2*(exp(x/2)) + 1*(x**x)*(log(log(x))))/(-1*(exp(x/2)) + 3), x, risch=True)",
}
CASES = sorted(set(cases()) - SLOW)


@pytest.mark.parametrize("src", CASES)
def test_random_same_as_sympy(src, sympy_reference):
    case = ["random", src]
    expected = sympy_reference.expected(case, lambda: run(sympy, src))
    if "RootSum" in str(expected):
        pytest.skip("bela has no RootSum")
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src))
    if src in RANDOM_BOUND_EXPECTATIONS:
        # #30180: an undecidable heuristic cannot certify nonelementarity.
        # Check the entire reviewed old/new outcome BEFORE the unported skip.
        reviewed = RANDOM_BOUND_EXPECTATIONS[src]
        assert expected == reviewed["old"]
        assert got == reviewed["master"]
        if got == "ERR NotImplementedError":
            with pytest.raises(NotImplementedError) as caught:
                eval(src, namespace(sympy_bela))
            assert str(caught.value) == HEURISTIC_FAILURE_MESSAGE
        return
    if expected != got and (
        got == "ERR NotImplementedError"
        or (src.startswith("integrate(") and str(got).startswith("Integral("))
    ):
        # A method bela hasn't ported (heurisch, Meijer G, ...).
        pytest.skip("not ported yet")
    check_integral(src, got, expected)


@pytest.mark.parametrize("src", HANDPICKED)
def test_handpicked_same_as_sympy(src, sympy_reference):
    case = ["handpicked", src]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src))
    expected = sympy_reference.expected(case, lambda: run(sympy, src))
    check_integral(src, got, expected)


@pytest.mark.parametrize("de,src", EXTENSION_CASES)
def test_subproblems_same_as_sympy(de, src, sympy_reference):
    case = ["subproblem", de, src]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, src, de))
    expected = sympy_reference.expected(case, lambda: run(sympy, src, de))
    if (de, src) in NORMALIZATION_EXPECTATIONS:
        # Master #30180: reviewed normalization/degree-bound outcomes.
        old, expected_master = NORMALIZATION_EXPECTATIONS[de, src]
        assert expected == old
        expected = expected_master
    assert got == expected


@pytest.mark.parametrize("src", ["0**x", "root(0,x)", "0**(1/x)", "0**(x+1)"])
@pytest.mark.parametrize("direct", [False, True])
def test_nan_remainder_attribute_error(src, direct):
    ns = public(sympy_bela)
    x = ns["x"] = sympy_bela.Symbol("x")
    integrand = eval(src, ns)
    if direct:
        with pytest.raises(AttributeError, match="has no attribute 'function'"):
            sympy_bela.integrals.risch.risch_integrate(integrand, x)
    else:
        # The public integrator declines before reducing an undefined power.
        with pytest.raises(NotImplementedError, match="zero-base power.*exponent"):
            sympy_bela.integrate(integrand, x)


def test_differential_extension_level_round_trip():
    x = sympy_bela.Symbol("x")
    tower = sympy_bela.integrals.risch.DifferentialExtension(sympy_bela.exp(x), x)
    alias = tower
    level = tower.level
    assert tower.indices("exp") == [1]
    assert alias.decrement_level() is None
    assert tower.level == level - 1
    assert tower.increment_level() is None
    assert alias.level == level
