"""The machinery of sympy.simplify.hyperexpand (Hyper_Function and
G_Function, the operators, devise_plan, reduce_order, the formula
collections, build_hypergeometric_formula), against SymPy."""

import importlib
import inspect
from types import SimpleNamespace

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Hyper_Function([2, a], [b])",
    "Hyper_Function([2, a], [b]).args",
    "Hyper_Function([2, a], [b])(z)",
    "Hyper_Function((S.Half, S('1/3'), S(-1)/2, -2), (1, 2)).build_invariants()",
    "Hyper_Function([-2, -3], [-1]).gamma",
    "Hyper_Function((S.Half, 1), (2, Rational(-2, 3)))._is_suitable_origin()",
    "Hyper_Function([1, 2], [3]).difficulty(Hyper_Function([2, 2], [3]))",
    "Hyper_Function([1, S.Half], [3]).difficulty(Hyper_Function([2, 2], [3]))",
    "G_Function([1, 3, 2, S(3)/2], [1 + y, y, 2, y + 3], [2], [y]).compute_buckets()",
    "G_Function([1], [2], [3], [4]).signature",
    "[str(o) for o in devise_plan(Hyper_Function((1, 2), ()), Hyper_Function((1, 2), ()), z)]",
    "[str(o) for o in devise_plan(Hyper_Function((2,), ()), Hyper_Function((1,), ()), z)]",
    "[str(o) for o in devise_plan(Hyper_Function((), (2,)), Hyper_Function((), (1,)), z)]",
    "[str(o) for o in devise_plan(Hyper_Function((1, S.Half), ()), Hyper_Function((2, S('3/2')), ()), z)]",
    "[str(o) for o in devise_plan(Hyper_Function((1, 3), ()), Hyper_Function((2, 2), ()), z)]",
    "[str(o) for o in devise_plan(Hyper_Function((1, -1), (2,)), Hyper_Function((3, -2), (4,)), z)]",
    "[o._poly for o in devise_plan(Hyper_Function((1, -1), (2,)), Hyper_Function((3, -2), (4,)), z)]",
    "devise_plan(Hyper_Function([2], [1]), Hyper_Function([2], [2]), z)",
    "[str(o) for o in devise_plan_meijer(G_Function([0], [], [0], []), G_Function([-1], [], [1], []), z)]",
    "[str(o) for o in devise_plan_meijer(G_Function([0], [], [0], []), G_Function([1], [], [1], []), z)]",
    "[str(o) for o in devise_plan_meijer(G_Function([0], [], [], []), G_Function([2], [], [], []), z)]",
    "[o._poly for o in devise_plan_meijer(G_Function([], [1], [], []), G_Function([], [2], [], []), z)]",
    "[str(o) for o in devise_plan_meijer(G_Function([], [], [1], []), G_Function([], [], [2], []), z)]",
    "[o._poly for o in devise_plan_meijer(G_Function([], [], [1], []), G_Function([], [], [2], []), z)]",
    "[str(o) for o in devise_plan_meijer(G_Function([1], [], [], []), G_Function([2], [], [], []), z)]",
    "[o._poly for o in devise_plan_meijer(G_Function([1], [], [], []), G_Function([2], [], [], []), z)]",
    "reduce_order(Hyper_Function((1, 2), (3, 4)))[0]",
    "[str(o) for o in reduce_order(Hyper_Function((2, 4), (3, 3)))[1]]",
    "reduce_order_meijer(G_Function([3, 4], [5, 6], [3, 4], [1, 2]))[0]",
    "reduce_order_meijer(G_Function([3, 4], [5, 6], [3, 4], [1, 8]))[0]",
    "reduce_order_meijer(G_Function([3, 4], [5, 6], [7, 5], [1, 5]))[0]",
    "[o._poly for o in reduce_order_meijer(G_Function([3, 4], [5, 6], [7, 5], [5, 3]))[1]]",
    "ReduceOrder(a + 3, a)._poly",
    "ReduceOrder.meijer_minus(3, 4)",
    "ReduceOrder.meijer_plus(a, a + 2)._poly",
    "ShiftA(a)._poly",
    "ShiftB(b)._poly",
    "UnShiftA((a, 2), (b, 3), 0, z)._poly",
    "UnShiftB((a, 2), (b, 3), 1, z)._poly",
    "MeijerShiftA(b)._poly",
    "MeijerShiftD(b)._poly",
    "MeijerUnShiftA([a], [3, 4], [b], [5, 6], 0, z)._poly",
    "MeijerUnShiftB([a], [3, 4], [b], [5, 6], 0, z)._poly",
    "MeijerUnShiftC([a], [3, 4], [b], [5, 6], 0, z)._poly",
    "MeijerUnShiftD([a], [3, 4], [b], [5, 6], 0, z)._poly",
    "ShiftA(a).apply(z**7, lambda f: f.diff(z))",
    "UnShiftA((1,), (), 0, z)",
    "Formula(Hyper_Function([a], [b]), z, hyper([a], [b], z), [a]).M",
    "Formula(Hyper_Function([a], [b]), z, hyper([a], [b], z), [a]).B",
    "FormulaCollection().lookup_origin(Hyper_Function((), ())).closed_form",
    "FormulaCollection().lookup_origin(Hyper_Function([1], ())).closed_form",
    "FormulaCollection().lookup_origin(Hyper_Function([S('1/4'), S('3/4 + 4')], [S.Half])).closed_form",
    "len(FormulaCollection().formulae)",
    "sorted(MeijerFormulaCollection().formulae)",
    "build_hypergeometric_formula(Hyper_Function([a, 2], [b])).M",
    "build_hypergeometric_formula(Hyper_Function([], [a, b])).M",
    "try_polynomial(Hyper_Function([-2, a], [b]), z)",
    "try_polynomial(Hyper_Function([-3], [2]), z)",
    "try_polynomial(Hyper_Function([-2, S.Half], [3]), z)",
    "try_polynomial(Hyper_Function([1], [0]), z)",
    "try_polynomial(Hyper_Function([1], [2]), z)",
    "try_shifted_sum(Hyper_Function([2], [3, S('3/2')]), z)[2]",
    "hyperexpand_special([a, b], [c], 1)",
    "make_simp(z)((z**2 - 1)/(z - 1))",
]


