"""Monomial orderings (``polys.orderings``) against the live SymPy implementations."""

import copy
import importlib
import pickle

import pytest
from compat_imports import import_compat


@pytest.fixture(params=["sympy", "sympy_bela"])
def orders(request):
    return importlib.import_module(request.param + ".polys.orderings")


def test_general_orders_copy_and_pickle_with_their_ordinary_fields(orders):
    value = orders.ProductOrder(
        (orders.InverseOrder(orders.grlex), orders._ItemGetter([0, 1]))
    )
    value.extra = []
    shallow = copy.copy(value)
    deep = copy.deepcopy(value)
    restored = pickle.loads(pickle.dumps(value))
    assert shallow.args is value.args and shallow.extra is value.extra
    for rebuilt in [deep, restored]:
        assert rebuilt == value and rebuilt is not value
        assert rebuilt.extra is not value.extra
        assert rebuilt((2, 3)) == ((-5, (-2, -3)),)


def test_leaf_orders_follow_source_iteration_rules(orders):
    value = [2, 3]
    assert orders.lex(value) == value
    assert orders.grlex(value) == (5, value)
    iterator = iter([2, 3])
    assert orders.grevlex(iterator) == (5, ())
    assert orders.grevlex([2, 3]) == (5, (-3, -2))
    assert orders.igrevlex([2, 3]) == (-5, (3, 2))


def test_equality_hash_and_printing_follow_the_source_class(orders):
    for cls in [orders.MonomialOrder, orders.LexOrder, orders.GradedLexOrder]:
        left, right = cls(), cls()
        assert left == right and not (left != right)  # noqa: SIM202 - exercise __ne__
        assert hash(left) == hash(cls) == hash(right)
        assert repr(left) == cls.__name__ + "()"
    assert orders.lex != orders.grlex
    inverse = orders.InverseOrder(orders.lex)
    assert hash(inverse) == hash((orders.InverseOrder, orders.lex))
    product = orders.ProductOrder((orders.lex, orders._ItemGetter([0])))
    assert str(product) == "ProductOrder(lex)"
    assert repr(product) == "ProductOrder(LexOrder())"
    with pytest.raises(TypeError, match="unhashable"):
        hash(product)
    with pytest.raises(NotImplementedError):
        orders.MonomialOrder()((1,))
    assert orders.MonomialOrder.__str__(orders.MonomialOrder()) is None


def test_monomial_key_resolves_names_and_options(orders):
    lib = import_compat(orders.__name__.split(".")[0])
    x, y = lib.symbols("x y")
    key = orders.monomial_key("lex", [x, y])
    assert key(x**2 * y) == (2, 1)
    assert orders.monomial_key(lib.Symbol("lex")) is orders.lex
    assert orders.monomial_key(None, None) is orders.lex
    option = importlib.import_module(lib.__name__ + ".polys.polyoptions").Order
    assert option.preprocess("lex") is orders.lex
    ring = importlib.import_module(lib.__name__ + ".polys.rings").PolyRing
    assert ring("x", lib.ZZ, orders.lex).order is orders.lex
    with pytest.raises(ValueError, match="supported monomial orderings"):
        orders.monomial_key("bad")


def run_item_getter(lib):
    mod = importlib.import_module(lib + ".polys.orderings")
    cls = mod._ItemGetter
    seq = (1, 0, -1)
    obj = cls(seq)
    out = [obj([2, 3, 5]), obj == cls(seq), obj == cls(()), obj == 1]
    try:
        hash(obj)
    except TypeError as exc:
        out.append(str(exc))
    for protocol in range(6):
        other = pickle.loads(pickle.dumps(obj, protocol))
        out.append((other([2, 3, 5]), other == obj))
    out.append(copy.copy(obj) == obj)
    obj.seq = ["x", "y"]
    out.append(obj({"x": 1, "y": 2}))

    def indexes():
        yield "x"
        yield "y"

    class Mapping:
        def __getitem__(self, index):
            return index

    obj.seq = indexes()
    out.append(obj(Mapping()))
    return out


def test_item_getter_matches_sympy():
    assert run_item_getter("sympy_bela") == run_item_getter("sympy")


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_build_product_order_uses_item_getters(lib):
    mod = importlib.import_module(lib + ".polys.orderings")
    root = import_compat(lib)
    x, y = root.symbols("x y")
    order = mod.build_product_order([("lex", x), ("grlex", y)], [x, y])
    assert isinstance(order.args[0][1], mod._ItemGetter)
    assert order((2, 3)) == ((2,), (3, (3,)))
