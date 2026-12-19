"""Native ``defaultdict`` layout (contract A7.8), side by side with SymPy.

Proof family: ``ClassFactRegistry`` (``__init__`` makes two
``defaultdict(frozenset)``; ``register``/``multiregister`` return local
functions doing ``self.singlefacts[cls] |= {func}``).
"""

import collections
import copy
import pickle

import sympy
import sympy.assumptions.sathandlers as reference
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.assumptions.sathandlers as ours

MODULES = ((reference, sympy), (ours, sympy_bela))


def facts(module, top):
    r = module.ClassFactRegistry()
    assert type(r.singlefacts) is collections.defaultdict
    assert r.singlefacts.default_factory is frozenset
    assert repr(r.multifacts) == "defaultdict(<class 'frozenset'>, {})"

    def single(expr):
        return top.Q.positive(expr)

    def multi(expr):
        return [top.Q.integer(expr)]

    assert r.register(top.Mul)(single) is single
    assert r.multiregister(top.Mul, top.Add)(multi) is multi
    assert r.singlefacts[top.Mul] == frozenset({single})
    assert type(r.singlefacts[top.Mul]) is frozenset
    assert r.multifacts[top.Add] == frozenset({multi})
    # A missing key runs the factory and is stored, as defaultdict does.
    assert r.singlefacts[top.Pow] == frozenset()
    assert top.Pow in r.singlefacts
    x = top.Symbol("x")
    out = r(x * top.Symbol("y"))
    return (
        sorted(map(str, out)),
        sorted(str(k) for k in r.singlefacts),
        sorted(str(k) for k in r.multifacts),
    )


def test_register_and_lookup_match_sympy():
    assert facts(ours, sympy_bela) == facts(reference, sympy)


def test_registry_state_copies_and_pickles():
    for module, _top in MODULES:
        r = module.ClassFactRegistry()
        r.register(int)(len)
        shallow = copy.copy(r)
        assert shallow.singlefacts is r.singlefacts
        deep = copy.deepcopy(r)
        assert deep.singlefacts is not r.singlefacts
        assert deep.singlefacts[int] == frozenset({len})
        assert deep.singlefacts.default_factory is frozenset
        restored = pickle.loads(pickle.dumps(r))
        assert dict(restored.singlefacts) == dict(r.singlefacts)


def test_subclass_and_module_registry():
    # The module's registry is a subclass instance built by the native __init__.
    assert type(ours.class_fact_registry.singlefacts) is collections.defaultdict
    calls = []

    for module, _top in MODULES:

        class Logged(module.ClassFactRegistry):
            def __init__(self, name=module.__name__):
                calls.append(name)
                super().__init__()

        assert Logged().multifacts.default_factory is frozenset
    assert len(calls) == 2


def test_count_digits_and_as_powers_dict_return_defaultdicts():
    from sympy.ntheory.digits import count_digits as reference_count_digits
    from sympy_bela.sympy.ntheory.digits import count_digits

    for actual, expected in [
        (count_digits(1111339), reference_count_digits(1111339)),
        (
            (sympy_bela.Symbol("x") + sympy_bela.Symbol("y")).as_powers_dict(),
            (sympy.Symbol("x") + sympy.Symbol("y")).as_powers_dict(),
        ),
    ]:
        assert type(actual) is type(expected) is collections.defaultdict
        assert actual.default_factory is expected.default_factory is int
        assert str(actual) == str(expected)
    assert count_digits(1223)[9] == 0
