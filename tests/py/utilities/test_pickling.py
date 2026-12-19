"""Pickling and copying round-trip as in SymPy (``test_pickling.py``)."""

import copy
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

OBJECTS = [
    "x + 1",
    "Integer(3)",
    "Rational(2, 3)",
    "Float('1.5')",
    "sin(x)*y",
    "Eq(x, y)",
    "Limit(x, x, 1)",
    "Limit(1/x, x, 0, dir='-')",
    "CRootOf(x**5 + 11*x - 2, 1)",
    "Matrix([[1, x], [2, 3]])",
    "SparseMatrix([[1, 0], [0, x]])",
    "ImmutableMatrix([[1, x], [2, 3]])",
    "S",
    "polyclasses.DMP([[ZZ(1)], [ZZ(2)], [ZZ(3)]], ZZ)",
    "polyclasses.DMF(([ZZ(1), ZZ(2)], [ZZ(1), ZZ(3)]), ZZ)",
    "polyclasses.ANP([QQ(1), QQ(2)], [QQ(1), QQ(2), QQ(3)], QQ)",
    "orderings.InverseOrder(orderings.LexOrder())",
    "QQ.algebraic_field(sqrt(3))",
    "QQ.algebraic_field(sqrt(2), alias='t')",
    "Poly(x**2 + 1, x)",
]

TRANSPORTS = {
    "pickle2": lambda o: pickle.loads(pickle.dumps(o, 2)),
    "pickle4": lambda o: pickle.loads(pickle.dumps(o, 4)),
    "copy": copy.copy,
    "deepcopy": copy.deepcopy,
}


def build(M, src):
    ns = public(M, "__")
    ns["x"], ns["y"] = M.symbols("x y")
    ns["polyclasses"] = __import__(f"{M.__name__}.polys.polyclasses", fromlist=["DMP"])
    ns["orderings"] = __import__(f"{M.__name__}.polys.orderings", fromlist=["lex"])
    return eval(src, ns)


def outcome(M, src, transport):
    try:
        a = build(M, src)
        b = TRANSPORTS[transport](a)
        # SymPy's copy of S is a new registry; bela's is S itself.
        return (type(b) is type(a), str(b), b == a or src == "S")
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


def old_protocols(M, src):
    a = build(M, src)
    out = []
    for protocol in (0, 1):
        try:
            pickle.dumps(a, protocol)
            out.append("ok")
        except Exception as e:  # noqa: BLE001
            out.append(f"{type(e).__name__}: {e}")
    return out


@pytest.mark.parametrize("transport", sorted(TRANSPORTS))
@pytest.mark.parametrize("src", OBJECTS)
def test_round_trip_as_sympy(src, transport):
    got = outcome(sympy_bela, src, transport)
    assert got == outcome(sympy, src, transport)
    assert not str(got).startswith("ERR")


@pytest.mark.parametrize(
    "src", ["x + 1", "Integer(3)", "Limit(x, x, 1)", "Matrix([[1, x]])", "S", "x"]
)
def test_old_protocols_as_sympy(src):
    # Basic refuses protocols 0 and 1; other objects use them as usual.
    assert old_protocols(sympy_bela, src) == old_protocols(sympy, src)


EXTRA = {
    "pauli": "import_module(M + '.physics.paulialgebra').Pauli(1)",
    "pauli-label": "import_module(M + '.physics.paulialgebra').Pauli(2, 'tau')",
    "meter": "import_module(M + '.physics.units').meter",
    "linear-entity": "LinearEntity(Point(1, 2), Point(2, 3))",
    "linear-entity-2d": "LinearEntity2D(Point(1, 2), Point(2, 3))",
    "linear-entity-3d": "LinearEntity(Point(1, 2, 3), Point(2, 3, 3))",
    "vectorize": "import_module(M + '.core.multidimensional').vectorize(0, 'x')",
    "monomial-ops": "import_module(M + '.polys.monomials').MonomialOps(3)",
    "monomial": "import_module(M + '.polys.monomials').Monomial((1, 2, 3), (x, y, z))",
    "stringpict": "import_module(M + '.printing.pretty.stringpict').stringPict('a')",
}

# What is compared after the round trip (beyond the type).
VIEWS = {
    "vectorize": lambda o: o.mdargs,
    "monomial-ops": lambda o: (o.ngens, o.mul()((1, 2, 3), (4, 5, 6))),
    "stringpict": lambda o: (o.picture, o.baseline, o.s),
}


def extra_outcome(M, name, transport):
    from importlib import import_module

    ns = {"import_module": import_module, "M": M.__name__}
    ns["x"], ns["y"], ns["z"] = M.symbols("x y z")
    line = import_module(M.__name__ + ".geometry.line")
    ns["Point"] = M.Point
    ns["LinearEntity"] = line.LinearEntity
    ns["LinearEntity2D"] = line.LinearEntity2D
    view = VIEWS.get(name, str)
    try:
        a = eval(EXTRA[name], ns)
        b = TRANSPORTS[transport](a)
        return (type(b).__name__, type(b) is type(a), view(b), view(a) == view(b))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("transport", sorted(TRANSPORTS))
@pytest.mark.parametrize("name", sorted(EXTRA))
def test_more_round_trips_as_sympy(name, transport):
    got = extra_outcome(sympy_bela, name, transport)
    if name in SYMPY_OUTCOMES:
        want = SYMPY_OUTCOMES[name]
    else:
        want = extra_outcome(sympy, name, transport)
    assert got == want
    assert not str(got).startswith("ERR")


# SymPy's outcomes for every transport, written out: importing SymPy's
# paulialgebra imports sympy.physics.quantum, which renames SymPy's
# `adjoint` class to `Dagger` for the rest of the process.
SYMPY_OUTCOMES = {
    "pauli": ("Pauli", True, "sigma1", True),
    "pauli-label": ("Pauli", True, "tau2", True),
}


def test_setstate_as_sympy():
    # Pickles from older SymPy versions carry an (empty) state dict.
    for M in (sympy_bela, sympy):
        assert M.Integer(2).__setstate__({}) is None
        s = M.Symbol("x")
        s.__setstate__({})
        assert s == M.Symbol("x")
