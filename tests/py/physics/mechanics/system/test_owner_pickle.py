"""PH6 method/system pickle frontiers, side by side with the source API."""

import importlib
import pickle

import pytest
from compat_imports import import_compat


def fixture(root, kind):
    m = importlib.import_module(root + ".physics.mechanics")
    q, u = m.dynamicsymbols("q u")
    if kind == "KanesMethod":
        obj = m.KanesMethod(m.ReferenceFrame("N"), [q], [u], kd_eqs=[q.diff() - u])
        field = "q"
    elif kind == "LagrangesMethod":
        obj = m.LagrangesMethod(q.diff() ** 2 / 2 - q**2 / 2, [q])
        field = "q"
    elif kind == "SymbolicSystem":
        lib = import_compat(root)
        obj = m.SymbolicSystem([q, u], lib.Matrix([u, -q]))
        field = "comb_explicit_rhs"
    else:
        obj = m.System()
        obj.add_coordinates(q)
        field = "q_ind"
    obj.alias = getattr(obj, field)
    return obj, field


def roundtrip(root, kind, protocol):
    obj, field = fixture(root, kind)
    try:
        result = pickle.loads(pickle.dumps(obj, protocol=protocol))
    except (
        AttributeError,
        TypeError,
        ValueError,
        NotImplementedError,
        pickle.PickleError,
    ) as exc:
        return type(exc).__name__, str(exc).replace("sympy_bela", "sympy")
    assert type(result) is type(obj)
    assert getattr(result, field) == getattr(obj, field)
    assert result.alias is getattr(result, field)
    return "ok"


@pytest.mark.parametrize(
    "kind", ["KanesMethod", "LagrangesMethod", "System", "SymbolicSystem"]
)
@pytest.mark.parametrize("protocol", range(6))
def test_method_system_pickle_matches_source(kind, protocol):
    assert roundtrip("sympy_bela", kind, protocol) == roundtrip("sympy", kind, protocol)
