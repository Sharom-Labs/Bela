"""Shared-table operations of boundary9 (scaffolded by just/native/new_op.py)."""

import importlib

import pytest
import sympy  # noqa: F401
from compat_imports import import_compat


def public(lib, path):
    parts = path.split(".")
    for cut in range(len(parts) - 1, 0, -1):
        try:
            obj = importlib.import_module(".".join([lib, *parts[1:cut]]))
        except ImportError:
            continue
        for p in parts[cut:]:
            obj = getattr(obj, p)
        return obj
    raise LookupError(path)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_plain_fields_tuple_branch_and_assertions(lib):
    cls = public(lib, "sympy.logic.algorithms.lra_theory.Boundary")
    child = []
    obj = cls(child, 2, "upper", False, False)
    assert obj.var is child and obj.upper == "upper" and obj.bound == 2
    obj.__dict__ = {
        "var": child,
        "bound": 3,
        "strict": False,
        "upper": False,
        "equality": False,
    }
    assert obj.get_negated().var is child
    with pytest.raises(AssertionError):
        cls(child, 2, True, False)
    with pytest.raises(AssertionError):
        cls(child, 2, True, "invalid", False)
    with pytest.raises(AssertionError):
        cls(child, (2, 0), True, False, True)
    # Source intentionally overwrites the strictness inferred from the tuple.
    obj = cls(child, (2, 1), True, False, False)
    assert obj.bound == 2 and obj.strict is False


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_relations_factories_and_repr(lib):
    from types import SimpleNamespace

    m = import_compat(lib)
    cls = public(lib, "sympy.logic.algorithms.lra_theory.Boundary")
    x = m.Symbol("x", real=True)
    var = SimpleNamespace(
        var=x,
        upper=(2, 1),
        lower=(-2, 0),
        upper_from_neg=False,
        lower_from_neg=True,
        upper_from_eq=False,
        lower_from_eq=False,
    )
    upper, sign = cls.from_upper(var)
    assert sign == 1 and upper.var is var
    assert upper.get_inequality() == (x < 2)
    lower, sign = cls.from_lower(var)
    assert sign == -1 and lower.get_inequality() == (x < -2)
    assert repr(upper) == repr("Boundary(" + repr(x < 2) + ")")
    for is_upper in [False, True]:
        for strict in [False, True]:
            obj = cls(var, 2, is_upper, False, strict)
            expected = (
                ((x < 2) if strict else (x <= 2))
                if is_upper
                else ((x > 2) if strict else (x >= 2))
            )
            assert obj.get_inequality() == expected
    assert cls(var, 2, True, True, False).get_inequality() == m.Eq(x, 2)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_hash_copy_pickle_cycles_and_key_content(lib):
    import copy
    import pickle

    cls = public(lib, "sympy.logic.algorithms.lra_theory.Boundary")
    a = cls(1, 2, True, False, False)
    b = cls(1, 2, True, False, False)
    assert a == b and hash(a) == hash((1, 2, False, True, False))
    assert {a: "value"}[b] == "value"
    assert {a, b} == {a}
    child = []
    a.note = child
    a.alias = child
    shallow = copy.copy(a)
    assert shallow.note is child is shallow.alias
    for clone in [
        copy.deepcopy(a),
        *(pickle.loads(pickle.dumps(a, p)) for p in range(6)),
    ]:
        assert type(clone) is cls and clone is not a and clone == a
        assert clone.note is clone.alias and clone.note is not child
    child.append(a)
    assert copy.deepcopy(a).note[0].note[0].alias is not child
