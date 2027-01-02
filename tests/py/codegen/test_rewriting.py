"""sympy.codegen.rewriting against SymPy: create_expand_pow_optimization,
FuncMinusOneOptim and the optimize() protocol (priorities, cost
functions, cheapest, user exceptions)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from relational_display import assert_relational_display


def rewriting(lib):
    return importlib.import_module(f"{lib.__name__}.codegen.rewriting")


@pytest.mark.parametrize(
    "expression",
    [
        "x**5+x**3",
        "x**-3+y**2",
        "sin(x)**3+x**2",
        "x**Rational(3,2)",
        "Pow(x, 0, evaluate=False)",
        "Pow(x, 1, evaluate=False)",
    ],
)
def test_factory_returns_independent_callable_optimizations(expression):
    results = []
    for lib in (sympy, sympy_bela):
        expr = lib.sympify(expression)
        opts = [
            rewriting(lib).create_expand_pow_optimization(limit) for limit in (2, 4)
        ]
        results.append([str(opt(expr)) for opt in opts + opts[:1]])
    assert results[0] == results[1]


def test_explicit_predicate_results_and_exceptions():
    results = []
    for lib in (sympy, sympy_bela):
        opt = rewriting(lib).create_expand_pow_optimization(
            3, base_req=lambda base: not base.is_Function
        )
        x = lib.Symbol("x")
        assert opt.query(x) is False
        assert opt.query(x ** lib.Rational(3, 2)) is False
        results.append(str(opt((x + 1) ** 2 + lib.sin(x) ** 2)))
        error = RuntimeError("predicate failed")

        def broken(base, error=error):
            raise error

        with pytest.raises(RuntimeError) as caught:
            rewriting(lib).create_expand_pow_optimization(3, base_req=broken).query(
                x**2
            )
        assert caught.value is error
    assert results[0] == results[1]


@pytest.mark.parametrize(
    "expression",
    ["x", "1", "x**Rational(1,2)", "x**Rational(-1,2)", "x**Float(0.5)", "x**a"],
)
def test_returned_value_function_errors(expression):
    errors = []
    for lib in (sympy, sympy_bela):
        with pytest.raises(Exception) as caught:
            rewriting(lib).create_expand_pow_optimization(3).value(
                lib.sympify(expression)
            )
        errors.append((type(caught.value).__name__, str(caught.value)))
    assert_relational_display(errors[1], errors[0])


def test_enormous_integer_expansion_does_not_silently_become_one():
    errors = []
    for lib in (sympy, sympy_bela):
        n = 10**30
        with pytest.raises(OverflowError) as caught:
            rewriting(lib).create_expand_pow_optimization(n)(lib.Symbol("x") ** n)
        errors.append(str(caught.value))
    assert errors[0] == errors[1]


@pytest.mark.parametrize("opportunistic", [True, False])
@pytest.mark.parametrize(
    "expression", ["exp(x)-1", "2*exp(x)-1", "exp(x)+exp(y)-2", "x+exp(x)"]
)
def test_minus_one_rewriting(expression, opportunistic):
    outputs = []
    for lib in (sympy, sympy_bela):
        functions = importlib.import_module(lib.__name__ + ".codegen.cfunctions")
        opt = rewriting(lib).FuncMinusOneOptim(lib.exp, functions.expm1, opportunistic)
        outputs.append(str(opt.replace_in_Add(lib.sympify(expression))))
    assert outputs[0] == outputs[1]


def test_optimize_applies_by_descending_priority_stably():
    from sympy_bela.sympy.codegen.rewriting import optimize

    class Optim:
        cost_function = None

        def __init__(self, name, priority):
            self.name, self.priority = name, priority

        def __call__(self, expression):
            return expression + [self.name]

    def optimizations():
        for name, priority in [("a", 1), ("b", 2), ("c", 1)]:
            yield Optim(name, priority)

    assert optimize([], optimizations()) == ["b", "a", "c"]


def test_cost_function_exception_propagates():
    from sympy_bela.sympy.codegen.rewriting import optimize

    error = RuntimeError("cost sentinel")

    class Optim:
        priority = 1

        def __call__(self, expression):
            return expression

        @property
        def cost_function(self):
            raise error

    with pytest.raises(RuntimeError) as caught:
        optimize(object(), [Optim()])
    assert caught.value is error


def test_priority_comparison_exception_identity():
    from sympy_bela.sympy.codegen.rewriting import optimize

    error = RuntimeError("comparison sentinel")

    class Priority:
        def __lt__(self, other):
            raise error

    class Optim:
        priority = Priority()

    with pytest.raises(RuntimeError) as caught:
        optimize(1, [Optim(), Optim()])
    assert caught.value is error


def test_cheapest_and_reentrant_optimization():
    from sympy_bela.sympy.codegen.rewriting import optimize

    original = object()
    replacement = object()

    class Optim:
        priority = 1
        cost_function = object()

        def __call__(self, expression):
            assert expression is original
            assert optimize(expression, []) is expression
            return replacement

        def cheapest(self, old, new):
            assert (old, new) == (original, replacement)
            return old

    assert optimize(original, [Optim()]) is original


def test_sqrtm1_rewrite_preserves_digits_in_a_lorentz_ratio():
    s = sympy_bela
    rw = rewriting(s)
    x = s.Symbol("x", real=True)
    e = 51 * (s.sqrt(1 + 408 * x**3 / 103 + 4 * x**6 / 10609) - 1) / x**3
    stable = rw.optimize(e, [rw.sqrtm1_opt])
    f = s.lambdify(x, stable, "math")
    for point in (s.Rational(1, 10**9), -s.Rational(1, 10**6), s.Integer(1)):
        # At 60 digits the original subtraction still retains at least
        # 30 digits, even at the closest test point to the cancellation.
        exact = float(e.subs(x, point).evalf(60))
        assert f(float(point)) == pytest.approx(exact, rel=3e-15)
