"""The number-theory classes of sympy.functions.combinatorial.numbers
(totient, mobius, primepi, divisor_sigma, ... now built-in engine
functions) against live SymPy: value, printed forms, assumptions or the
error."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

ASSUMED = {
    "p": {"prime": True},
    "k": {"integer": True, "positive": True},
    "m": {"integer": True},
    "q": {"odd": True, "prime": True},
    "r": {"integer": True, "negative": True},
    "s": {"integer": True, "nonnegative": True},
    "w": {"integer": True, "zero": False, "nonnegative": True},
}
FACTS = (
    "integer",
    "positive",
    "nonnegative",
    "negative",
    "prime",
    "zero",
    "odd",
    "even",
    "finite",
)

_ONE = ["totient", "reduced_totient", "mobius", "primenu", "primeomega"]
_ONE_ARGS = [
    "1",
    "7",
    "25",
    "360",
    "2**61 - 1",
    "p",
    "k",
    "m",
    "x",
    "0",
    "-3",
    "1/2",
    "2.5",
    "r",
    "I",
    "p**2",
    "3*k",
]
CASES = [f"{f}({a})" for f in _ONE for a in _ONE_ARGS]
CASES += [
    f"mobius({a})"
    for a in ["p**3", "p*q", "2*p", "p**k", "2**k", "30**w", "6*k**2", "35"]
]
CASES += [
    f"primepi({a})"
    for a in [
        "1",
        "25",
        "10**6",
        "-5",
        "x",
        "k",
        "oo",
        "-oo",
        "I",
        "100.7",
        "21/2",
        "5*pi",
        "sqrt(200)",
        "p",
    ]
]
CASES += [
    f"{f}({a}, {b})"
    for f in ["divisor_sigma", "udivisor_sigma"]
    for a in ["12", "p", "k", "1"]
    for b in ["0", "2", "k", "w", "x", "-1", "1/2", "r"]
]
CASES += [
    f"{f}({a})" for f in ["divisor_sigma", "udivisor_sigma"] for a in ["28", "p", "-2"]
]
CASES += [
    f"{f}{a}"
    for f in ["legendre_symbol", "jacobi_symbol", "kronecker_symbol"]
    for a in [
        "(2, 7)",
        "(14, 7)",
        "(1, p)",
        "(x, 7)",
        "(2, 9)",
        "(2, 15)",
        "(1/2, 7)",
        "(2, q)",
        "(q, q)",
        "(m, 1)",
        "(3, -8)",
        "(2, 0)",
    ]
]
CASES += [
    "totient({2: 3, 3: 1})",
    "reduced_totient({2: 4, 5: 2})",
    "totient(x).diff(x)",
    "totient(p).subs(p, 7)",
    "totient(k)*2 + mobius(k)",
    "divisor_sigma(k, 2).func",
]


def namespace(mod):
    ns = {name: getattr(mod, name) for name in dir(mod) if not name.startswith("_")}
    ns.update({k: mod.Symbol(k, **f) for k, f in ASSUMED.items()})
    ns["x"] = mod.Symbol("x")
    return ns


def outcome(mod, source):
    try:
        v = eval(source, namespace(mod))
    except Exception as e:  # noqa: BLE001
        return "error", type(e).__name__, str(e)
    if isinstance(v, type):
        return "class", v.__name__
    return (
        mod.srepr(v),
        str(v),
        mod.latex(v),
        tuple(getattr(v, f"is_{f}") for f in FACTS),
    )


@pytest.mark.parametrize("source", CASES)
def test_live(source):
    assert outcome(sympy_bela, source) == outcome(sympy, source)


def test_engine_function_classes():
    x = sympy_bela.Symbol("x")
    for name in ("totient", "mobius", "primepi", "kronecker_symbol"):
        cls = getattr(sympy_bela, name)
        e = cls(x, 3) if name == "kronecker_symbol" else cls(x)
        assert e.func is cls
        assert isinstance(e, cls)
