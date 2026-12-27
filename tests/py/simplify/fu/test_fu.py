"""fu and its TR rules against SymPy: srepr of the same expression built and
simplified by each. Cases from SymPy's own sympy/simplify/tests/test_fu.py plus random
expressions."""

import importlib

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    ("", "fu(sin(x)**2, measure=lambda e: e.count_ops())"),
    ("", "fu(sin(x) / cos(x), measure=lambda e: -e.count_ops())"),
    ("", "fu(tan(x)**2 + 1, measure=lambda e: len(str(e)))"),
    (
        "i = symbols('i', integer=True)",
        "TR2i((cos(5) + 1) ** i * sin(5) ** (-i), half=True)",
    ),
    ("", "TR5(sin(x) ** (-2))"),
    ("", "TR6(cos(x) ** (-2))"),
    (
        "eq = (cos(2) * cos(3) + sin(2) * (cos(1) * sin(2) + cos(2) * sin(1))) * cos(5) + sin(1) * sin(5)",
        "TR10i(eq)",
    ),
    (
        "eq = (cos(2) * cos(3) + sin(2) * (cos(1) * sin(2) + cos(2) * sin(1))) * cos(5) + sin(1) * sin(5)",
        "TR10i(eq.expand())",
    ),
    ("eq = sin(x) ** 4 - cos(y) ** 2 + sin(y) ** 2 + 2 * cos(x) ** 2", "fu(eq)"),
    (
        "eq = sin(x) ** 4 - cos(y) ** 2 + sin(y) ** 2 + 2 * cos(x) ** 2\nexpr = Mul(*[cos(2 ** i) for i in range(10)])",
        "fu(expr)",
    ),
    (
        "eq = sin(x) ** 4 - cos(y) ** 2 + sin(y) ** 2 + 2 * cos(x) ** 2\nexpr = Mul(*[cos(2 ** i) for i in range(10)])",
        "fu((-14 * sin(x) ** 3 + 35 * sin(x) + 6 * sqrt(3) * cos(x) ** 3 + 9 * sqrt(3) * cos(x)) / (cos(2 * x) + 4))",
    ),
    (
        "e = cos(pi / 7) * cos(pi * Rational(2, 7)) * cos(pi * Rational(4, 7))",
        "TR8(TRmorrie(e))",
    ),
    (
        "e = cos(pi / 7) * cos(pi * Rational(2, 7)) * cos(pi * Rational(4, 7))",
        "TRmorrie(e)",
    ),
    (
        "e = cos(pi / 7) * cos(pi * Rational(2, 7)) * cos(pi * Rational(4, 7))\ne = Mul(*[cos(2 ** i * pi / 17) for i in range(1, 17)])",
        "TR8(TR3(TRmorrie(e)))",
    ),
    (
        "e = cos(pi / 7) * cos(pi * Rational(2, 7)) * cos(pi * Rational(4, 7))\ne = Mul(*[cos(2 ** i * pi / 17) for i in range(1, 17)])",
        "TR3(TRmorrie(e))",
    ),
    (
        "e = cos(pi / 7) * cos(pi * Rational(2, 7)) * cos(pi * Rational(4, 7))\ne = Mul(*[cos(2 ** i * pi / 17) for i in range(1, 17)])",
        "TRmorrie(e)",
    ),
    (
        "e = cos(pi / 7) * cos(pi * Rational(2, 7)) * cos(pi * Rational(4, 7))\ne = Mul(*[cos(2 ** i * pi / 17) for i in range(1, 17)])\neq = cos(x) / cos(x / 2)",
        "TRmorrie(eq)",
    ),
    (
        "e = cos(pi / 7) * cos(pi * Rational(2, 7)) * cos(pi * Rational(4, 7))\ne = Mul(*[cos(2 ** i * pi / 17) for i in range(1, 17)])\neq = cos(x) / cos(x / 2)\neq = cos(x / 2) * sin(x / 2) * cos(x) ** 3",
        "TRmorrie(eq)",
    ),
    (
        "ta, tb, tc = [tan(i) for i in (a, b, c)]\neq = (ta + tb) / (-ta * tb + 1) ** 2 * (-3 * ta - 3 * tc) / (2 * (ta * tc - 1))",
        "TR12i(eq.expand())",
    ),
    (
        "ta, tb, tc = [tan(i) for i in (a, b, c)]\neq = (ta + tb) / (-ta * tb + 1) ** 2 * (-3 * ta - 3 * tc) / (2 * (ta * tc - 1))\neq = (ta + cos(2)) / (-ta * tb + 1)",
        "TR12i(eq)",
    ),
    (
        "ta, tb, tc = [tan(i) for i in (a, b, c)]\neq = (ta + tb) / (-ta * tb + 1) ** 2 * (-3 * ta - 3 * tc) / (2 * (ta * tc - 1))\neq = (ta + cos(2)) / (-ta * tb + 1)\neq = (ta + tb + 2) ** 2 / (-ta * tb + 1)",
        "TR12i(eq)",
    ),
    (
        "ta, tb, tc = [tan(i) for i in (a, b, c)]\neq = (ta + tb) / (-ta * tb + 1) ** 2 * (-3 * ta - 3 * tc) / (2 * (ta * tc - 1))\neq = (ta + cos(2)) / (-ta * tb + 1)\neq = (ta + tb + 2) ** 2 / (-ta * tb + 1)\neq = ta / (-ta * tb + 1)",
        "TR12i(eq)",
    ),
    (
        "ta, tb, tc = [tan(i) for i in (a, b, c)]\neq = (ta + tb) / (-ta * tb + 1) ** 2 * (-3 * ta - 3 * tc) / (2 * (ta * tc - 1))\neq = (ta + cos(2)) / (-ta * tb + 1)\neq = (ta + tb + 2) ** 2 / (-ta * tb + 1)\neq = ta / (-ta * tb + 1)\neq = ((ta + tb) * (a + 1)).expand() ** 2 / (ta * tb - 1)",
        "TR12i(eq)",
    ),
    ("eq = (cos(x) - 1) * (cos(x) + 1)\nans = -sin(x) ** 2", "TR14(eq)"),
    ("eq = (cos(x) - 1) * (cos(x) + 1)\nans = -sin(x) ** 2", "TR14(1 / eq)"),
    (
        "eq = (cos(x) - 1) * (cos(x) + 1)\nans = -sin(x) ** 2\neq = (cos(x) - 1) ** y * (cos(x) + 1) ** y",
        "TR14(eq)",
    ),
    (
        "eq = (cos(x) - 1) * (cos(x) + 1)\nans = -sin(x) ** 2\neq = (cos(x) - 1) ** y * (cos(x) + 1) ** y\neq = (cos(x) - 2) ** y * (cos(x) + 1)",
        "TR14(eq)",
    ),
    (
        "eq = (cos(x) - 1) * (cos(x) + 1)\nans = -sin(x) ** 2\neq = (cos(x) - 1) ** y * (cos(x) + 1) ** y\neq = (cos(x) - 2) ** y * (cos(x) + 1)\neq = (tan(x) - 2) ** 2 * (cos(x) + 1)",
        "TR14(eq)",
    ),
    (
        "eq = (cos(x) - 1) * (cos(x) + 1)\nans = -sin(x) ** 2\neq = (cos(x) - 1) ** y * (cos(x) + 1) ** y\neq = (cos(x) - 2) ** y * (cos(x) + 1)\neq = (tan(x) - 2) ** 2 * (cos(x) + 1)\ni = symbols('i', integer=True)\neq = (cos(x) - 1) ** (i + 1) * (cos(x) + 1) ** i",
        "TR14(eq)",
    ),
    (
        "",
        "TR5(S(1)/2*sec(x + pi/2) + 3*cot(x + -y)*cot(y) + S(1)/2*sec(p)*cot(3*x)**3*csc(-1*y))",
    ),
    ("", "TR7(cos(x)**-1*cos(2*x)*cos(2*x) + 3*cos(y)**-1)"),
    (
        "",
        "TR13((sqrt(2)*csc(y) + sqrt(3)*cot(x)**4*sec(2*x + y) + S(1)/2*csc(-1*y)**2*sec(x - y)*sin(x))/(3*sec(x)**-1*sin(x/2)*cos(y)**2 + 1))",
    ),
    ("", "fu((x*cos(x)**3*cosh(y))/(sqrt(2)*cosh(x + pi/2)*cosh(x)**3 + x))"),
    ("", "TRmorrie(S(1)/2*cos(y)**2*sec(x + pi/4)**2 + 3*csc(3*x)*tan(y))"),
    ("", "TR1(x*cos(2*x + y) + S(1)/2*cos(pi/5)**-1*sin(3*x)**4*cos(y))"),
    (
        "",
        "fu(-cos(-1*x) + S(1)/2*csc(2*x + y)**-2 + sin(3*y)*cos(x + 2*y) + cot(-1*x)**2)",
    ),
    ("", "TR8(-csc(y)**2 + sqrt(3)*cos(S(1)/2*y))"),
    ("", "fu(cos(2*x + y)*cos(x)*sin(q) + 3*sin(x/2)**4*cos(y))"),
    (
        "",
        "TR0((S(1)/2*sinh(3*y)**-2*cos(x - y)**2 + -exp(pi/7)**2 + sqrt(2)*cos(y)*exp(x - y)**2)/(sin(2*pi/7)**3*cos(x + pi) + 1))",
    ),
    (
        "",
        "TRpower((3*sin(2*x) + sqrt(2)*sin(2*y)**3*exp(x + pi/2)**2)/(exp(x - y) + 1))",
    ),
    ("", "fu(-cos(2*x + y)*cos(2*x) + sin(y)*cos(x))"),
    ("", "_TR11(csc(x)**2 + -cot(x)**-1*cos(y)**-2)"),
    ("", "TR10(sinh(y) + x*sinh(y)*tanh(y) + 2*exp(x)**4)"),
    ("", "_TR11(tan(y)**-1*cot(x)**-1 + 3*csc(pi/5) + sqrt(2)*csc(x + y))"),
    ("", "L(cos(x)**4 + 2*sin(x - y) + sinh(2*x + y) + 2)"),
    ("", "TRpower(2*cos(3*x)*sin(y))"),
    ("", "fu(cot(x + pi/3) + 1)"),
    (
        "",
        "fu((sqrt(3)*sin(-1*x)*cos(y) + sqrt(2)*cos(y)**-1*cos(y)*sin(x) + 1)/(sqrt(2)*sin(x)**2*sin(S(1)/2*y) + 1))",
    ),
    ("", "fu(x*cos(y)*cos(y) + 3*cot(2*y)**2*tan(y))"),
    ("", "TR1(sqrt(3)*exp(y) + sqrt(3)*tanh(x + -y) + 1)"),
    ("", "TRmorrie(sin(2*x + y)**3 + sin(3*x)**3 + S(1)/2*sinh(y)*sinh(p)*cos(x))"),
    ("", "fu(sin(x + pi)*sin(x) + S(1)/2*cos(2*x))"),
    ("", "TR12(sinh(2*pi/7)*sinh(x) + 2)"),
    ("", "fu(sqrt(3)*sin(2*x + y)*sin(x)*cos(3*y) + x*cos(y) + sqrt(2)*cos(x) + 1)"),
    ("", "TR10(S(1)/2*cosh(x)**2*cos(2*x + y)*sin(y) + sqrt(3)*sinh(x) + -1)"),
    ("", "fu((2*sec(x)*tan(y)**-1 + 2*sin(2*y) + 2*tan(x))/(2*cot(pi/7) + x))"),
    ("", "TR12i(S(1)/2*cos(y)**2*cos(3*y) + x*sin(x)*cos(2*x + y)*sin(-1*x) + 2)"),
    ("", "TR5(x*cos(q)**2)"),
    (
        "",
        "TR11(S(1)/2*cos(pi/5)*cos(S(1)/2*x) + cos(-1*y)**3*cos(y)**4 + sin(x)**3*cos(x + pi/3))",
    ),
    (
        "",
        "fu(S(1)/2*sin(y)*sin(-1*y)**-2*sin(y) + sin(x)**2 + sqrt(3)*sin(S(1)/2*y)**3)",
    ),
    ("", "fu(2*cos(x) + 3*exp(-1*y)*exp(x + pi)**2)"),
    ("", "TR3(sin(2*x + y)*sin(x))"),
    ("", "fu(cos(pi/7)**3 + 2*cos(x + pi/2)*cos(pi/5)**-1 + 2*sec(y))"),
    (
        "",
        "TR14((-sin(q)**2 + sin(x) + cos(x + -y)**2)/(2*cos(x - y)**3*cos(y)*cos(2*y)**-2 + x))",
    ),
    ("", "fu(2*sin(x)**2*cos(x)**-1 + sqrt(3)*cos(2*x + y)**4*cos(-1*x)**-2)"),
    ("", "TR8(x*cos(x)**-2 + sin(-1*x) + cos(p)*cos(x + pi/3) + x)"),
    (
        "",
        "fu(-csc(x/2)*cot(x) + sqrt(2)*cot(x) + sqrt(2)*cos(x)*sin(3*y)**3*sin(x)**-2)",
    ),
    (
        "",
        "L((sin(pi/5) + S(1)/2*cos(y)**3*sin(x)*cos(pi/5) + -cos(y)*sin(y)*cos(3*x))/(-sin(q)**3*cos(-1*x) + 1))",
    ),
    ("", "L((sqrt(3)*tan(y)**-1 + 3*csc(x)*cot(-1*x) + 2)/(sin(x)*sec(x)**-2 + x))"),
    (
        "",
        "TR4((S(1)/2*sinh(-1*x) + 3*exp(x + y) + sqrt(3)*sinh(y)*exp(y)**3)/(x*sin(x + y) + x))",
    ),
    (
        "",
        "fu((S(1)/2*cot(x)*sin(x)*cos(-1*y) + 3*cot(y)**2*sin(x + pi/3)**4 + x*cos(y)*sec(y))**2)",
    ),
    (
        "",
        "TR3(2*sin(S(1)/2*y) + sqrt(2)*sin(x + pi) + sin(S(1)/2*x)*cos(y)*cos(x + pi/3)**2)",
    ),
    ("", "TR11(sqrt(2)*cos(p) + cos(x) + S(1)/2*cosh(y)**3*sin(x + pi/3)**-1)"),
    ("", "fu(sqrt(2)*sinh(x + y) + x*sinh(x/2) + -2)"),
    (
        "",
        "TR12((S(1)/2*cos(x + y)**-1*sin(-1*y) + sqrt(3)*sin(x + pi/2) + x*cos(2*x))/(sin(x)*cos(x + pi/4)**4 + x))",
    ),
    (
        "",
        "TRmorrie(sin(x)**2*sec(pi/7)*cos(2*x + y)**-1 + -cos(y)*csc(x) + S(1)/2*tan(y)**2*tan(x) + -1)",
    ),
    ("", "TRmorrie(sqrt(2)*csc(x - y)**2)"),
    (
        "",
        "TR9((sqrt(2)*cos(x) + 3*exp(2*pi/7)**-1*exp(x) + -cos(p) + S(1)/2*cos(pi/7)**3*cos(y)**-2)**2)",
    ),
    ("", "TR8(cos(x/2)*cos(y) + -cos(-1*y) + x*cos(q) + x*cos(x + pi/2) + -2)"),
    ("", "fu(-sin(x)**3*cos(2*x))"),
    (
        "",
        "TR4((-sin(x)**-1*sin(x)**2*sin(x + pi/4) + 3*cos(3*x)*cos(x/2)*cos(y) + -1)/(cos(y) + -1))",
    ),
    ("", "TR1(sqrt(2)*sinh(x) + 2*coth(y)**-1 + S(1)/2*exp(x) + 2)"),
    ("", "TR2(cos(pi/5))"),
    ("", "fu(sin(y)**4*sin(3*x) + x*csc(x)**-1*sin(x - y))"),
    ("", "fu(-cos(2*x)*exp(x)**4 + sin(x) + sqrt(3)*sin(y) + exp(y)**2)"),
    ("", "TR4(sqrt(3)*cosh(q)*coth(x) + tanh(x))"),
    ("", "TR8((-cos(S(1)/2*x) + cos(S(1)/2*x) + 1)/(sqrt(2)*sin(x)*sin(2*pi/7) + -1))"),
    ("", "TR10(S(1)/2*coth(x)*exp(y)*coth(x + pi/3) + 2*exp(p)**-1*tanh(x))"),
    ("", "TR22(cos(x + pi/4)**-2*sin(x) + cos(y) + x*cos(x)**3)"),
    ("", "fu((sqrt(2)*csc(y)**2 + 1)/(-tan(x) + -1))"),
    (
        "",
        "fu((-sin(y)*sin(y)**3*sin(S(1)/2*y) + 2*cos(x)*sin(x) + -2)/(sqrt(3)*cos(x + pi/4) + 1))",
    ),
    ("", "fu(-cos(pi/5)**-1*sin(y) + x*cos(y) + 3*sin(y))"),
    ("", "fu(2*csc(3*y)**2 + x*sin(x + pi/2))"),
    ("", "TR5(3*cos(3*y)**2 + cos(x)**-1*sin(2*x) + sqrt(3)*cos(x)**2 + x)"),
    ("", "fu((sqrt(2)*exp(x)*cosh(2*x))/(sin(pi/7) + 1))"),
    ("", "fu(sin(3*y) + -1)"),
    ("", "TR10i(S(1)/2*coth(x - y)*coth(-1*x)**2 + sqrt(3)*sinh(x)**2*sinh(y))"),
    (
        "",
        "TR5(sinh(3*x)*tanh(y)**3*sinh(2*pi/7)**2 + 2*tanh(x)*tanh(y)**2 + 3*tanh(x)*coth(x + pi) + -1)",
    ),
    ("", "TR13(x*sin(y)**3 + cos(-1*x)*cos(y)*sin(q) + sqrt(2)*cos(y)*sin(x))"),
    ("", "TR6((sqrt(3)*cosh(y) + cosh(x)*sinh(3*y) + -1)/(S(1)/2*exp(y)**2 + -1))"),
    (
        "",
        "TRmorrie(S(1)/2*tanh(S(1)/2*y)**2*exp(x + pi/3) + sqrt(3)*cosh(x)*coth(x + pi/3) + 2*coth(y)**4)",
    ),
    ("", "fu(x*cosh(y) + sqrt(3)*exp(y)*cosh(y) + cosh(3*x)**4*sinh(x + y)**2)"),
    ("", "TR2i(3*cot(x)*tan(-1*y)*sec(3*y) + S(1)/2*csc(x/2)**2)"),
    ("", "TR15(S(1)/2*tan(x + pi/2)**-2 + 1)"),
    ("", "TR14(x*tan(2*x)*cot(x) + sqrt(2)*cos(x + pi/4))"),
    ("", "TR4(sqrt(3)*tan(2*x)*cos(3*x)**-2*tan(y) + S(1)/2*tan(y))"),
    ("", "fu(x*exp(3*y) + 3*sin(x + pi/2)**3*sinh(x)*cos(x) + sinh(y)**-1 + x)"),
    ("", "TR16(cos(pi/5)**-1*sin(-1*x) + 2*sin(x + pi/3) + 2)"),
    ("", "TR10(sqrt(2)*csc(2*y)*sec(pi/5) + sqrt(2)*sin(x)*csc(x)*csc(x) + -1)"),
    ("", "TR10i(S(1)/2*sin(x) + -1)"),
    ("", "TR10i(-cosh(x + 2*y) + 2*sin(x) + sin(x) + x*exp(2*x))"),
    ("", "fu(x*sin(2*x) + -sin(y))"),
    (
        "",
        "fu((sqrt(2)*sinh(q)*tanh(S(1)/2*y) + S(1)/2*tanh(p) + sinh(x)*sinh(x - y) + x*sinh(x)**2)**2)",
    ),
    (
        "",
        "TR14(sqrt(3)*exp(y)*sinh(y) + 2*exp(2*pi/7)**-2 + 2*sinh(x + pi/2) + sqrt(3)*cosh(x)**-2*sin(x - y))",
    ),
    ("", "TR10i((tanh(x + pi/2)**3 + exp(y) + 3*coth(x + pi/3))/(exp(2*x + y) + -1))"),
    ("", "fu(sin(x - y) + cos(x))"),
    ("", "TR12(exp(y)**-2*exp(y) + sqrt(3)*sin(x)*cosh(x)**2)"),
    ("", "TR5(sqrt(2)*sinh(y)*cos(x)**2*sinh(x) + sqrt(2)*cosh(S(1)/2*x)*sinh(p))"),
    ("", "TR12(sin(x) + sin(y)**4*sin(y) + 3*sin(x)*sin(-1*x)**3)"),
    ("", "fu(-sin(y))"),
    (
        "",
        "TR12i(((-sin(x)**2 + sqrt(2)*sin(x)**4 + sin(x)**2)/(x*cos(y)**-1*cos(2*x + y)**3 + -1))**2)",
    ),
    ("", "TR14(-cos(-1*y)**-2 + sinh(S(1)/2*x)*sin(q))"),
    ("", "TR4(2*sin(S(1)/2*y)**3*sin(x + pi/2) + sin(x + pi/4))"),
    ("", "TR11((x*cos(x)**3*sin(p)**4 + -sin(-1*y)*sin(2*x + y))**2)"),
    ("", "TR10i(sqrt(3)*cos(x + y) + x*sin(x)**3*cos(x)**-2*cos(y))"),
    (
        "",
        "TR14(cos(y)**-2 + sqrt(2)*cos(2*x)**3 + sin(x + 2*y)*cos(3*x)*sin(2*x)**3 + sin(x)**3)",
    ),
    (
        "",
        "TR2i(cot(S(1)/2*y)*sin(2*x + y) + sqrt(2)*tan(x - y)*csc(x) + sqrt(2)*cot(x/2) + cos(-1*x)*sec(x))",
    ),
    ("", "fu(sinh(pi/7)*exp(-1*x)**-1 + coth(x + pi/4)*sinh(2*x + y) + 1)"),
    (
        "",
        "TR1(2*coth(x + pi/3)*tanh(x + pi/2)*tanh(x + pi/2) + sqrt(3)*coth(x + y)**4)",
    ),
    ("", "TR11(cos(S(1)/2*x)*sin(q))"),
    ("", "TR12i(S(1)/2*sin(y) + x)"),
    ("", "TR15((sqrt(3)*sinh(y)**-1*exp(x + 2*y))/(S(1)/2*exp(x + pi/2)**2 + 1))"),
    ("", "fu(2*sec(3*x)**-2*sec(x) + 3*cos(q))"),
    (
        "",
        "fu((cos(3*y)*sin(2*pi/7) + sin(S(1)/2*y)*cos(x) + 1)/(S(1)/2*cos(y)**-1*sin(S(1)/2*y) + -1))",
    ),
    ("", "TR12i(sin(y)*cot(S(1)/2*x)*sec(y)**2 + cot(3*x)**2*cot(S(1)/2*y)**-1 + 2)"),
    ("", "TR22(sqrt(2)*sin(x))"),
    (
        "",
        "TR12(sqrt(2)*sin(x)**-1*cos(x + pi/2)**-2*sin(y) + S(1)/2*sin(S(1)/2*y)*cos(3*y)**-1)",
    ),
    ("", "TR10(S(1)/2*cos(x)*cos(x)**2)"),
    ("", "fu(x*cos(y)**2*sin(-1*y))"),
    ("", "fu(2*cosh(x)**2 + exp(2*x + y))"),
    ("", "TR10(2*cos(p)**3 + 3*cos(x)**3)"),
    ("", "fu(sqrt(2)*cos(x)**2*sin(y)*cosh(x))"),
    (
        "",
        "TR3(cosh(x)**4 + S(1)/2*cos(x + pi/4)**-2 + S(1)/2*sinh(x)**3*cos(pi/7)**-1*cosh(x))",
    ),
    ("", "TR6((sqrt(2)*cos(y)**-2 + S(1)/2*csc(S(1)/2*x))**2)"),
    ("", "fu(-sin(x + 2*y)**2 + -sin(y)**2*sin(p)**2 + x*csc(x)**3*csc(2*x) + 1)"),
    (
        "",
        "TR2i((2*sinh(y)*cosh(y)**3 + 3*exp(q)**2*cosh(y)*sin(y) + sqrt(2)*cosh(x + pi/3)**3*cos(q)**4*cosh(x)**3 + 2*exp(2*pi/7))/(sqrt(3)*cosh(q) + -1))",
    ),
    ("", "TR9(S(1)/2*cos(y)*sin(x)**4 + x*sin(x + pi) + sqrt(3)*cos(y)**2)"),
    (
        "",
        "fu(sqrt(3)*sin(2*x + y) + sqrt(2)*sin(y)*sin(y)**-1*sin(x)**-2 + sqrt(3)*cos(S(1)/2*y)*sin(x + pi/2)**-2 + x)",
    ),
    (
        "",
        "TR13((sqrt(2)*sin(x)**3*sin(y) + 2*sinh(x)**3*cosh(y) + -2)/(3*cos(pi/5) + -1))",
    ),
    ("", "TR16(coth(y)**4*cosh(2*y) + -1)"),
    (
        "",
        "TR111((S(1)/2*sinh(3*x) + 3*coth(pi/5)**4*tanh(S(1)/2*y)*coth(x/2) + 2)/(sqrt(2)*cosh(x + pi)*coth(x + pi/4)*cosh(x - y)**-2 + 1))",
    ),
    ("", "fu(2*cos(x)**4*cos(2*x + y)**4*sin(-1*x)**2)"),
    ("", "TR22(cos(x)**3)"),
    ("", "fu(-exp(x)**4*tanh(pi/7) + x*tanh(y)**4 + -sinh(x + y))"),
    (
        "",
        "fu(-cosh(2*y)*sinh(x)*sinh(x + 2*y) + sqrt(2)*exp(y)*sin(x + pi/2)*sinh(-1*x)**-1 + -exp(3*x)**4*exp(x)**-2 + 2)",
    ),
    ("", "TR1(3*sec(x - y) + x*cos(x + pi/4)*cos(y)**-1 + 1)"),
    ("", "fu(cosh(S(1)/2*x) + tanh(x)**2)"),
    (
        "",
        "TR15(3*exp(-1*x)**2*cos(y) + cosh(x + 2*y)*sinh(x + -y)**-2 + S(1)/2*cosh(x + 2*y) + S(1)/2*cosh(x)**-1)",
    ),
    (
        "",
        "fu(-cos(2*y)*exp(x + pi/4)*exp(x)**2 + exp(2*x + y) + x*cos(x)*cos(x/2) + 3*cosh(S(1)/2*x) + -2)",
    ),
    (
        "",
        "_TR11(exp(2*pi/7)**-1*sin(x + pi/3)**4 + S(1)/2*cosh(y)*sin(3*y)*sin(S(1)/2*x)**-2 + S(1)/2*sinh(x + pi)**4 + sinh(x - y))",
    ),
    ("", "TR11(3*sin(x)*sinh(y) + 3*sinh(x) + -2)"),
    ("", "fu(csc(x) + 3*tan(2*y)**-1)"),
    (
        "",
        "TRmorrie(sinh(y)**-2*cos(x + 2*y)**2 + 2*cos(y)*sin(p)**-2 + 3*sinh(-1*x)**3*cos(y)**4 + 3*exp(y)*exp(y)*sinh(y) + -1)",
    ),
    ("", "TR9(x*tanh(2*pi/7)*tanh(2*y)*cosh(x) + 3*sinh(x/2)*exp(x + 2*y))"),
    (
        "",
        "fu((x*sinh(y)**4*tanh(S(1)/2*x)**2 + x*sinh(x + -y)**2*tanh(y)**2*exp(y)**2)**2)",
    ),
    (
        "",
        "fu(sinh(x)*sin(x)*sinh(x)**4 + 2*cosh(2*pi/7)**4 + 2*cosh(x + -y)*exp(x + pi/3)**2 + -sinh(x + pi/2)**2)",
    ),
    ("", "TR12i(sin(S(1)/2*y)**-1 + 3*cot(x) + sqrt(2)*sec(x + pi/2))"),
    ("", "TR2(cot(y)*tan(q) + -tan(S(1)/2*x)**2 + sqrt(2)*cot(y)**2)"),
    ("", "fu(S(1)/2*sec(x/2)**2 + -cot(x)**-1)"),
    ("", "TRmorrie(sqrt(2)*sinh(x + pi/4)*sinh(S(1)/2*x) + x)"),
    (
        "",
        "TR7(cos(q) + sin(q) + tan(y)*csc(x) + 2*sec(x/2)*sec(-1*y)*csc(2*x + y) + -2)",
    ),
    ("", "fu(sqrt(3)*tan(x)*cos(3*x) + x*cos(x + pi/3) + cos(2*x + y)*csc(x))"),
    (
        "",
        "fu(sqrt(3)*cot(y) + sqrt(3)*sec(-1*x)*sec(S(1)/2*x)*tan(y) + sqrt(3)*cos(y) + 3*sec(S(1)/2*y)**3)",
    ),
    ("", "fu(-tanh(3*y)*exp(y) + coth(x)**-2 + -coth(x + -y) + x*exp(2*pi/7)**2)"),
    ("", "fu(sqrt(3)*tanh(x)**-2*exp(x + pi/4) + cosh(y)*cosh(y))"),
    ("", "TRpower(S(1)/2*sin(x)*cos(y) + sqrt(3)*cos(2*x) + 3*exp(pi/7)*cos(x))"),
    ("", "fu((sqrt(2)*cosh(y) + 3*sinh(y)*exp(x))/(sinh(y)*tanh(x) + -1))"),
    ("", "TR1(-cot(x/2)**3*cot(y)*sec(y) + 2*tan(2*pi/7) + 3*cos(3*x)**2*sin(y))"),
    (
        "",
        "fu(-cosh(x/2)*coth(-1*y)*coth(x)**2 + -sinh(x + y)*coth(-1*y) + sqrt(2)*exp(y) + 2)",
    ),
    (
        "",
        "fu(S(1)/2*exp(q)**2*sinh(2*x + y)*cosh(pi/5) + cosh(x)**-1 + 3*cosh(y)**4*sin(2*y))",
    ),
    (
        "",
        "fu(3*cosh(q)*coth(-1*x)**-1 + 3*tanh(y)*sinh(pi/5)*coth(S(1)/2*x)**-2 + -sinh(-1*y))",
    ),
    ("", "fu(cos(y)*sin(x)**3 + x*cot(y)*sec(y)**4*cos(x) + -1)"),
    ("", "TR8(-csc(y) + 3*cos(x) + sqrt(3)*cos(x)**2*sec(x)**2)"),
    (
        "",
        "fu(x*sec(pi/7)*sin(x) + -sin(y)**-2*sin(y) + -csc(pi/7)*tan(y) + sec(x/2)*tan(y))",
    ),
    ("", "fu(cos(y) + 2*csc(x + pi/2) + 3*cot(q)*cos(y)**-2)"),
    ("", "fu(2*sin(x)*cos(x + pi/2))"),
    (
        "",
        "fu(S(1)/2*cos(-1*x)**3 + sqrt(3)*sin(3*x) + sqrt(3)*sin(y)**4*cos(x/2) + 3*sin(2*pi/7)*sin(x + pi)**2)",
    ),
    (
        "",
        "fu((2*coth(y) + sqrt(3)*sinh(x + pi)*tanh(2*y)**2*tanh(2*x + y) + cosh(y))**2)",
    ),
    ("", "fu((sin(x))/(-cos(y) + x))"),
    ("", "TR7(S(1)/2*cos(x) + 2*cot(y)*tan(y)**2)"),
    ("", "fu(sin(x)*sec(y)**3 + S(1)/2*sec(x)*csc(x) + x*tan(x)**-1*cos(x)**-1 + 1)"),
    ("", "TR111(-cosh(S(1)/2*y) + S(1)/2*cos(x - y) + sinh(S(1)/2*x)**3*sin(y))"),
    ("", "fu((3*cos(3*y)*sin(x)*sin(y) + -cos(x + pi))**2)"),
    ("", "fu(-coth(3*y))"),
    (
        "",
        "fu(sin(x + y)*cos(3*x) + 2*cos(y)*cos(pi/7)**3*cos(y) + 3*cos(y) + x*cos(2*pi/7)*cos(y)**4*sin(y))",
    ),
    ("", "fu(x*exp(y)**3*exp(p)**-2)"),
    ("", "TR2(sin(3*y)*cos(3*y)*cos(y) + S(1)/2*sin(2*x + y)*cos(x)*sin(x))"),
    ("", "fu(2*cosh(3*x)**-1*sinh(x + pi/3) + sinh(x)*sin(x/2)**4)"),
    ("", "TR6(sqrt(2)*cot(p) + S(1)/2*csc(S(1)/2*x) + sqrt(2)*cos(x))"),
    ("", "TR1(x*sin(2*x + y) + S(1)/2*cos(S(1)/2*x))"),
    ("", "TR2i(sqrt(3)*sin(2*x + y) + x*sin(y)**2*cos(S(1)/2*y) + -sin(y))"),
    ("", "TR1(sqrt(3)*cos(y))"),
    ("", "fu(x*sin(pi/5) + 3*sin(y)*cos(y)*sin(x) + sin(y)*sin(S(1)/2*y) + 2)"),
    ("", "TR12i(cosh(2*pi/7)**2 + S(1)/2*tanh(S(1)/2*x) + -exp(x)**4)"),
    (
        "",
        "fu(-sin(-1*x)**2 + S(1)/2*exp(S(1)/2*x) + sqrt(3)*sin(y)**2*cos(pi/7)**-1*sinh(x + pi/2) + cosh(x)**3*exp(x)**2)",
    ),
    ("", "TR10(S(1)/2*cos(y))"),
    ("", "TR10i(cot(2*y)**2 + -tan(p) + tan(2*y) + -1)"),
    ("", "TR111(cot(y)**2*cos(x + pi)*sin(S(1)/2*y) + -2)"),
    (
        "",
        "fu(cos(x + -y)**-1*sinh(x + pi/3) + S(1)/2*cos(x)**3*sinh(y)**2 + 3*cos(y)**2 + -2)",
    ),
    ("", "TR7(2*sin(y) + sqrt(3)*sec(y) + 2*cot(x)**2 + x)"),
    ("", "fu(-cos(y)*sinh(-1*y)*cosh(y))"),
    ("", "TR5(sqrt(2)*cot(x) + x*cot(y)**2*cot(x - y)**4 + -cos(x + pi/4)**4 + x)"),
    ("", "TR22(sqrt(3)*sin(2*x)**2)"),
    ("", "fu(cot(x)**2 + cos(y)*cos(y))"),
    ("", "TR14(sin(x) + 2*sin(y)**2)"),
    ("", "fu(sqrt(3)*cos(x)**3*cos(x)*cos(y)**2 + 2)"),
    ("", "fu((sin(y)**2*exp(x + pi/2))**2)"),
    ("", "TR12i(x*sin(y)**2*cos(2*y)*sin(x) + 2*sin(y)*cos(x + 2*y)**4)"),
    (
        "",
        "fu(cos(x + pi/4)*cos(2*x + y) + x*cos(x + y)**3 + cos(y)*cos(3*y) + cos(2*y) + -2)",
    ),
    ("", "TR2(S(1)/2*cos(x)*cos(x)*sin(y) + -sin(y)**-1)"),
    ("", "fu(S(1)/2*exp(x)**2 + tanh(-1*y) + sqrt(2)*tanh(y)*exp(x + y))"),
    ("", "TR6(x*cos(2*y))"),
    ("", "TR22(csc(S(1)/2*y)**-2 + csc(x + pi) + -2)"),
    (
        "",
        "TR12(3*cot(2*x + y)**4 + sin(y)*cot(x + -y) + -sin(x - y)*csc(x + pi) + cos(3*y))",
    ),
    ("", "TR10i(x*cos(x + pi/4)**4*sin(S(1)/2*x))"),
    ("", "TR12i((sqrt(3)*tan(y)**4)/(x*sec(x - y)**4*tan(2*y)**3 + -1))"),
    (
        "",
        "TR6((sqrt(3)*sin(x/2)**-2 + sqrt(3)*exp(2*x)*cos(x + y) + 3*sinh(x))/(sqrt(2)*exp(2*x) + x))",
    ),
    (
        "",
        "TR1((sqrt(2)*cosh(-1*x)**2 + x*cosh(S(1)/2*x) + 3*cos(x - y)*sin(y))/(cos(x + pi)*sinh(p)**4 + x))",
    ),
    ("", "TR9(2*exp(y)*exp(x + pi)*sin(-1*x))"),
    ("", "TR1((3*cosh(S(1)/2*y)**3*cosh(y)**4*cos(x)**2)**2)"),
    ("", "L(sqrt(2)*exp(x)**-1 + -exp(x) + sqrt(2)*sinh(x)**4)"),
    (
        "",
        "TR13((csc(x)*tan(y)*tan(y) + 3*sec(2*x + y) + csc(pi/7) + sqrt(2)*cos(x + y))**2)",
    ),
    (
        "",
        "TR4(((csc(x + pi/4) + S(1)/2*cos(S(1)/2*x))/(sqrt(3)*tan(x + -y)*cos(y) + 1))**2)",
    ),
    ("", "TR12(cos(pi/5)**2*sin(2*x)**-2*cos(y) + x*sin(y)**4)"),
    ("", "TR12i(2*cos(x)**-1)"),
    ("", "_TR11(S(1)/2*csc(2*x) + x*cos(y)**2*cos(x - y) + -sin(y) + -2)"),
    ("", "fu(S(1)/2*sec(x + 2*y) + -cos(y)*sin(pi/7)*sin(2*x + y) + -1)"),
    (
        "",
        "fu((sqrt(2)*sinh(x) + sqrt(2)*sinh(y)**3 + cosh(x + -y))/(S(1)/2*cosh(x + 2*y)**4*coth(-1*x)**3 + 1))",
    ),
    ("", "TR2i(-cos(2*x + y) + 2*exp(3*x)**3*sin(x)**2)"),
    ("", "fu(x*tanh(S(1)/2*y)*tanh(y)**-1*cosh(y)**3)"),
    ("", "TR10i((cos(-1*x)**2 + sin(x + pi/3)**2)/(S(1)/2*cos(y) + x))"),
    ("", "TR4((csc(x)*csc(y)*cot(y) + S(1)/2*cot(2*x)**4 + x)/(sec(y)**4 + -1))"),
    (
        "",
        "TR10(x*sinh(x - y) + sqrt(2)*cos(x)*sinh(x) + -cos(x) + sin(y)**2*cosh(x)**4*cos(y))",
    ),
    ("", "L((2*cot(y)*sec(y)**-2)/(sin(3*y)**-1*sin(-1*x)**3 + -1))"),
    ("", "L((coth(3*x))/(tanh(x/2) + x))"),
    ("", "fu((-exp(-1*x)**2*sin(pi/7) + cos(pi/5))/(cosh(S(1)/2*x) + x))"),
    ("", "fu(sin(2*x + y)*sinh(x)**3*exp(S(1)/2*x)**3)"),
    ("", "TR13(sqrt(3)*coth(S(1)/2*y) + x*cosh(x)**-1 + x*tanh(y)**2)"),
    ("", "fu((sin(x) + cos(x))/(sqrt(2)*cos(x + pi/2) + x))"),
    (
        "",
        "_TR11((sqrt(3)*cot(x)**2*cot(x)*sin(y)**4 + 2*cot(p)**-2 + sqrt(2)*cot(x)**2*cot(x)**3 + 2*sec(q)**2 + -1)**2)",
    ),
    (
        "",
        "fu(((-exp(x)*cosh(y)**2 + sinh(x - y) + sqrt(2)*cosh(2*x + y)**2*cosh(x - y)*tanh(x - y) + 2)/(sinh(3*x)**3 + x))**2)",
    ),
    (
        "",
        "TR6(2*cos(x)*sin(x) + x*cos(x)*cos(x - y) + 3*cos(x)**4 + sqrt(3)*cos(x)**4)",
    ),
    (
        "",
        "TR1(tan(2*x)**2*cot(pi/7)**2*sin(x + pi/3) + 3*sec(3*x)*cos(x) + 3*csc(x + -y)*sec(q)**-2*sin(y) + S(1)/2*csc(S(1)/2*y))",
    ),
    ("", "fu(-sinh(x) + 2*sinh(y) + sqrt(3)*cosh(2*x)**4*exp(y))"),
    (
        "",
        "_TR11(((2*cot(y)**-1 + sqrt(2)*tan(x)*cot(x + -y)**-2 + 3*sin(2*x)**2)/(sqrt(3)*tan(2*y)**3 + -1))**2)",
    ),
    ("", "fu(3*sin(x + pi/2) + cos(x)*sin(y) + cos(3*y)*cos(x) + 3*sin(y)**2)"),
    (
        "",
        "TR11((sqrt(2)*sinh(S(1)/2*y) + sin(x)**2 + -2)/(cos(y)**2*cos(x + pi/3)**2 + -1))",
    ),
    ("", "fu(sin(S(1)/2*y) + sin(x)**3*cos(x) + sqrt(3)*sin(S(1)/2*y) + -1)"),
    ("", "fu(x*sec(y)**2*sin(q) + -csc(x) + sin(2*x)*sin(x + pi/4)**3*sin(x - y))"),
    (
        "",
        "TR15((sqrt(3)*sinh(x)**2 + 2*sin(x) + sqrt(3)*sinh(2*pi/7)*sin(x + pi/4))/(2*cos(x + pi/2)*cosh(y)**4 + 1))",
    ),
    (
        "",
        "TR15(sqrt(3)*tan(-1*y)*cot(x + 2*y)*cos(y) + 3*sec(x - y)*sec(2*x)**2 + x*sec(x)*sin(x/2))",
    ),
    ("", "fu(x*sec(x/2)**4 + 3*sin(2*pi/7) + 1)"),
    (
        "",
        "TR11(S(1)/2*sin(q) + 3*sin(x - y)**2*sec(2*pi/7)**4*cot(x) + sqrt(2)*sin(2*x + y)*cos(x)**3)",
    ),
    ("", "TR10(sqrt(3)*sin(-1*x) + 2*cos(2*pi/7) + x*sin(pi/7)**3*sin(x)**4 + 1)"),
    ("", "fu(S(1)/2*cos(x + pi/2) + sin(y)*sin(S(1)/2*x)**2)"),
    ("", "TR22(cos(x + 2*y)**2*tan(x + 2*y) + 3*cot(y)*csc(x + 2*y)*tan(y) + -1)"),
    ("", "fu(tanh(2*y) + 3*cosh(2*pi/7)*cosh(y)**2)"),
    ("", "fu(2*sinh(x - y)**-1*exp(y) + -sinh(y)**-2*sinh(x))"),
    ("", "TR2(x*sin(y)**2*sin(x) + 3*sin(x)**4*sin(x))"),
    (
        "",
        "TR22((sqrt(3)*cos(y)**-2 + sqrt(2)*cos(y)**-2 + sqrt(3)*cos(x)*sin(y)*cos(y))/(2*cos(y) + -1))",
    ),
    ("", "TR12i((sqrt(2)*sin(y) + 2*cos(x + -y))**2)"),
    ("", "TR13((3*tan(x)*cos(x) + x)/(sqrt(2)*csc(x/2)**2 + -1))"),
    ("", "fu((S(1)/2*cos(x)**2 + 2)/(cos(y)*cos(S(1)/2*y) + x))"),
    (
        "",
        "TR2(((2*sinh(2*y) + sinh(y)**-1 + x*cos(x)*cosh(x) + x*cosh(x)*sinh(2*x))/(-cos(x)*cosh(y)**-1 + 1))**2)",
    ),
    ("", "fu((cosh(-1*y)*exp(y))/(2*exp(2*y)**2*coth(y) + -1))"),
    (
        "",
        "TR7(((x*cos(y)**2*sin(y) + 3*tan(y)**4 + S(1)/2*sin(2*x + y)**-1)/(-sin(3*x)**-2*csc(2*x) + x))**2)",
    ),
    (
        "",
        "fu((sqrt(3)*exp(y) + sqrt(2)*sinh(y)*coth(-1*y) + x)/(sinh(y)**3*coth(x) + 1))",
    ),
    ("", "TR22(sec(y)*tan(3*x)**2 + 3*sin(-1*y)*csc(S(1)/2*x) + 2)"),
    (
        "",
        "fu(3*cos(x)**2*cos(2*x + y)*exp(3*x) + 3*sin(pi/7) + -sinh(pi/7)**2*exp(pi/5)**3)",
    ),
    ("", "TR16(x*cos(y)**-1*cos(x + pi/2)*cos(2*x + y) + 3*sin(2*y)**-2)"),
    ("", "TR2(sin(x) + sqrt(2)*cos(y))"),
    ("", "fu(-sin(y)**-1*sin(x)*sin(x - y) + x)"),
    ("", "fu(-cos(x)*sin(2*x)*sin(x) + sqrt(2)*cos(x + y)*cos(y)**2*sin(x))"),
    (
        "",
        "TR2(3*coth(2*y)**-2*cosh(3*x) + sinh(x - y)*exp(y)*coth(3*x) + 3*exp(S(1)/2*y)**2*coth(x)**2*tanh(y))",
    ),
    ("", "TR1(-cosh(S(1)/2*y)*tanh(y)*tanh(y)**2)"),
    ("", "L(sin(2*x + y)**3*cos(x)*sin(y) + -cos(x)*sin(x) + 1)"),
    ("", "fu(csc(x - y)**2*tan(x) + 2)"),
    ("", "TR4(x*cos(p)*cos(S(1)/2*y)**3*sin(x)**2 + 2*sin(x) + 2*cos(y)**-1 + x)"),
    (
        "",
        "_TR11((-cos(3*y)**-1*cos(x)**2 + x*cos(x)*cos(y))/(cos(y)*cos(x)*cos(x + -y)**2 + x))",
    ),
    ("", "fu(S(1)/2*tanh(x + -y) + coth(x)*coth(3*x)*coth(2*x))"),
    ("", "fu(2*csc(x/2)*sec(x + y)*csc(S(1)/2*y)**-1)"),
    ("", "_TR11(2*tan(2*pi/7) + -1)"),
    (
        "",
        "TR0(x*csc(x/2)*csc(y)*cot(-1*y) + sqrt(3)*sin(3*x)*csc(-1*x)*cos(x + 2*y)**2 + cos(y)**-1 + cot(-1*y)*cot(y)**2*sec(y)**4)",
    ),
    (
        "",
        "TR13(cos(x)**2 + sqrt(2)*sinh(3*x)*cos(p) + -exp(y)*cosh(-1*y)**-1*exp(-1*y) + 2*sin(3*y)**-2 + 2)",
    ),
    ("", "TR22((sqrt(3)*sin(x + 2*y) + -cos(x + pi/4) + -1)/(cos(y)**-1 + 1))"),
    ("", "TR1(S(1)/2*sin(x + pi/2))"),
    ("", "fu(sqrt(3)*exp(y)**2 + x*exp(S(1)/2*y) + x*cosh(x)**4)"),
    (
        "",
        "fu(-cosh(y)*cosh(y)*cos(3*x) + -sinh(x + pi)**2*sinh(x)*sin(p) + exp(S(1)/2*y)**4*sin(3*y) + -1)",
    ),
    ("", "fu(sqrt(2)*tanh(2*pi/7)**4*tanh(x) + cosh(x)**2*cosh(3*x))"),
    ("", "fu(coth(y)*sinh(y)**2 + x*sinh(x)**2 + exp(x)**4 + 2)"),
    ("", "fu(-cos(x + 2*y)**3)"),
    ("", "fu(x*sin(3*x)**4)"),
    ("", "TR8(3*sin(2*x) + cot(y)*tan(pi/7) + cot(pi/7))"),
    (
        "",
        "TR5(sqrt(2)*coth(x + 2*y)*sinh(x + pi)**2 + sqrt(2)*cosh(x)**-1*coth(q) + 3*sinh(y) + x*exp(x)*exp(y)*sinh(S(1)/2*y))",
    ),
    ("", "fu(2*sinh(pi/5)**2)"),
    ("", "fu(sqrt(2)*cos(pi/7)*cos(x) + S(1)/2*cos(y))"),
    ("", "fu(cos(-1*x) + x*cos(x + -y)**4)"),
    ("", "TR5(cos(y) + tan(x)**3)"),
    ("", "fu(tanh(-1*x)*sinh(x + y) + coth(y) + 2*coth(x + 2*y)**4)"),
    (
        "",
        "_TR11((S(1)/2*sin(3*y) + S(1)/2*cot(y)**-2*tan(2*x + y)*csc(x)**2 + S(1)/2*sec(2*y) + cot(x - y) + 1)/(sqrt(3)*tan(pi/7)*sin(2*pi/7) + x))",
    ),
    ("", "fu(-csc(2*x + y)**-1*cos(x)*csc(x) + 3*csc(y)**3)"),
    (
        "",
        "_TR11(sqrt(3)*csc(S(1)/2*y)**-1 + x*cot(2*x)*csc(y)**3 + sqrt(3)*cot(p)**-1)",
    ),
    ("", "fu(sqrt(2)*cos(x + pi) + S(1)/2*cos(S(1)/2*x)*sin(x) + -2)"),
    ("", "TR2i(x*cosh(x + pi/3) + sqrt(2)*cosh(x) + 2*sinh(x)*sin(2*x + y))"),
    ("", "fu(x*tan(x)**-1 + 2*tan(x)*csc(x/2)**3 + 3*cos(x - y)*sec(3*x))"),
    ("", "fu(S(1)/2*sin(y)**-2 + x*cos(y)**2*cos(x)*cos(y) + sqrt(3)*cos(y))"),
    ("", "TR4(sqrt(3)*cot(y)**3 + 3*csc(x)*csc(x + 2*y)**2)"),
    (
        "",
        "TR7(cosh(x + pi/4)*sinh(x + pi/3)**2*cosh(y) + sqrt(3)*cosh(x + pi/2)**2 + cosh(y)*exp(x)**2*tanh(x)**2 + -coth(y)*sinh(x + pi/3)**4)",
    ),
    ("", "TR22((sqrt(2)*cos(x)**4 + sin(2*x + y)*cos(q)**2*cot(x))**2)"),
    ("", "fu(2*sin(x)*cos(x/2)*cos(S(1)/2*x)**-2 + -sin(x))"),
    (
        "",
        "TRpower(sqrt(2)*coth(x/2) + sinh(pi/7)**-2*cosh(S(1)/2*y) + S(1)/2*cosh(2*x + y)**2)",
    ),
    (
        "",
        "TR10i(((x*sinh(x + pi/3) + S(1)/2*exp(y) + tanh(x + pi)*exp(S(1)/2*x)**4)/(cosh(y)**3*exp(x)**3 + x))**2)",
    ),
    ("", "TR0(x*cot(S(1)/2*y)*sec(x - y)**2*tan(y))"),
    ("", "fu(sqrt(3)*sinh(2*x + y))"),
    ("", "fu(S(1)/2*sin(y) + x*cosh(x + pi/3) + exp(x + pi/3))"),
    ("", "TR6(3*coth(-1*y)*tanh(3*x) + sqrt(3)*exp(x)**4*tanh(x))"),
    (
        "",
        "L((cot(3*x) + tan(x + pi/2)*tan(x + pi/4)*sec(x)**3 + S(1)/2*cot(x)**4*sec(y) + cot(x))/(2*sin(x)*cot(y)*sin(x + -y) + -1))",
    ),
    ("", "fu(-cosh(x + pi/2)**2*sin(x)*exp(2*x + y)**-2 + 3*cos(y)*sin(x)**2 + 2)"),
    (
        "",
        "TR15((sqrt(3)*sin(2*x + y)**-1*sin(S(1)/2*x)**4 + x*sin(x) + cos(x/2)**2*sin(x - y) + cos(x - y)**2*sin(x/2))/(cos(x) + 1))",
    ),
    # Factors.quo(-1) of a symbolic power of -1 (Factors.div).
    ("", "fu((-1)**x*sin(1) + 1)"),
    ("", "simplify(legendre(x, sin(-1)) + 1)"),
    ("", "fu((-1)**(x + 2)*sin(1) + 1)"),
]


