"""Interval arithmetic, the experimental lambdifier, textplot and the
plot-argument utilities against SymPy's own."""

import importlib
import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from inequality_display import display_expected


def run(module, code):
    ns = {
        "m": module,
        "im": importlib.import_module(module.__name__ + ".plotting.intervalmath"),
        "el": importlib.import_module(
            module.__name__ + ".plotting.experimental_lambdify"
        ),
        "tp": importlib.import_module(module.__name__ + ".plotting.textplot"),
        "pu": importlib.import_module(module.__name__ + ".plotting.utils"),
        "se": importlib.import_module(module.__name__ + ".plotting.series"),
        "pl": importlib.import_module(module.__name__ + ".plotting.plot"),
        "pi_": importlib.import_module(module.__name__ + ".plotting.plot_implicit"),
    }
    ns["i"] = ns["im"].interval
    ns["np"] = pytest.importorskip("numpy")
    ns["x"], ns["y"] = module.symbols("x y")
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            value = eval(code, ns)
        return repr(value)
    except Exception as e:  # noqa: BLE001 - exception parity with SymPy
        return f"ERR {type(e).__name__}: {e}"


CASES = [
    # construction, printing, attributes
    "i(1, 2), str(i(3, -1.5)), i(2).width, i(1, 4).mid, i(i(1, 2)).end",
    "i(1, 2, 3)",
    "i(float('inf'), float('nan')), i(-0.0, 0), i(1, 2, is_valid=None).is_valid",
    "hash(i(1, 2)) == hash(i(1.0, 2.0))",
    # comparisons
    "[i(1, 2) < 3, i(1, 2) < 1.5, i(1, 2) > 0, i(1, 2) <= 2, i(1, 2) >= 2]",
    "[i(1, 2) < i(3, 4), i(1, 2) > i(3, 4), i(1, 2) <= i(2, 4), i(1, 3) >= i(2, 4)]",
    "[i(1, 2) == i(1, 2), i(1, 2) == i(3, 4), i(1, 3) == i(2, 4), i(2) == 2, i(1, 3) == 2]",
    "[i(1, 2) != i(1, 2), i(1, 2) != 5, i(1, 2) != 1.5, i(1, 2, is_valid=False) == i(1, 2)]",
    "i(1, 2) >= 'a', 1.5 in i(1, 2), i(1, 2) in i(0, 3)",
    # arithmetic
    "[i(1, 2) + 1, 1 + i(1, 2), i(1, 2) + i(3, 4), i(1, 2, is_valid=None) + 2]",
    "[i(1, 2) - 1, 1 - i(1, 2), i(1, 2) - i(3, 4), -i(1, 2)]",
    "[i(-1, 2) * i(3, 4), 2 * i(1, 2), i(1, 2, is_valid=False) * i(1, 2)]",
    "[(i(1, 2) * i(1, 2, is_valid=None)).is_valid]",
    "[i(1, 2) / 2, i(1, 2) / 0, i(1, 2) / i(3, 4), i(1, 2) / i(-1, 1), 1 / i(2, 4)]",
    "[i(1, 2) / i(-4, -3), (i(1, 2, is_valid=False) / 2).is_valid]",
    "[i(1, 2) ** 2, i(-1, 2) ** 2, i(-2, -1) ** 3, i(1, 2) ** -1, i(4, 9) ** 0.5]",
    "[i(-1, 1) ** (1.0 / 3), i(-8, 64) ** (2.0 / 3), i(-1, 1) ** 0.5, i(-2, -1) ** 0.5]",
    "[2 ** i(1, 2), (-3) ** i(1, 2), (-8) ** i(1.0 / 3, 1.0 / 3), i(1, 2) ** i(1, 2)]",
    # lib_interval
    "[im.exp(i(1, 2)), im.exp(1), im.log(i(1, 2)), im.log(i(-1, 2)), im.log(-1), im.log10(i(1, 100))]",
    "[im.sin(i(0, 1)), im.sin(i(0, 3)), im.sin(i(0, 10)), im.sin(i(-4, -2)), im.sin(1)]",
    "[im.cos(i(0, 1)), im.cos(i(0, 4)), im.cos(i(0, 10)), im.cos(1), im.cos(i(1, float('inf')))]",
    "[im.tan(i(0, 1)), im.sqrt(i(1, 4)), im.sqrt(i(-1, 4)), im.sqrt(-1), im.sqrt(4)]",
    "[im.Abs(i(-3, 2)), im.Abs(i(-3, -2)), im.Abs(-2), im.atan(i(0, 1))]",
    "[im.imin(i(1, 2), 0, i(-1, 5)), im.imax(i(1, 2), 3), im.imin(i(1, 2, is_valid=False)), im.imin('a')]",
    "[im.sinh(i(0, 1)), im.cosh(i(-1, 2)), im.cosh(i(1, 2)), im.tanh(1)]",
    "[im.asin(i(0, 0.5)), im.asin(i(-2, 0)), im.asin(2), im.acos(i(0, 1)), im.asin('a')]",
    "[im.ceil(i(0.5, 0.7)), im.ceil(i(0.5, 1.5)), im.floor(1.5), im.floor('a')]",
    "[im.acosh(i(1, 2)), im.acosh(i(0, 2)), im.asinh(i(0, 1)), im.atanh(i(-0.5, 0.5)), im.atanh(1)]",
    "[im.And((True, True), (None, True)), im.Or((False, True), (None, None)), im.And((True, False))]",
    "im.exp('a')",
    # intervalMembership
    "[(i(1, 2) < 3) & (i(1, 2) > 5), (i(1, 2) < 3) | (i(1, 2) > 5), ~(i(1, 2) < 1.5)]",
    "[(i(1, 2) < 3) ^ (i(1, 2) < 4), list(i(1, 2) < 3), (i(1, 2) < 3)[-1]]",
    "(i(1, 2) < 3)[2]",
    "(i(1, 2) < 3) & True",
    # experimental_lambdify
    "el.experimental_lambdify([x, y], (x - 1)**2 + y**2 < 2)(i(-0.1, 0.1), i(-0.1, 0.1))",
    "el.experimental_lambdify([x], m.sin(x) + m.pi, use_interval=True)(i(0, 1))",
    "el.experimental_lambdify([x], m.Max(x, 2) + m.exp(x), use_interval=True)(i(0, 1))",
    "el.experimental_lambdify([x], m.sin(x) + m.E, use_python_math=True)(1.0)",
    "el.experimental_lambdify([x], m.gamma(x) + m.besselj(1, x), use_evalf=True, float_wrap_evalf=True).eval_str",
    "el.experimental_lambdify([x], m.Eq(x, 1) & m.Ne(x, 2), use_interval=True).eval_str",
    "el.experimental_lambdify([x + 1], x)",
    "el.Lambdifier([x], x).str2tree('sin(y*(y + 1.1) + (sin(y)))')",
    "el.Lambdifier.tree2str(('x + y*', ('sin(', 'z'), ') + 1'))",
    "el.Lambdifier.tree2str(iter(('f(', 'x', ')')))",
    # textplot
    "list(tp.textplot_str(m.sin(x) * x, 0, 15))",
    "list(tp.textplot_str(x**2 + 300, -2, 2, W=30, H=9))",
    "list(tp.textplot_str(m.Integer(5), 0, 1, W=10, H=5))",
    "list(tp.textplot_str(x + y, 0, 1))",
    # plot utilities
    "pu._unpack_args(*pu._plot_sympify((m.sin(x), (x, -10, 10), 'f1')))",
    "pu._check_arguments([m.cos(x), m.sin(x), 'test', {'a': 0}], 2, 1)",
    "pu._check_arguments([x, x**2], 1, 1)",
    "pu._check_arguments([(x, (x, 0, 1), 'a'), (x**2, (x, 1, 2))], 1, 1)",
    "pu._create_ranges({x, y}, [(x, 0, 5), (y, 0, 1)], 1)",
    "pu._create_ranges({x}, [(x, 0, 5), (x, 0, 1)], 2)",
    "len(pu.extract_solution(m.solveset(m.cos(10 * x)), 4))",
    # data series
    "str(se.LineOver1DRangeSeries(m.sin(x), (x, -5, 5)))",
    "str(se.LineOver1DRangeSeries(m.sqrt(x), (x, -5 + 2*m.I, 5 + 2*m.I), 'f', n=7))",
    "[a.tolist() for a in se.LineOver1DRangeSeries(m.sqrt(x), (x, -2, 2), n=5).get_data()]",
    "[a.tolist() for a in se.LineOver1DRangeSeries(m.log(x), (x, -2, 2), n=5, **{'return': 'arg'}).get_data()]",
    "[a.tolist() for a in se.LineOver1DRangeSeries(1/x, (x, -1, 1), n=6, detect_poles=True, steps=True).get_data()]",
    "[a.tolist() for a in se.LineOver1DRangeSeries(x, (x, 0, 4), n=3, exclude=[1.5]).get_data()]",
    "[a.tolist() for a in se.LineOver1DRangeSeries(m.floor(x), (x, 0.5, 4), n=4, xscale='log').get_data()]",
    "[a.tolist() for a in se.List2DSeries([1, 2, 3], [4, 5, 6], 'l').get_data()]",
    "se.List2DSeries([1, 2], [4])",
    "se.LineOver1DRangeSeries(x * y, (x, -1, 1))",
    "str(se.ImplicitSeries(x**2 + y**2 < 1, (x, -2, 2), (y, -2, 3)))",
    "[a.tolist() for a in se.ImplicitSeries(m.Eq(x, y), (x, -2, 2), (y, -2, 3), n=4).get_data()[:3]]",
    "(np.random.seed(0), [[(c.start, c.end) for c in r] for r in se.ImplicitSeries(x**2 + y**2 < 1, (x, -2, 2), (y, -2, 2), adaptive=True, depth=1).get_data()[0]])[1]",
    "(np.random.seed(1), len(se.ImplicitSeries(m.And(y > x, m.Eq(m.sin(x) + y, 1)), (x, -2, 2), (y, -2, 2), adaptive=True).get_data()[0]))[1]",
    "(np.random.seed(2), len(se.ImplicitSeries(m.besselj(1, x) > y, (x, -2, 2), (y, -2, 2), adaptive=True).get_data()[0]))[1]",
    "str(se.Parametric2DLineSeries(m.cos(x), m.sin(x), (x, 0, 3)))",
    "[a.tolist() for a in se.Parametric3DLineSeries(m.cos(x), m.sin(x), x, (x, 0, 3), n=4).get_data()]",
    "[a.tolist() for a in se.SurfaceOver2DRangeSeries(x * y, (x, 0, 3), (y, 1, 2), n=3).get_data()]",
    "str(se.ContourSeries(x * y, (x, 0, 3), (y, 1, 2)))",
    "[a.tolist() for a in se.ParametricSurfaceSeries(x, y, x * y, (x, 0, 3), (y, 1, 2), n=2).get_data()]",
    "str(pl.plot(x**2, (x, -2, 2), m.sin(x), show=False, backend='text'))",
    "str(pl.plot(x, x**2, show=False, backend='text', label=['a', 'b'], rendering_kw={'c': 1}))",
    "pl.plot(x, x**2, show=False, backend='text', label=['a', 'b', 'c'])",
    "str(pl.plot_parametric((m.cos(x), m.sin(x)), (x, 0, 1), show=False, backend='text'))",
    "str(pl.plot3d(x * y, (x, -1, 1), (y, 0, 2), show=False, backend='text'))",
    "str(pl.plot_contour(x * y, show=False, backend='text'))",
    "str(pl.plot3d_parametric_line(m.cos(x), m.sin(x), x, show=False, backend='text'))",
    "str(pl.plot3d_parametric_surface(x, y, x + y, (x, 0, 1), (y, 0, 1), show=False, backend='text'))",
    "str(pl.plot(m.Sum(1 / y**2, (y, 1, m.oo)) * x, show=False, backend='text')[0].expr)",
    "pl._process_summations(10, m.Sum(1 / y**2, (y, -m.oo, m.oo)), (x, 0, 1))",
    "pl.plot(x, show=False, backend='nope')",
    "pl.plot(x, show=False, backend=3)",
    "(lambda p: (str(p), p.xlim, p.ylim, str(p._series[0].line_color)))(pi_.plot_implicit(x**2 + y**2 - 1, show=False, backend='text'))",
    "str(pi_.plot_implicit(y > x, (x, -1, 1), show=False, backend='text'))",
    "str(pi_.plot_implicit(x - 1, x_var=x, show=False, backend='text'))",
    "pl.check_arguments([m.cos(x), m.sin(x)], 2, 1)",
    "pl.check_arguments([x**2, (x, 0, 1)], 1, 1)",
    "str(pl.plot(x, show=False, backend='text', xlim=(0, 1), ylim=(m.Integer(1), 2)).xlim)",
    "pl.plot(x, show=False, backend='text', xlim=(0, m.oo))",
    "se._set_discretization_points({'nb_of_points': 7, 'points': 3}, se.LineOver1DRangeSeries)",
]


