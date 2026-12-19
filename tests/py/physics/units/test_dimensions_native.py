"""Native Dimension structure, display metadata and arithmetic oracle."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def run(M, code):
    D = importlib.import_module(M.__name__ + ".physics.units.dimensions").Dimension
    # SymPy's Add construction cache keys ignore Dimension display labels.
    # Keep these label-specific oracle cases independent of earlier tests'
    # unlabelled length/time sums (unit utilities exercise those too).
    importlib.import_module(M.__name__ + ".core.cache").clear_cache()
    length = D("length", "L")
    time = D("time", "T")
    x = M.Symbol("x")

    def normalize(v):
        if isinstance(v, (tuple, list)):
            return tuple(normalize(i) for i in v)
        if not hasattr(v, "args"):
            return repr(v)
        return M.srepr(v), str(v), repr(v), M.latex(v), M.pretty(v), type(v).__name__

    try:
        value = eval(code, {"M": M, "D": D, "length": length, "time": time, "x": x})
    except (TypeError, ValueError, AssertionError, AttributeError) as error:
        return type(error).__name__, str(error)
    return normalize(value)


@pytest.mark.parametrize(
    "code",
    [
        "D('length')",
        "D('length','Q')",
        "D(1)",
        "D(x**2)",
        "(length.name,length.symbol,length.args,length.func(*length.args))",
        "(length==D('length'),length==D('length','Q'),hash(length)==hash(D('length','Q')))",
        "(length.is_number,length.is_positive,length.is_real,length.is_commutative)",
        "(length.free_symbols,D(1).free_symbols)",
        "length+length",
        "length-length",
        "-length",
        "length+time",
        "length+x",
        "length+1",
        "1-length",
        "length*length",
        "length*time",
        "length/time",
        "length/length",
        "2*length",
        "length*2",
        "length/2",
        "2/length",
        "x*length",
        "length*x",
        "x/length",
        "length/x",
        "length**2",
        "length**0",
        "M.sqrt(length)",
        "length**'a'",
        "length**M.pi",
        "M.Abs(length)",
        "D(('length',1,2))",
        "D(['length'])",
        "D({'length':'a'})",
        "D('length',1)",
        'length.subs(M.Symbol("length"),x)',
    ],
)
def test_dimension_core_matches_sympy(code):
    assert run(sympy_bela, code) == run(sympy, code)
