"""Cartesian operators and states (``physics.quantum.cartesian``),
``operatorset`` and the continuous-basis parts of ``represent`` match
SymPy: values, printed forms and errors."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _m(m, name):
    return importlib.import_module(f"{m.__name__}.physics.quantum.{name}")


def _forms(m, e):
    if not isinstance(e, m.Basic):
        return repr(e) if not isinstance(e, (set, frozenset)) else sorted(map(str, e))
    return (
        type(e).__name__,
        str(e),
        m.srepr(e),
        m.latex(e),
        m.pretty(e, use_unicode=True),
    )


CASES = {
    "spaces": lambda m, c, q, o, r: (c.X.hilbert_space, c.Px.hilbert_space),
    "commutator": lambda m, c, q, o, r: q.Commutator(c.X, c.Px).doit(),
    "apply": lambda m, c, q, o, r: q.qapply(
        c.X * c.XKet(m.Symbol("x"))
        + c.Px * c.PxKet()
        + c.X * c.Y * c.Z * c.PositionKet3D()
    ),
    "inner": lambda m, c, q, o, r: (
        (q.Dagger(c.XKet(m.Symbol("y"))) * c.XKet()).doit(),
        (c.PxBra() * c.XKet()).doit(),
        (c.XBra() * c.PxKet()).doit(),
        (q.Dagger(c.PositionKet3D(1, 2, 3)) * c.PositionKet3D()).doit(),
    ),
    "represent_states": lambda m, c, q, o, r: (
        r.represent(c.XKet()),
        r.represent(c.XBra()),
        r.represent(c.PxKet(m.Symbol("k"))),
        r.represent(c.XBra("y") * c.XKet()),
        r.represent(c.XKet() * c.XBra()),
        r.represent(c.XOp() * c.XKet()),
    ),
    "represent_ops": lambda m, c, q, o, r: (
        r.represent(c.XOp(), basis=c.PxOp),
        r.represent(c.PxOp(), basis=c.XKet()),
        r.represent(c.XOp() * c.PxKet(), basis=c.PxKet),
        r.represent(c.XBra("y") * c.PxOp() * c.XKet(), basis=c.XKet),
    ),
    "helpers": lambda m, c, q, o, r: (
        r.rep_innerproduct(c.XKet()),
        r.rep_innerproduct(c.PxBra()),
        r.rep_expectation(c.XOp()),
        r.enumerate_states(c.XKet("foo"), [1, 3]),
        r.enumerate_states(c.XBra("foo"), 2, 2),
        r.get_basis(c.XOp()),
    ),
    "operatorset": lambda m, c, q, o, r: (
        o.operators_to_state(c.XOp),
        o.operators_to_state(c.XOp("Q")),
        o.operators_to_state(q.Operator),
        o.operators_to_state({_m(m, "spin").J2Op, _m(m, "spin").JzOp}),
        o.state_to_operators(c.PxBra("k")),
        o.state_to_operators(_m(m, "spin").JyKet),
        o.state_to_operators(q.Bra),
        o.state_to_operators(c.PositionKet3D),
    ),
}


@pytest.mark.parametrize("case", sorted(CASES))
def test_cartesian_matches_sympy(case):
    def run(m):
        q = importlib.import_module(m.__name__ + ".physics.quantum")
        e = CASES[case](
            m, _m(m, "cartesian"), q, _m(m, "operatorset"), _m(m, "represent")
        )
        if isinstance(e, tuple):
            return [_forms(m, x) for x in e]
        return _forms(m, e)

    assert run(sympy_bela) == run(sympy)


def test_cartesian_errors():
    def run(m):
        c, o, r = _m(m, "cartesian"), _m(m, "operatorset"), _m(m, "represent")
        out = []
        for f in (
            lambda: o.operators_to_state(c.XKet),
            lambda: o.state_to_operators(c.XOp),
            lambda: o.state_to_operators(c.PositionKet3D()),
            lambda: o.operators_to_state({c.XOp, c.XKet}),
            lambda: r.rep_innerproduct(c.XOp()),
            lambda: r.rep_expectation(c.XKet()),
            lambda: r.enumerate_states(c.XKet()),
        ):
            try:
                f()
                out.append(None)
            except (TypeError, ValueError, NotImplementedError) as e:
                out.append((type(e).__name__, str(e)))
        return out

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_operators_to_state_accepts_set_subclass(library):
    spin = importlib.import_module(library + ".physics.quantum.spin")
    ops = importlib.import_module(library + ".physics.quantum.operatorset")

    class OperatorSet(set):
        pass

    operators = OperatorSet((spin.J2Op, spin.JzOp))
    assert ops.operators_to_state(operators) is spin.JzKet