@pytest.mark.parametrize("code", CASES)
def test_matches_sympy(code, sympy_reference):
    expected = sympy_reference.expected_value(
        ("plotting_helpers", code), lambda: run(sympy, code)
    )
    assert run(sympy_bela, code) == display_expected(__name__, expected)


def test_lambdifier_source_and_translation_tables():
    from sympy_bela.sympy.plotting.experimental_lambdify import Lambdifier

    x = sympy_bela.Symbol("x")
    translator = Lambdifier([x], x + 1)
    assert translator.eval_str == "lambda x0 : ( x0 + 1 )"
    assert translator(2) == 3
    translator.use_python_math = True
    assert translator.get_dict_str()["E"] == "math.e"
    assert translator.translate_str("E + I") == "E + 1j"
    translator.dict_str["I"] = "changed"
    assert translator.translate_str("I") == "1j"


def test_lambdifier_malformed_tree_raises():
    from sympy_bela.sympy.plotting.experimental_lambdify import Lambdifier

    translator = Lambdifier([], sympy_bela.S.Zero)
    for tree in ([], [1], ["x", "y", "z", "w"], ["x", []]):
        with pytest.raises(ValueError, match="^malformed expression tree$"):
            translator.tree2str(tree)


def test_free_symbols_and_indexed_precedence():
    from sympy_bela.sympy import Function, IndexedBase, symbols
    from sympy_bela.sympy.plotting import utils

    x, y = symbols("x y")
    for exprs, expected in (
        ([x + y], {x, y}),
        ([], set()),
        (
            [IndexedBase("a")[x], Function("f")(y)],
            {IndexedBase("a")[x], Function("f")(y)},
        ),
    ):
        assert utils._get_free_symbols(exprs) == expected


def test_is_range_and_unpack_args():
    from sympy_bela.sympy import Tuple, symbols
    from sympy_bela.sympy.plotting import utils

    x = symbols("x")
    range_ = Tuple(x, -1, 1)
    options = {"color": "red"}
    for value, expected in (
        (range_, True),
        ((x, -1, 1), False),
        (Tuple(x, x, 1), False),
        ("label", False),
    ):
        assert utils._is_range(value) is expected
    args = (x, range_, "first", options, "ignored", {}, None)
    assert utils._unpack_args(*args) == ([x], [range_], "first", options)
