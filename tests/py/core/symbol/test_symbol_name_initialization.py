"""Idempotent name initialization must not mutate or prematurely hash a symbol."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("name", ["x", "α_12", "", "long name"])
@pytest.mark.parametrize(
    "assumptions", [{}, {"positive": True}, {"commutative": False}]
)
def test_inherited_symbol_constructor_allows_initialization(name, assumptions):
    for m in (sympy, sympy_bela):

        class Named(m.Symbol):
            def __init__(self, name, **kwargs):
                self.name = name

        value = Named(name, **assumptions)
        old_hash = hash(value)
        value.name = name
        assert value.name == name
        assert type(value) is Named
        assert hash(value) == old_hash
        assert {value: 1}[value] == 1
        assert value == Named(name, **assumptions)


@pytest.mark.parametrize("m", [sympy, sympy_bela])
def test_name_reads_and_initialization_do_not_freeze_a_lazy_custom_key(m):
    class Tagged(m.Symbol):
        def __new__(cls, name, tag):
            obj = m.Symbol.__xnew__(cls, name)
            # Reading/initializing the name is not a request to hash the
            # not-yet-initialized instance. Its semantic key needs tag.
            assert obj.name == name
            obj.name = name
            obj.tag = tag
            return obj

        def _hashable_content(self):
            return (self.name, self.tag)

    a, b, c = Tagged("x", 1), Tagged("x", 1), Tagged("x", 2)
    assert a == b and hash(a) == hash(b)
    assert a != c
    assert len({a, b, c}) == 2
    assert (a + b) == 2 * a


@pytest.mark.parametrize("kind", ["symbol", "dummy", "wild", "str"])
def test_idempotent_writes_preserve_native_atom_hashes(kind):
    from sympy_bela.sympy.core.symbol import Str

    atoms = {
        "symbol": sympy_bela.Symbol("x"),
        "dummy": sympy_bela.Dummy("x"),
        "wild": sympy_bela.Wild("x"),
        "str": Str("x"),
    }
    atom = atoms[kind]
    old_hash, text = hash(atom), str(atom)
    atom.name = atom.name
    assert hash(atom) == old_hash
    assert str(atom) == text
    assert atom in {atom}


def test_nonidempotent_native_name_mutation_remains_rejected():
    x = sympy_bela.Symbol("x")
    old_hash = hash(x)
    for value in ("y", None, 1):
        with pytest.raises(AttributeError):
            x.name = value
    with pytest.raises(AttributeError):
        del x.name
    assert x.name == "x" and hash(x) == old_hash


@pytest.mark.parametrize("operation", ["different", "nonstr", "delete"])
def test_rejected_lazy_name_changes_do_not_freeze_custom_hash_content(operation):
    class Tagged(sympy_bela.Symbol):
        def __new__(cls, name, tag):
            obj = sympy_bela.Symbol.__xnew__(cls, name)
            with pytest.raises(AttributeError):
                if operation == "different":
                    obj.name = "different"
                elif operation == "nonstr":
                    obj.name = None
                else:
                    del obj.name
            obj.tag = tag
            return obj

        def _hashable_content(self):
            return (self.name, self.tag)

    a, b, c = Tagged("x", 1), Tagged("x", 1), Tagged("x", 2)
    assert a == b and hash(a) == hash(b)
    assert a != c


@pytest.mark.parametrize("m", [sympy, sympy_bela])
@pytest.mark.parametrize("attribute", ["name", "args", "_args"])
def test_atomic_metadata_reads_do_not_request_uninitialized_hash_content(m, attribute):
    calls = []

    class Tagged(m.Symbol):
        def __new__(cls, name, tag):
            obj = m.Symbol.__xnew__(cls, name)
            assert getattr(obj, attribute) == (name if attribute == "name" else ())
            assert not calls
            obj.tag = tag
            return obj

        def _hashable_content(self):
            calls.append("content")
            return (self.name, self.tag)

    a, b, c = Tagged("x", 1), Tagged("x", 1), Tagged("x", 2)
    assert a == b and hash(a) == hash(b)
    assert a != c
