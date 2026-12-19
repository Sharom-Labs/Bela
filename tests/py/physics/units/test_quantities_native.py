"""Atomic quantity shape, calculus and presentation versus SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def run(M, code):
    qmod = importlib.import_module(M.__name__ + ".physics.units.quantities")
    D = importlib.import_module(M.__name__ + ".physics.units.dimensions").Dimension
    Q, PC = qmod.Quantity, qmod.PhysicalConstant
    q = Q("length_unit", "u")
    x = M.Symbol("x")
    try:
        value = eval(code, {"M": M, "Q": Q, "PC": PC, "D": D, "q": q, "x": x})
    except (TypeError, ValueError, AttributeError) as error:
        return type(error).__name__, str(error)

    def normalize(v):
        if isinstance(v, (set, frozenset)):
            return type(v).__name__, sorted(normalize(i) for i in v)
        if isinstance(v, (tuple, list)):
            return type(v).__name__, tuple(normalize(i) for i in v)
        if not hasattr(v, "args"):
            return type(v).__name__, repr(v)
        return (
            M.srepr(v),
            str(v),
            repr(v),
            M.sstr(v, abbrev=True),
            M.latex(v),
            M.pretty(v),
            type(v).__name__,
        )

    return normalize(value)


@pytest.mark.parametrize(
    "code",
    [
        "(q*x).args",
        "q",
        "Q('pi')",
        'PC("constant","c")',
        "Q('alpha')",
        "Q('degree')",
        "Q(x)",
        "Q(1)",
        "Q(M.Integer(1))",
        'Q("x",M.Symbol("mu"))',
        'Q("x", latex_repr="X",pretty_unicode_repr="Y",pretty_ascii_repr="Z",mathml_presentation_repr="W")',
        'Q("x",latex_repr="")',
        "(q.name,q.abbrev,q.args,q.func(*q.args))",
        "(q.is_number,q.is_positive,q.is_real,q.is_nonzero,q.is_Atom,q.is_commutative,q.kind)",
        '(q.is_prefixed,Q("p",is_prefixed=True).is_prefixed,Q("p2").is_prefixed)',
        "(q.free_symbols,(q*x).free_symbols)",
        '(q.is_constant(),Q("x").is_constant(x))',
        "q+q",
        "q*x",
        "q/q",
        "M.Abs(q)",
        "M.diff(q,x)",
        "M.diff(q,q)",
        "M.diff(q**2,q)",
        'M.diff(Q("x"),x)',
        'Q("x").subs(x,M.Symbol("y"))',
        'Q("x").subs(x,Q("new"))',
        'Q("x").xreplace({x:M.Symbol("y")})',
        '(Q("x",latex_repr="X")==Q("x"),hash(Q("x",latex_repr="X"))==hash(Q("x")))',
        'D("length")*q',
        'D("length")*(q*x)',
        'PC("c").is_physical_constant',
    ],
)
def test_quantity_matches_sympy(code):
    assert run(sympy_bela, code) == run(sympy, code)
