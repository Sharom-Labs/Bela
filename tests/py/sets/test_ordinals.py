"""Ordinals against SymPy: construction, arithmetic with ordinals and
integers, comparison, properties and printing."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

ORDINALS = [
    "ord0",
    "w",
    "w + 1",
    "w*2 + 3",
    "Ordinal(OmegaPower(5, 3), OmegaPower(3, 2))",
    "Ordinal(OmegaPower(5, 3), OmegaPower(0, 5))",
    "Ordinal(OmegaPower(1, 3), OmegaPower(0, 5))",
    "Ordinal(OmegaPower(w + 1, 1), OmegaPower(3, 2))",
    "Ordinal(OmegaPower(w, 2), OmegaPower(3, 2))",
    "w**w",
    "w**(w*2)",
    "Ordinal(OmegaPower(1, 1))",
    "Ordinal()",
    "Ordinal(OmegaPower(5, 1))",
]

CASES = [
    *(f"str({o})" for o in ORDINALS),
    *(f"srepr({o})" for o in ORDINALS),
    *(f"latex({o})" for o in ORDINALS),
    *(f"pretty({o})" for o in ORDINALS),
    *(f"({o}).is_successor_ordinal" for o in ORDINALS),
    *(f"({o}).is_limit_ordinal" for o in ORDINALS),
    *(f"({o}).degree" for o in ORDINALS),
    *(f"({o}).terms" for o in ORDINALS),
    *(f"({o}).leading_term" for o in ORDINALS),
    *(f"({o}).trailing_term" for o in ORDINALS),
    *(f"({a}) {op} ({b})" for a in ORDINALS for b in ORDINALS[:9] for op in ["+", "*"]),
    *(
        f"({a}) {op} ({b})"
        for a in ORDINALS
        for b in ORDINALS[:9]
        for op in ["==", "<", ">=", "!="]
    ),
    *(f"{n} {op} ({a})" for a in ORDINALS[:9] for n in ["0", "3"] for op in ["+", "*"]),
    *(
        f"({a}) {op} {n}"
        for a in ORDINALS[:9]
        for n in ["0", "3"]
        for op in ["+", "*", "==", "<"]
    ),
    *(f"w**{e}" for e in ["0", "1", "2", "w", "w + 1", "w*2"]),
    "(w + 1)**2",
    "OmegaPower(5, 3)",
    "OmegaPower(5, 3).exp",
    "OmegaPower(5, 3).mult",
    "OmegaPower(5, 0)",
    "OmegaPower(5, -1)",
    "OmegaPower(5, 1.5)",
    "OmegaPower(w + 1, 1) == None",
    "OmegaPower(w + 1, 1) < 5",
    "OmegaPower(w + 1, 1) < 6.66",
    "OmegaPower(2, 3) == OmegaPower(2, 3)",
    "OmegaPower(2, 3) < OmegaPower(2, 4)",
    "OmegaPower(2, 3) < OmegaPower(3, 1)",
    "OmegaPower(0, 3) == 3",
    "str(OmegaPower(2, 3))",
    "latex(OmegaPower(2, 3))",
    "latex(OmegaPower(1, 1))",
    "latex(OmegaPower(1, 2))",
    "latex(OmegaPower(0, 2))",
    "Ordinal(OmegaPower(3, 2), OmegaPower(5, 3))",
    "Ordinal.convert(0)",
    "Ordinal.convert(4)",
    "Ordinal.convert(-1)",
    "w == None",
    "w < 6.66",
    "w + 6.66",
    "w**6.66",
    "(w + 1)**2",
    "ord0.degree",
    "hash(w) == hash(Ordinal(OmegaPower(1, 1)))",
    "str(Tuple(w, ord0, w + 2))",
]


def run(M, c):
    from importlib import import_module

    om = import_module(f"{M.__name__}.sets.ordinals")
    ns = public(M)
    ns.update(
        Ordinal=om.Ordinal,
        OmegaPower=om.OmegaPower,
        ord0=om.ord0,
        w=om.omega,
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, M.Basic):
        return f"{type(v).__name__}: {M.srepr(v)}"
    return repr(v)


# Reviewed #29474/#29693 CNF literals, not transformations of actual output.
# Retain exact live 1.14 observations and fail closed if they change.
LATEX_ADOPTIONS = {
    "latex(ord0)": ("", "0"),
    "latex(w + 1)": (r"\omega + \omega^{ord0}", r"\omega + 1"),
    "latex(w*2 + 3)": (r"2 \omega + 3 \omega^{ord0}", r"\omega 2 + 3"),
    "latex(Ordinal(OmegaPower(5, 3), OmegaPower(3, 2)))": (
        r"3 \omega^{5} + 2 \omega^{3}",
        r"\omega^{5} 3 + \omega^{3} 2",
    ),
    "latex(Ordinal(OmegaPower(5, 3), OmegaPower(0, 5)))": (
        r"3 \omega^{5} + 5 \omega^{ord0}",
        r"\omega^{5} 3 + 5",
    ),
    "latex(Ordinal(OmegaPower(1, 3), OmegaPower(0, 5)))": (
        r"3 \omega + 5 \omega^{ord0}",
        r"\omega 3 + 5",
    ),
    "latex(Ordinal(OmegaPower(w + 1, 1), OmegaPower(3, 2)))": (
        r"\omega^{w + 1} + 2 \omega^{3}",
        r"\omega^{\omega + 1} + \omega^{3} 2",
    ),
    "latex(Ordinal(OmegaPower(w, 2), OmegaPower(3, 2)))": (
        r"2 \omega^{w} + 2 \omega^{3}",
        r"\omega^{\omega} 2 + \omega^{3} 2",
    ),
    "latex(w**w)": (r"\omega^{w}", r"\omega^{\omega}"),
    "latex(w**(w*2))": (r"\omega^{w*2}", r"\omega^{\omega 2}"),
    "latex(OmegaPower(2, 3))": (r"3 \omega^{2}", r"\omega^{2} 3"),
    "latex(OmegaPower(1, 2))": (r"2 \omega", r"\omega 2"),
    "latex(OmegaPower(0, 2))": (r"2 \omega^{ord0}", "2"),
}


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = run(sympy, src)
    if src in LATEX_ADOPTIONS:
        old, corrected = LATEX_ADOPTIONS[src]
        assert expected == repr(old)
        expected = repr(corrected)
    assert run(sympy_bela, src) == expected
