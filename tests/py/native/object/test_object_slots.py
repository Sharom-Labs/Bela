"""`__slots__` classes on the object model: `sympy.integrals.risch.DecrementLevel`
(`__slots__ = ('DE',)`, no `__dict__`) against live SymPy, a subclass that
adds a dict, and a C-created instance exported with its slots."""

import copy
import pickle

import pytest
import sympy.integrals.risch as reference
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.integrals.risch as ours


def observe(m, script):
    try:
        return ("ok", script(m))
    except Exception as e:  # noqa: BLE001 - the exception is the observation
        return (type(e).__name__, str(e))


def same(script):
    assert observe(ours, script) == observe(reference, script)


class DE:
    def __init__(self):
        self.log = []

    def decrement_level(self):
        self.log.append("down")

    def increment_level(self):
        self.log.append("up")


def test_context_manager_and_slot_state():
    def script(m):
        de = DE()
        d = m.DecrementLevel(de)
        with d:
            de.log.append("body")
        return [de.log, d.DE is de, hasattr(d, "__dict__")]

    same(script)


def test_slot_errors_match():
    def bare(m):
        return m.DecrementLevel.__new__(m.DecrementLevel)

    for script in [
        lambda m: bare(m).DE,
        lambda m: delattr(bare(m), "DE"),
        lambda m: setattr(m.DecrementLevel(DE()), "x", 1),
        lambda m: vars(m.DecrementLevel(DE())),
        lambda m: m.DecrementLevel(DE()).__dict__,
        lambda m: m.DecrementLevel(),
    ]:
        same(script)


def test_a_subclass_adds_a_dict():
    def script(m):
        class Sub(m.DecrementLevel):
            pass

        s = Sub(DE())
        s.x = 1
        del s.DE
        return [vars(s), hasattr(s, "DE")]

    same(script)


def test_copies_and_pickle():
    def script(m):
        d = m.DecrementLevel([1, 2])
        c, e = copy.copy(d), copy.deepcopy(d)
        r = [c.DE is d.DE, e.DE == d.DE and e.DE is not d.DE]
        for protocol in range(6):
            try:
                r.append(pickle.loads(pickle.dumps(d, protocol)).DE)
            except Exception as ex:  # noqa: BLE001
                r.append(type(ex).__name__)
        return r

    same(script)


def test_nested_slotted_basic_argument_keeps_its_state(collect_young):
    sentinel = object()

    class Slotted(sympy_bela.Expr):
        __slots__ = ("payload",)
        is_commutative = True

        def __new__(cls, x):
            obj = sympy_bela.Expr.__new__(cls, x)
            obj.payload = sentinel
            return obj

    obj = Slotted(sympy_bela.Symbol("x"))
    expression = 2 + 3 * obj
    del obj
    collect_young()
    child = next(
        x for x in sympy_bela.preorder_traversal(expression) if isinstance(x, Slotted)
    )
    assert child.payload is sentinel
    with pytest.raises(TypeError):
        vars(child)


def test_polynomial_generator_keeps_real_algebraic_number_slots(collect_young):
    a = sympy_bela.AlgebraicNumber(sympy_bela.sqrt(2), [3, 2], alias="t")
    generator = a.primitive_element()
    poly = a.as_poly(generator)
    assert poly.gens[0] is generator
    expression = poly.as_expr()
    del generator, poly
    collect_young()
    child = next(
        x for x in sympy_bela.preorder_traversal(expression) if x.is_AlgebraicNumber
    )
    assert child.root == sympy_bela.sqrt(2)
    assert child.alias == sympy_bela.Symbol("t")
    assert child.rep.to_list() == [sympy_bela.QQ(1), sympy_bela.QQ(0)]
