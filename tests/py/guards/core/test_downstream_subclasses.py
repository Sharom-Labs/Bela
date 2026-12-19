"""Regression reductions from the downstream SymPy-dialect pilot."""

import pytest
import sympy_bela.sympy as s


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
    total = CustomSum(i, (i, 1, 3))
    assert type(total) is CustomSum
    assert total.args == (i, s.Tuple(i, 1, 3))
    assert total.doit() == 6


@pytest.mark.parametrize("vector", [[[3], [4]], [3, 4]], ids=["column", "flat"])
def test_lambdify_numpy_vector_norm(vector, monkeypatch):
    np = pytest.importorskip("numpy")
    monkeypatch.setattr(
        s.MatPow,
        "_numpycode",
        lambda expr, printer: printer._print_Pow(expr),
        raising=False,
    )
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
    assert restored is param
    assert param.bounds == restored.bounds == (0, 2)


def test_sum_subclass_derivative_preserves_printer_hook():
    np = pytest.importorskip("numpy")

    class FlattenSum(s.Sum):
        def _numpycode(self, printer):
            return f"numpy.sum({printer.doprint(self.function)})"

    x, i = s.symbols("x i")
    result = FlattenSum(x**2, (i, 0, 2)).diff(x)
    assert type(result) is FlattenSum
    assert result.args == (2 * x, s.Tuple(i, 0, 2))
    assert s.lambdify(x, result, "numpy")(np.array([1, 2, 3])) == 12


def test_dense_array_subclass_flat_storage():
    class Derived(s.ImmutableDenseNDimArray):
        pass

    x = s.Symbol("x")
    arr = Derived([[x, 2]])
    assert isinstance(arr._array, list)
    assert arr._array == [x, 2]


@pytest.mark.parametrize("form", ["closed", "open", "absolute", "dummy"])
def test_inequality_conjunction_as_set(form):
    x = s.Dummy("x") if form == "dummy" else s.Symbol("x")
    if form == "closed":
        expr, expected = s.And(-2 <= x, x <= 7), s.Interval(-2, 7)
    elif form == "open":
        expr, expected = s.And(-793 < x, x < 10), s.Interval.open(-793, 10)
    elif form == "dummy":
        expr, expected = s.And(0 < x, x < 1), s.Interval.open(0, 1)
    else:
        bound = s.Rational(3, 2)
        expr = s.And(1 <= s.Abs(x), s.Abs(x) <= bound)
        expected = s.Union(s.Interval(-bound, -1), s.Interval(1, bound))

    class And(s.And):
        def __new__(cls, *args):
            obj = super().__new__(cls, *args)
            obj._unsorted_args = list(args)
            return obj

    parsed = And(*expr.args)
    assert type(parsed) is And
    assert parsed.as_set() == expected


def test_printer_preserves_default_settings_mapping():
    from collections import ChainMap

    from sympy_bela.sympy.printing.latex import LatexPrinter
    from sympy_bela.sympy.printing.str import StrPrinter

    defaults = {"order": None}

    class CustomPrinter(StrPrinter):
        _default_settings = ChainMap({}, defaults)  # noqa: RUF012 - downstream pattern
        _global_settings = {"order": "lex", "unrecognized": 3}  # noqa: RUF012

    p = CustomPrinter()
    assert isinstance(p._settings, ChainMap)
    assert dict(p._settings) == {"order": "lex"}
    assert p.doprint(s.Symbol("x") + 1) == "x + 1"
    assert dict(CustomPrinter._default_settings) == defaults

    class CustomLatexPrinter(LatexPrinter):
        _default_settings = ChainMap({}, LatexPrinter._default_settings)  # noqa: RUF012

    assert isinstance(CustomLatexPrinter()._settings, ChainMap)
    assert CustomLatexPrinter().doprint(s.Symbol("x") + 1) == "x + 1"


def test_matrix_subclass_iteration_uses_indexing():
    from sympy_bela.sympy import Matrix

    class WrappedMatrix(Matrix):
        def __getitem__(self, key):
            return {"value": super().__getitem__(key)}

    matrix = WrappedMatrix([[1, 2], [3, 4]])
    assert list(matrix) == [{"value": i} for i in range(1, 5)]


def test_matrix_assignment_calls_subclass_sympify():
    from sympy_bela.sympy import Integer, Matrix, sympify

    class Entry:
        pass

    class CustomMatrix(Matrix):
        @staticmethod
        def _sympify(value):
            return Integer(7) if isinstance(value, Entry) else sympify(value)

    matrix = CustomMatrix([[0]])
    matrix[0, 0] = Entry()
    assert matrix[0, 0] == 7
