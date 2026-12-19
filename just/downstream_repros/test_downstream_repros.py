"""Run against SymPy or the strict alias; no downstream project required."""

import pytest
import sympy as s


def test_finiteset_subclass_can_initialize_args_set():
    class UnsortedSet(s.FiniteSet):
        def __new__(cls, item):
            obj = s.Basic.__new__(cls, item)
            obj._args_set = {item}
            return obj

    assert s.S.One in UnsortedSet(s.S.One)


def test_symbols_calls_symbol_subclass_init():
    class Parameter(s.Symbol):
        __slots__ = ("fixed",)

        def __init__(self, *args, **kwargs):
            self.fixed = False

    (x,) = s.symbols("x", cls=Parameter, seq=True)
    assert x.fixed is False


def test_sum_subclass_accepts_limits():
    class CustomSum(s.Sum):
        pass

    i = s.Symbol("i", integer=True)
    assert CustomSum(i, (i, 1, 3)).doit() == 6


@pytest.mark.parametrize("vector", [[[3], [4]], [3, 4]], ids=["column", "flat"])
def test_lambdify_numpy_vector_norm(vector, monkeypatch):
    np = pytest.importorskip("numpy")
    monkeypatch.setattr(s.MatPow, "_numpycode", lambda expr, printer: printer._print_Pow(expr), raising=False)
    c = s.MatrixSymbol("c", 2, 1)
    norm = s.lambdify(c, s.sqrt(c.T * c), "numpy")
    assert np.asarray(norm(np.array(vector))).item() == 5


class BoundedParameter(s.Symbol):
    __slots__ = ("bounds",)

    def __init__(self, name, bounds=(None, None), **assumptions):
        self.bounds = bounds

    def __new__(cls, name, bounds=(None, None), **assumptions):
        return super().__new__(cls, name, **assumptions)


def test_pickle_preserves_cached_symbol_subclass_state():
    import pickle

    param = BoundedParameter("bounded", (0, 2))
    restored = pickle.loads(pickle.dumps(param))
    assert param.bounds == restored.bounds == (0, 2)