def namespace(M):
    F = importlib.import_module(M.__name__ + ".simplify.fu")
    ns = public(M, "__")
    ns.update(public(F, "__"))
    ns.update({k: M.Symbol(k) for k in "xyzabcdntw"})
    ns.update(
        p=M.Symbol("p", positive=True),
        q=M.Symbol("q", positive=True),
        k=M.Symbol("k", integer=True),
        r=M.Symbol("r", real=True),
        f=M.Function("f"),
    )
    return ns


def run(M, setup, src):
    g = namespace(M)
    try:
        exec(setup, g)  # noqa: S102
        return M.srepr(eval(src, g))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize(("setup", "src"), CASES)
def test_same_as_sympy(setup, src, sympy_reference):
    case = (setup, src)
    if case == ("", "simplify(legendre(x, sin(-1)) + 1)"):
        # Polynomial reflection is invalid at noninteger degree. Check the
        # simplified symbolic result against the continuation at degree 1/2.
        x = sympy_bela.Symbol("x")
        value = sympy_bela.simplify(sympy_bela.legendre(x, -sympy_bela.sin(1)) + 1)
        actual = complex(value.subs(x, sympy_bela.S.Half))
        with mpmath.workdps(30):
            continued = mpmath.legendre(mpmath.mpf("0.5"), -mpmath.sin(1)) + 1
        assert actual == pytest.approx(complex(continued), abs=1e-14, rel=0)
        return
    expected = sympy_reference.expected(case, lambda: run(sympy, setup, src))
    actual = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, setup, src))
    assert actual == expected


@pytest.mark.parametrize("constant_denominator_arg", [True, False])
def test_tr12i_leaves_an_unmatched_tangent_sum_unchanged(constant_denominator_arg):
    from sympy_bela.sympy.simplify.fu import TR12i

    x, y = sympy_bela.symbols("x y")
    w = (
        sympy_bela.Integer(1)
        if constant_denominator_arg
        else sympy_bela.Symbol("w", nonzero=True)
    )
    tan = sympy_bela.tan
    expr = (tan(x) + tan(y)) / (1 - tan(x) * tan(w))
    assert TR12i(expr) == expr


@pytest.mark.timeout(3)
def test_double_angle_rule_keeps_a_large_harmonic_practical():
    from sympy_bela import sympy as s
    from sympy_bela.sympy.simplify.fu import TR11

    x = s.Symbol("x")
    harmonic = 2**48
    result = TR11(s.sin(harmonic * x))
    assert result.subs(x, s.pi / (6 * harmonic)) == s.S.Half
