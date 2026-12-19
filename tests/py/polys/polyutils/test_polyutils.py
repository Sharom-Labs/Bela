"""``polys.polyutils`` helpers (generator reordering, IntegerPowerable) against SymPy."""

import importlib
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_reorder_add_drop_and_coefficient_view(lib):
    reorder = importlib.import_module(lib.__name__ + ".polys.polyutils")._dict_reorder
    source = {(2, 0): 3, (0, 0): 7}
    monoms, coeffs = reorder(source, ["x", "y"], ["z", "x"])
    assert list(monoms) == [(0, 2), (0, 0)]
    assert list(coeffs) == [3, 7]
    with pytest.raises(
        lib.polys.polyerrors.GeneratorsError, match="unable to drop generators"
    ):
        reorder(source, ["x", "y"], ["y"])


def scenario(lib):
    cls = importlib.import_module(lib + ".polys.polyutils").IntegerPowerable

    class Number(cls):
        def __init__(self, n):
            self.n = n

        def __mul__(self, other):
            return Number(self.n * other.n)

        def __imul__(self, other):
            return NotImplemented

        def __imod__(self, modulus):
            self.n %= modulus
            return self

        def _first_power(self):
            return Number(self.n)

        def _zeroth_power(self):
            return Number(1)

        def _negative_power(self, e, modulo=None):
            return (e, modulo)

    result = []
    for e in (0, 1, 2, 3, 5, 10, 17):
        a = Number(2)
        result.append((pow(a, e, 7).n, a.n))
    result.append(pow(Number(2), -1, 7))
    # bin uses __index__ only after the comparison, including unusual results.
    for n in (-3, 0, 1, 5):

        class Index:
            def __lt__(self, other):
                return False

            def __index__(self, n=n):
                return n

        try:
            result.append(cls.__pow__(2, Index()))
        except (ValueError, UnboundLocalError) as e:
            result.append((type(e).__name__, str(e)))
    obj = cls()
    obj.state = [1, 2]
    for protocol in range(6):
        restored = pickle.loads(pickle.dumps(obj, protocol))
        result.append((restored.state, type(restored).__name__))
    return result


def test_integer_powerable_against_live_sympy():
    assert scenario("sympy_bela") == scenario("sympy")


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_integer_powerable_abstract_hooks(lib):
    cls = importlib.import_module(lib + ".polys.polyutils").IntegerPowerable
    obj = cls()
    assert obj.__pow__(0) is NotImplemented
    assert obj.__pow__(1) is NotImplemented
    assert obj.__pow__(-1) is NotImplemented

    class Powers(cls):
        def _first_power(self):
            return object()

    # Positive powers above one multiply, so a class without __mul__ fails.
    with pytest.raises(TypeError):
        Powers() ** 2
