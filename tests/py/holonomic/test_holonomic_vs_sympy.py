"""Holonomic functions, operators and sequences: live bela against SymPy
(printed forms, results and exception types)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome


def setup(ns):
    """The symbols, algebras and generators the cases use."""
    x, y, z, a = ns["symbols"]("x y z a")
    n = ns["symbols"]("n", integer=True)
    R, Dx = ns["DifferentialOperators"](ns["QQ"].old_poly_ring(x), "Dx")
    RZ, DZ = ns["DifferentialOperators"](ns["ZZ"].old_poly_ring(x), "Dx")
    S_, Sn = ns["RecurrenceOperators"](ns["QQ"].old_poly_ring(n), "Sn")
    ns.update(x=x, y=y, z=z, a=a, n=n, R=R, Dx=Dx, RZ=RZ, DZ=DZ, S_=S_, Sn=Sn)


CASES = [
    # operators and their algebras
    "str(R)",
    "str(RZ)",
    "str(S_)",
    "str(Dx*x)",
    "str((x*Dx*x + 1 - Dx**2)**2)",
    "str(DifferentialOperator([0, 1, x**2], R))",
    "str(Dx - x)",
    "str(x - Dx)",
    "str(-Dx + 3)",
    "str((Dx + x)/2)",
    "str(Dx**0)",
    "str(Dx**3)",
    "str(Sn*n)",
    "str(n*Sn*n + 1 - Sn**2*n)",
    "str(RecurrenceOperator([0, 1, n**2], S_))",
    "str((Sn + n)**3)",
    "(Dx + 1) == (1 + Dx)",
    "Dx == DifferentialOperator([0, 1], RZ)",
    "R == RZ",
    "(x**2 + 1)*Dx**2 == DifferentialOperator([0, 0, x**2 + 1], R)",
    "(Dx**2 + 1).order",
    "str(R.base)",
    "str((x**2*Dx**2 - 1).listofpoly)",
    "(x**2*Dx**2 + Dx).is_singular(0)",
    "(x**2*Dx**2 + Dx).is_singular(1)",
    "str(DifferentialOperator([x**2, 0, 0], R)**3)",
    # holonomic functions
    "str(HolonomicFunction(Dx - 1, x, 0, [1]))",
    "str(HolonomicFunction(Dx - 1, x))",
    "str(HolonomicFunction(-S(1)/2 + x*Dx, x, 0, {S(1)/2: [1]}))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]) + HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]) * HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]))",
    "str(HolonomicFunction(Dx - 1, x) - HolonomicFunction(Dx**2 + 1, x))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]) - HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]))",
    "str(-HolonomicFunction(Dx - 1, x))",
    "str(HolonomicFunction(Dx - 1, x) * 3)",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]) * 3)",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]) * x)",
    "str(HolonomicFunction(x*Dx - 1, x, 1, [2])**3)",
    "str(HolonomicFunction(x*Dx - 1, x)**S(1)/2)",
    "str(HolonomicFunction(Dx**2 + x, x, 0, [1, 0])**2)",
    "str(HolonomicFunction(Dx**2 + x, x)**-1)",
    "str(HolonomicFunction(DZ**2 + 1, x, 0, [0, 1]) + HolonomicFunction(Dx - 1, x, 0, [1]))",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [1, 0]).integrate((x, 0, x)))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).integrate((x, 0, x)))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).integrate(x))",
    "str(HolonomicFunction(Dx - 1, x).integrate(x, initcond=True))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).integrate((x, 0, 2)))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).integrate((x, 1, x)))",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).diff())",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).diff(x, 3))",
    "str(HolonomicFunction(x*Dx**2 + Dx, x, 0, [0, 1]).diff())",
    "str(HolonomicFunction(Dx, x, 0, [1]).diff())",
    "str(HolonomicFunction(Dx**2 + 1, x).diff(y))",
    "str(HolonomicFunction(Dx - 1, x).composition(x**2, 0, [1]))",
    "str(HolonomicFunction(Dx**2 + 1, x).composition(x**2 - 1, 1, [1, 0]))",
    "str(HolonomicFunction(Dx**2 + 1, x).composition(1/x))",
    "HolonomicFunction(x**2*Dx**3 + Dx, x).degree()",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).shift_x(2))",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).change_x(y))",
    "HolonomicFunction(Dx - 1, x, 0, {1: [1]}).is_singularics()",
    "HolonomicFunction(Dx - 1, x, 0, [1]).is_singularics()",
    "HolonomicFunction(Dx - 1, x).is_singularics()",
    "str(HolonomicFunction(x*Dx - 2, x, 0, {2: [1, 3]})._singularics_to_ord())",
    "str(HolonomicFunction(x**2*Dx**2 + x*Dx - 1, x)._indicial())",
    "str(HolonomicFunction(Dx - 1, x) == HolonomicFunction(Dx - 1, x, 0, [1]))",
    # sequences and series
    "str(HolonomicFunction((1 + x)*Dx**2 + Dx, x, 0, [0, 1]).to_sequence())",
    "str(HolonomicFunction(-S(1)/2 + x*Dx, x, 0, {S(1)/2: [1]}).to_sequence())",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).to_sequence(lb=False))",
    "str(HolonomicFunction(x**2*Dx**2 + x*Dx + (x**2 - 1), x, 0, [0, S(1)/2]).to_sequence())",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).series())",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).series(n=4, order=False))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).series(n=4, coefficient=True))",
    "str(HolonomicFunction(Dx**2 + 1, x, 1, [0, 1]).series(n=5))",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).to_hyper())",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).to_hyper(as_list=True))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).to_hyper())",
    "str(HolonomicFunction(x**2*Dx**2 + x*Dx + (x**2 - 1), x, 0, [0, S(1)/2]).to_expr())",
    "str(HolonomicFunction((1 + x)*Dx**3 + Dx**2, x, 0, [1, 1, 1]).to_expr())",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).to_meijerg())",
    "str(HolonomicFunction(Dx**2 + 2*x*Dx, x, 0, [0, 1]).to_hyper())",
    "str(HolonomicSequence(Sn - 1, [1]))",
    "str(HolonomicSequence(Sn - 1))",
    "str(HolonomicSequence(Sn - 1, 2))",
    "HolonomicSequence(Sn - 1, [1]) == HolonomicSequence(Sn - 1)",
    # conversions
    "str(expr_to_holonomic(exp(x)))",
    "str(expr_to_holonomic(exp(x)).change_ics(2))",
    "str(expr_to_holonomic(erfi(x)))",
    "str(expr_to_holonomic(Shi(x)))",
    "str(expr_to_holonomic(sinc(x)))",
    "str(expr_to_holonomic(x**3 + 2*x))",
    "str(expr_to_holonomic(1/(x**2 + 1)))",
    "str(expr_to_holonomic(sqrt(x)))",
    "str(expr_to_holonomic(5))",
    "str(expr_to_holonomic(exp(a*x), x=x))",
    "str(expr_to_holonomic(sin(x), initcond=False))",
    "str(expr_to_holonomic(sin(x), y0=[0, 1]))",
    "str(expr_to_holonomic(besselj(1, x)))",
    "str(expr_to_holonomic(exp(-x**2)*x))",
    "str(from_hyper(hyper([], [S(3)/2], x**2/4)))",
    "str(from_hyper(hyper([1, 2], [3], x)))",
    "str(from_meijerg(meijerg(([], []), ([S(1)/2], [0]), x**2/4)))",
    "str(from_meijerg(meijerg(([], []), ([0], []), x), initcond=False))",
    # numerics
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).evalf([0.1, 0.2, 0.3]))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).evalf([0.1, 0.2, 0.3], method='Euler'))",
    "str(HolonomicFunction(Dx - 1, x, 0, [1]).evalf(1))",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).evalf(1, derivatives=True))",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).evalf([0.5*I, 1 + 0.5*I], derivatives=True))",
    "str(HolonomicFunction(Dx**2 + 1, x, 0, [0, 1]).evalf(-0.3, h=0.1))",
    # errors
    "HolonomicFunction(x*Dx - 1, x, 0, [1]).evalf([0.1])",
    "HolonomicFunction(x*Dx - 1, x, 1, [1]).evalf([0.5, 0])",
    "HolonomicFunction(Dx**2 + 1, x, 0, [1]).evalf([0.1])",
    "HolonomicFunction(Dx**2 + x, x)**-2",
    "HolonomicFunction(Dx**2 + x*Dx + x, x, 0, [1, 0]).to_hyper()",
    "HolonomicFunction(Dx - 1, x) * sin(x)",
    "expr_to_holonomic(sin(x)*cos(y))",
    "HolonomicFunction(Dx - 1, x, 0, {-1: [1]}).integrate(x)",
    "HolonomicFunction(Dx - 1, x, 0, {S(1)/2: [1]}).integrate((x, 0, 1))",
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".holonomic")))
    ns.update(public(importlib.import_module(M.__name__ + ".holonomic.recurrence")))
    setup(ns)
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected


# expr_to_holonomic of each expression, then each operation on it (`g` is
# the holonomic function of sin(x) + x).
GRID_EXPRS = [
    "sin(x)",
    "cos(2*x)",
    "exp(3*x)",
    "log(x+1)",
    "x**2+1",
    "1/(x+2)",
    "sqrt(x+1)",
    "erf(x)",
    "sin(x)*exp(x)",
    "cos(x)**2",
    "x*sin(x)",
    "exp(-x)*x**2",
    "sinh(x)+x",
    "sin(x)/x",
    "atan(x)",
    "besselj(0,x)",
    "exp(x**2)",
    "(1+x)**Rational(1,3)",
    "x/(1-x)",
    "sin(x)+cos(x)",
    "Si(x)",
    "Ci(x)+log(x)",
    "exp(a*x)",
    "log(x)",
    "x**3*exp(x)",
    "cosh(x)*sinh(x)",
    "sqrt(1-x**2)",
    "erfc(x)*x",
    "exp(x)/(1+x)",
]

GRID_OPS = [
    "f",
    "f.series(n=5)",
    "f.to_sequence()",
    "f.diff()",
    "f.integrate(x)",
    "f*f",
    "f+g",
    "f.change_ics(1)",
    "f.to_expr()",
    "f.integrate((x,0,1))",
]


def run_grid(M, e, op):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".holonomic")))
    setup(ns)
    try:
        ns["f"] = eval(f"expr_to_holonomic({e})", ns)
        ns["g"] = eval("expr_to_holonomic(sin(x)+x)", ns)
        return str(eval(op, ns))
    except Exception as ex:  # noqa: BLE001 - compare the error
        return f"ERR {type(ex).__name__}: {ex}"


@pytest.mark.parametrize("op", GRID_OPS)
@pytest.mark.parametrize("e", GRID_EXPRS)
def test_grid_same_as_sympy(e, op, sympy_reference):
    case = f"grid {e} :: {op}"
    expected = expected_outcome(sympy_reference, case, lambda: run_grid(sympy, e, op))
    assert run_grid(sympy_bela, e, op) == expected
