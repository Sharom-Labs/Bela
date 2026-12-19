"""Explicit base-class calls through the live binding (`object::base`,
docs/design/general-capabilities.md A6.1): `sympy.codegen.rewriting`'s
`Optimization` and `ReplaceOptim`, whose constructor runs
`super().__init__(**kwargs)`, against live SymPy."""

import copy
import pickle

import pytest
import sympy.codegen.rewriting as reference
import sympy_bela.sympy.codegen.rewriting as ours


def observe(m, script):
    try:
        return ("ok", script(m))
    except Exception as e:  # noqa: BLE001 - the exception is the observation
        return (type(e).__name__, str(e))


def same(script):
    assert observe(ours, script) == observe(reference, script)


def test_construction_chains_to_the_base():
    def script(m):
        f = len
        o = m.ReplaceOptim(1, 2, priority=5, cost_function=f)
        p = m.Optimization()
        return [
            sorted(vars(o).items())
            == [("cost_function", f), ("priority", 5), ("query", 1), ("value", 2)],
            sorted(vars(p).items()),
            type(o).__mro__[1] is m.Optimization,
            m.Optimization(None, 3).cheapest(4, 2, 7),
            o.cheapest("abc", "z"),
        ]

    same(script)


@pytest.mark.parametrize(
    "call",
    [
        lambda m: m.ReplaceOptim(1),
        lambda m: m.ReplaceOptim(1, 2, bogus=3),
        lambda m: m.ReplaceOptim(1, 2, 3),
        lambda m: m.Optimization(1, 2, 3),
        lambda m: m.Optimization().cheapest(),
    ],
)
def test_errors(call):
    same(call)


def test_replaced_base_initializer_is_used():
    def script(m):
        log = []
        original = m.Optimization.__init__

        def init(self, **kwargs):
            log.append(sorted(kwargs))
            self.marker = True

        m.Optimization.__init__ = init
        try:
            o = m.ReplaceOptim(1, 2, priority=4)
        finally:
            m.Optimization.__init__ = original
        return [log, sorted(vars(o))]

    same(script)


def test_super_follows_the_instance_mro():
    def script(m):
        log = []

        class Mixin(m.Optimization):
            def __init__(self, **kwargs):
                log.append(("mixin", sorted(kwargs)))
                super().__init__(**kwargs)

        class Both(m.ReplaceOptim, Mixin):
            pass

        o = Both(1, 2, priority=9)
        return [log, list(vars(o)), [c.__name__ for c in Both.__mro__]]

    same(script)


def test_python_subclasses_and_predefined_instances():
    def script(m):
        e = m.expm1_opt
        sinc = m.ReplaceOptim(m.sin(m._w) / m._w, m.sinc(m._w))
        return [
            type(e).__name__,
            sorted(vars(e)),
            e.priority,
            str(sinc(m.sin(m._n) / m._n)),
        ]

    same(script)


def test_copy_and_pickle_are_pythons():
    def script(m):
        o = m.ReplaceOptim(1, 2, priority=3)
        c = copy.copy(o)
        d = copy.deepcopy(o)
        r = [type(c) is type(o), vars(c) == vars(o), vars(d) == vars(o)]
        for protocol in range(6):
            p = pickle.loads(pickle.dumps(o, protocol))
            r.append((type(p).__name__, sorted(vars(p).items())))
        return r

    same(script)
