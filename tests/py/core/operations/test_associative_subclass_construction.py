"""Inherited Add/Mul constructors retain host type without base postprocessing."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as s


class CustomAdd(s.Add):
    pass


class CustomMul(s.Mul):
    pass


@pytest.mark.parametrize("cls", [CustomAdd, CustomMul])
@pytest.mark.parametrize("evaluate", [True, False])
def test_constructor_keeps_subclass_type_and_reconstructs(cls, evaluate):
    x, y = s.symbols("x y")
    value = cls(x, y, evaluate=evaluate)
    assert type(value) is cls
    assert value.func is cls
    assert s.srepr(value).startswith(cls.__name__ + "(")
    assert value.func(*value.args) == value
    assert value != (s.Add if cls is CustomAdd else s.Mul)(x, y)
    assert value.subs(x, 2) == cls(2, y)
    assert value.xreplace({x: y}) == cls(y, y)


@pytest.mark.parametrize("cls, identity", [(CustomAdd, 0), (CustomMul, 1)])
def test_empty_singleton_and_flattening(cls, identity):
    x, y, z = s.symbols("x y z")
    assert cls() == identity
    assert cls(x) is x
    assert cls(x, identity) is x
    assert cls(x, cls(y, z)) == cls(x, y, z)
    assert cls(x, y).free_symbols == {x, y}


def test_add_and_mul_subclass_arithmetic_and_formatting():
    x, y, z = s.symbols("x y z")
    assert CustomAdd(x, y) - x - y == 0
    assert CustomMul(x, y) / (x * y) == 1
    assert s.Add(CustomAdd(x, y), z) == x + y + z
    assert s.Mul(CustomMul(x, y), z) == x * y * z
    assert str(CustomAdd(x, y)) == str(x + y)
    assert s.latex(CustomMul(x, y)) == s.latex(x * y)
    assert s.pretty(CustomAdd(x, y)) == s.pretty(x + y)
    assert s.pycode(CustomAdd(x, y)) == s.pycode(x + y)


def test_independence_of_a_subclass_is_whole_as_sympy():
    # SymPy 1.14's Expr.as_independent splits only an exact Add/Mul (`want
    # is not func`): a subclass instance is dependent or independent whole.
    x, y, z = s.symbols("x y z")
    independent, dependent = CustomAdd(y, CustomMul(x, y), z).as_independent(x)
    assert independent == 0
    assert type(dependent) is CustomAdd
    assert str(dependent) == "x*y + y + z"
    independent, dependent = CustomMul(y, CustomAdd(x, y), z).as_independent(x)
    assert independent == 1
    assert type(dependent) is CustomMul
    independent, dependent = CustomAdd(y, z).as_independent(x)
    assert type(independent) is CustomAdd
    assert dependent == 0


@pytest.mark.parametrize("cls", [CustomAdd, CustomMul])
def test_subclass_tensor_operands_do_not_invoke_base_constructor_postprocessor(cls):
    from sympy_bela.sympy.tensor.tensor import TensorIndexType, tensor_heads, tensor_indices

    lorentz = TensorIndexType("Lorentz", dim=4)
    index = tensor_indices("a", lorentz)
    tensor = tensor_heads("p", [lorentz])(index)
    scalar = s.Symbol("n", commutative=False)
    for args in [(scalar, tensor), (tensor, scalar)]:
        value = cls(*args)
        assert type(value) is cls
        assert set(value.args) == set(args)


@pytest.mark.parametrize("cls", [CustomAdd, CustomMul])
def test_raw_constructors_keep_the_subclass_and_given_order(cls):
    x, y = s.symbols("x y")
    for value in [cls._from_args((y, x)), cls(x, y)._new_rawargs(y, x)]:
        assert type(value) is cls
        assert value.args == (y, x)


def test_inherited_native_math_and_assumptions_remain_available():
    x, y, z = s.symbols("x y z")
    nc = s.Symbol("nc", commutative=False)
    assert CustomAdd(x, y).is_commutative is True
    assert CustomMul(x, y).is_commutative is True
    assert CustomMul(x, nc).is_commutative is False
    assert s.diff(CustomAdd(x**2, x * y), x) == CustomAdd(2 * x, y)
    assert s.diff(CustomMul(x, y), x) == y
    assert s.expand(CustomMul(x + y, z)) == x * z + y * z
    assert CustomAdd(s.pi, s.E).evalf() == (s.pi + s.E).evalf()
    assert type(CustomAdd(s.pi, x).evalf()) is CustomAdd
    assert CustomAdd(x, y).as_ordered_terms() == [x, y]
    assert CustomMul(x, y).as_ordered_factors() == [x, y]
    assert -CustomAdd(x, y) + x + y == 0


@pytest.mark.parametrize("cls", [CustomAdd, CustomMul])
def test_evaluated_and_raw_subclasses_keep_distinct_commutativity_metadata(cls):
    class Unknown(s.Expr):
        pass

    x = s.Symbol("x")
    unknown = Unknown(s.Symbol("u"))
    assert unknown.is_commutative is None
    evaluated = cls(x, unknown)
    raw = cls._from_args(evaluated.args)
    assert evaluated == raw and hash(evaluated) == hash(raw)
    assert evaluated.is_commutative is False
    assert raw.is_commutative is None


def test_user_hooks_still_override_inherited_native_methods():
    class HookedAdd(CustomAdd):
        def _eval_derivative(self, variable):
            return s.Integer(42)

        def _eval_evalf(self, precision):
            return s.Float(7)

    x, y = s.symbols("x y")
    value = HookedAdd(x, y)
    assert s.diff(value, x) == 42
    assert value.evalf() == s.Float(7)


@pytest.mark.parametrize(
    "method, counterpart",
    [
        ("__add__", "__radd__"),
        ("__radd__", "__add__"),
        ("__sub__", "__rsub__"),
        ("__rsub__", "__sub__"),
        ("__mul__", "__rmul__"),
        ("__rmul__", "__mul__"),
        ("__truediv__", "__rtruediv__"),
    ],
)
def test_tensor_binary_methods_defer_to_higher_priority_before_validation(
    method, counterpart
):
    from sympy_bela.sympy.tensor.tensor import TensorIndexType, tensor_heads, tensor_indices

    marker, calls = object(), []

    def handler(self, other):
        calls.append((self, other))
        return marker

    higher = type("Higher", (s.Expr,), {"_op_priority": 100, counterpart: handler})()
    space = TensorIndexType("PrioritySpace", dim=4)
    index = tensor_indices("a", space)
    tensor = tensor_heads("p", [space])(index)
    assert getattr(tensor, method)(higher) is marker
    assert calls == [(higher, tensor)]


def test_unrelated_class_named_add_is_not_an_associative_subclass():
    class Add(s.Expr):
        pass

    x, y = s.symbols("x y")
    value = Add(x, y)
    assert value != x + y
    assert value + 1 != x + y + 1


def module(lib, suffix):
    return importlib.import_module(f"{lib.__name__}.{suffix}")


@pytest.mark.parametrize("lib", [sympy, s])
def test_assoc_op_and_lattice_op_user_subclasses(lib):
    operations = module(lib, "core.operations")
    x, y = lib.symbols("x y")

    class Join(operations.AssocOp):
        identity = lib.S.Zero

    assert Join() is lib.S.Zero
    assert Join(x) is x
    assert Join(x, y, evaluate=False).args == (x, y)
    assert Join._from_args((x, y)).args == (x, y)

    class Meet(operations.LatticeOp):
        identity = lib.S.One
        zero = lib.S.Zero

    assert Meet() is lib.S.One
    assert Meet(0, x) is lib.S.Zero
    value = Meet(x, y)
    assert value._argset == frozenset((x, y))