def run(M, c):
    he = __import__(M.__name__ + ".simplify.hyperexpand", fromlist=["*"])
    ns = public(M)
    ns.update(public(he))
    ns.update(zip("abcyz", M.symbols("a b c y z")))
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def module(lib):
    return importlib.import_module(lib.__name__ + ".simplify.hyperexpand")


@pytest.mark.parametrize("degree", range(7))
def test_polynomial_derivative_operator(degree):
    def run(lib):
        x, z = lib.symbols("x z")
        owner = module(lib).Operator()
        owner._poly = lib.Poly(sum((i + 1) * x**i for i in range(degree + 1)), x)
        result = owner.apply(z**7, lambda value: lib.diff(value, z))
        return str(lib.expand(result))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("mode", ["missing", "none", "empty", "uncallable", "constant"])
def test_operator_apply_errors_and_unused_callback(mode):
    def run(lib):
        owner = module(lib).Operator()
        if mode == "none":
            owner._poly = None
        elif mode != "missing":
            values = {"empty": [], "uncallable": [1, 2], "constant": [7]}[mode]
            owner._poly = SimpleNamespace(all_coeffs=lambda: values)
        try:
            return ("ok", owner.apply(3, None))
        except Exception as error:  # noqa: BLE001 - compare exact Source errors
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


def observe(value):
    if type(value) in (list, tuple):
        return type(value).__name__, tuple(map(observe, value))
    if hasattr(value, "_poly"):
        label = str(value)
        if " object at 0x" in label:
            label = None
        return (
            type(value).__name__,
            tuple(map(str, value._poly.all_coeffs())),
            str(value._poly.domain),
            label,
        )
    return type(value).__name__, str(value)


@pytest.mark.parametrize(
    "name", ("devise_plan", "devise_plan_meijer", "try_polynomial", "try_shifted_sum")
)
def test_plan_function_signatures(name):
    assert inspect.signature(getattr(module(sympy_bela), name)) == inspect.signature(
        getattr(module(sympy), name)
    )


@pytest.mark.parametrize(
    "tap,tbq,oap,obq",
    (
        ([2], [], [1], []),
        ([1], [], [2], []),
        ([3], [4], [2], [4]),
        ([2], [4], [2], [5]),
        ([2], [5], [2], [4]),
    ),
)
def test_plan_fields_and_execution(tap, tbq, oap, obq):
    ours, ref = module(sympy_bela), module(sympy)
    args = (
        ours.Hyper_Function(tap, tbq),
        ours.Hyper_Function(oap, obq),
        sympy_bela.Symbol("z"),
    )
    expected = ref.devise_plan(
        ref.Hyper_Function(tap, tbq), ref.Hyper_Function(oap, obq), sympy.Symbol("z")
    )
    ops = ours.devise_plan(*args)
    assert observe(ops) == observe(expected)
    for actual, reference in zip(ops, expected, strict=True):
        assert isinstance(actual, ours.Operator)
        assert isinstance(actual._poly, sympy_bela.Poly)
        z, zr = sympy_bela.Symbol("z"), sympy.Symbol("z")
        assert str(actual.apply(z**2, lambda e, z=z: z * e.diff(z))) == str(
            reference.apply(zr**2, lambda e, zr=zr: zr * e.diff(zr))
        )


@pytest.mark.parametrize(
    "ap,bq", (([1], [2]), ([2], [3]), ([3, "1/2"], [2, "3/2"]), (["1/2"], ["3/2"]))
)
def test_try_shifted_sum_fields(ap, bq):
    ours, ref = module(sympy_bela), module(sympy)
    args = (ours.Hyper_Function(ap, bq), sympy_bela.Symbol("z"))
    expected = ref.try_shifted_sum(ref.Hyper_Function(ap, bq), sympy.Symbol("z"))
    result = ours.try_shifted_sum(*args)
    assert observe(result) == observe(expected)
    if result is not None:
        assert isinstance(result[0], ours.Hyper_Function)
        assert isinstance(result[1], list)
        assert all(isinstance(op, ours.Operator) for op in result[1])
