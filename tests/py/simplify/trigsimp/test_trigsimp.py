"""trigsimp, exptrigsimp and simplify of trigonometric expressions against SymPy: srepr of the same expression built and
simplified by each. Cases from SymPy's own sympy/simplify/tests/test_trigsimp.py plus random
expressions."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    (
        "x, y = symbols('x,y')\ne = 2 * sin(x) ** 2 + 2 * cos(x) ** 2",
        "trigsimp(log(e))",
    ),
    ("x = Symbol('x')", "trigsimp(2.0 * sin(x) ** 2 + 2.0 * cos(x) ** 2)"),
    (
        "a, x, y = symbols('a x y')\neq = -4 * sin(x) ** 4 + 4 * cos(x) ** 4 - 8 * cos(x) ** 2",
        "trigsimp(eq)",
    ),
    (
        "a, x, y = symbols('a x y')\neq = -4 * sin(x) ** 4 + 4 * cos(x) ** 4 - 8 * cos(x) ** 2\nn = sin(x) ** 6 + 4 * sin(x) ** 4 * cos(x) ** 2 + 5 * sin(x) ** 2 * cos(x) ** 4 + 2 * cos(x) ** 6\nd = -sin(x) ** 2 - 2 * cos(x) ** 2",
        "simplify(n / d)",
    ),
    (
        "a, x, y = symbols('a x y')\neq = -4 * sin(x) ** 4 + 4 * cos(x) ** 4 - 8 * cos(x) ** 2\nn = sin(x) ** 6 + 4 * sin(x) ** 4 * cos(x) ** 2 + 5 * sin(x) ** 2 * cos(x) ** 4 + 2 * cos(x) ** 6\nd = -sin(x) ** 2 - 2 * cos(x) ** 2\neq = -sin(x) ** 3 / 4 * cos(x) + cos(x) ** 3 / 4 * sin(x) - sin(2 * x) * cos(2 * x) / 8",
        "trigsimp(eq)",
    ),
    (
        "a, b = symbols('a b')\neq = sin(a) ** 2 * sin(b) ** 2 + cos(a) ** 2 * cos(b) ** 2 * tan(a) ** 2 + cos(a) ** 2",
        "trigsimp(eq)",
    ),
    ("a, x, y = symbols('a x y')\ne = sin(x) ** y / cos(x) ** y", "trigsimp(e)"),
    (
        "a, x, y = symbols('a x y')\ne = sin(x) ** y / cos(x) ** y",
        "trigsimp(e.subs(y, 2))",
    ),
    (
        "a, x, y = symbols('a x y')\ne = sin(x) ** y / cos(x) ** y",
        "trigsimp(e.subs(x, 1))",
    ),
    (
        "a, x, y = symbols('a x y')\ne = sin(x) ** y / cos(x) ** y\neq = cos(2) * (cos(3) + 1) ** 2 / (cos(3) - 1) ** 2",
        "trigsimp(eq)",
    ),
    (
        "a, x, y = symbols('a x y')\ne = sin(x) ** y / cos(x) ** y\neq = cos(2) * (cos(3) + 1) ** 2 / (cos(3) - 1) ** 2\nz = cos(x) ** 2 + sin(x) ** 2 - 1\nz1 = tan(x) ** 2 - 1 / cot(x) ** 2\nn = 1 + z1 / z",
        "trigsimp(sin(n))",
    ),
    (
        "a, x, y = symbols('a x y')\ne = sin(x) ** y / cos(x) ** y\neq = cos(2) * (cos(3) + 1) ** 2 / (cos(3) - 1) ** 2\nz = cos(x) ** 2 + sin(x) ** 2 - 1\nz1 = tan(x) ** 2 - 1 / cot(x) ** 2\nn = 1 + z1 / z\neq = x * (n - 1) - x * n",
        "trigsimp(eq)",
    ),
    (
        "a, x, y = symbols('a x y')\ne = sin(x) ** y / cos(x) ** y\neq = cos(2) * (cos(3) + 1) ** 2 / (cos(3) - 1) ** 2\nz = cos(x) ** 2 + sin(x) ** 2 - 1\nz1 = tan(x) ** 2 - 1 / cot(x) ** 2\nn = 1 + z1 / z\neq = x * (n - 1) - x * n",
        "trigsimp(eq, recursive=True)",
    ),
    (
        "a, x, y = symbols('a x y')\ne = sin(x) ** y / cos(x) ** y\neq = cos(2) * (cos(3) + 1) ** 2 / (cos(3) - 1) ** 2\nz = cos(x) ** 2 + sin(x) ** 2 - 1\nz1 = tan(x) ** 2 - 1 / cot(x) ** 2\nn = 1 + z1 / z\neq = x * (n - 1) - x * n",
        "trigsimp(1)",
    ),
    (
        "a, x, y = symbols('a x y')\ne = sin(x) ** y / cos(x) ** y\neq = cos(2) * (cos(3) + 1) ** 2 / (cos(3) - 1) ** 2\nz = cos(x) ** 2 + sin(x) ** 2 - 1\nz1 = tan(x) ** 2 - 1 / cot(x) ** 2\nn = 1 + z1 / z\neq = x * (n - 1) - x * n",
        "trigsimp(-sin(x) ** 4 - 2 * sin(x) ** 2 * cos(x) ** 2 - cos(x) ** 4)",
    ),
    (
        "x, y = symbols('x,y')\ne = 2 * cosh(x) ** 2 - 2 * sinh(x) ** 2",
        "trigsimp(log(e))",
    ),
    (
        "x, y = symbols('x,y')\ne = 2 * cosh(x) ** 2 - 2 * sinh(x) ** 2",
        "trigsimp(2.0 * cosh(x) ** 2 - 2.0 * sinh(x) ** 2)",
    ),
    (
        "measure1 = lambda expr: len(str(expr))\nmeasure2 = lambda expr: -count_ops(expr)\nexpr = (x + 1) / (x + sin(x) ** 2 + cos(x) ** 2)\nans = Matrix([1])\nM = Matrix([expr])",
        "trigsimp(M, method='fu', measure=measure1)",
    ),
    (
        "measure1 = lambda expr: len(str(expr))\nmeasure2 = lambda expr: -count_ops(expr)\nexpr = (x + 1) / (x + sin(x) ** 2 + cos(x) ** 2)\nans = Matrix([1])\nM = Matrix([expr])",
        "trigsimp(M, method='fu', measure=measure2)",
    ),
    (
        "measure1 = lambda expr: len(str(expr))\nmeasure2 = lambda expr: -count_ops(expr)\nexpr = (x + 1) / (x + sin(x) ** 2 + cos(x) ** 2)\nans = Matrix([1])\nM = Matrix([expr])\nM = Matrix.eye(1)\neq = 1 / sqrt(E) + E",
        "exptrigsimp(eq)",
    ),
    (
        "t1 = Matrix([sin(Rational(1, 50)), cos(Rational(1, 50)), 0])\nt2 = Matrix([sin(Rational(1, 25)), cos(Rational(1, 25)), 0])\nt3 = Matrix([cos(Rational(1, 25)), sin(Rational(1, 25)), 0])\nr1 = t1.dot(t2)\nr2 = t1.dot(t3)",
        "trigsimp(r1)",
    ),
    (
        "t1 = Matrix([sin(Rational(1, 50)), cos(Rational(1, 50)), 0])\nt2 = Matrix([sin(Rational(1, 25)), cos(Rational(1, 25)), 0])\nt3 = Matrix([cos(Rational(1, 25)), sin(Rational(1, 25)), 0])\nr1 = t1.dot(t2)\nr2 = t1.dot(t3)",
        "trigsimp(r2)",
    ),
    (
        "xp, y, x, z = symbols('xp, y, x, z')\neq = 4 * (-19 * sin(x) * y + 5 * sin(3 * x) * y + 15 * cos(2 * x) * z - 21 * z) * xp / (9 * cos(x) - 5 * cos(3 * x))",
        "trigsimp(eq)",
    ),
    (
        "e1 = x * (x + y) - y * (x + y)\ne2 = sin(x) ** 2 + cos(x) ** 2\ne3 = expand((x + y) * y / x)\ns2 = simplify(e2)",
        "trigsimp(Piecewise((e1, e3 < e2), (e3, True)))",
    ),
    ("", "simplify(exp(Rational(1, 2)) + exp(Rational(-1, 2)))"),
    ("", "simplify(sin(x) ** 2 + cos(x) ** 2)"),
    ("expr = 2 ** x * 2.0 ** y", "simplify(expr, rational=False)"),
    ("", "simplify(exp(Rational(-1, 2)) + exp(Rational(-3, 2)))"),
    ("", "simplify(E + exp(-E))"),
    ("eq = (x + 2 * y) * (2 * x + 2)", "simplify(eq.expand())"),
    (
        "x, y = symbols('x, y')\ng = Function('g')",
        "simplify(f(g(sin(x) ** 2 + cos(x) ** 2)), inverse=True)",
    ),
    ("x, y = symbols('x, y')\ng = Function('g')", "simplify(asin(sin(x)))"),
    (
        "x, y = symbols('x, y')\ng = Function('g')",
        "simplify(2 * asin(sin(3 * x)), inverse=True)",
    ),
    ("x, y = symbols('x, y')\ng = Function('g')", "simplify(log(exp(x)))"),
    (
        "x, y = symbols('x, y')\ng = Function('g')",
        "simplify(log(exp(x)), inverse=True)",
    ),
    (
        "x, y = symbols('x, y')\ng = Function('g')",
        "simplify(exp(log(x)), inverse=True)",
    ),
    (
        "x, y = symbols('x, y')\ng = Function('g')",
        "simplify(log(exp(x), 2), inverse=True)",
    ),
    (
        "x, y = symbols('x, y')\ng = Function('g')",
        "simplify(log(exp(x), 2, evaluate=False), inverse=True)",
    ),
    ("", "simplify(cos(x) ** I)"),
    ("", "simplify(cos(x) ** (2 + 3 * I))"),
    ("", "simplify(x ** (1 / acos(I)))"),
    ("", "simplify(acos(-I) ** 2 * acos(I) ** 2)"),
    ("", "simplify(2 ** acos(I) ** 2)"),
    ("expr = I * pi / 2 - oo", "simplify(expr)"),
    ("", "exptrigsimp(-exp(-2*y)**2)"),
    ("", "exptrigsimp(2*cos(x/2) + sinh(x + pi/2) + -sin(x) + 2)"),
    (
        "",
        "simplify(x*exp(I*y)*exp(-p) + 2*exp(-x + y + pi/4)*tan(x)*sec(p) + (exp(-2*r) + exp(--2*r)))",
    ),
    ("", "simplify((1 + exp(y)))"),
    ("", "exptrigsimp(sqrt(3)*cos(x + pi/4) + x*cos(-1*y) + cos(3*y))"),
    (
        "",
        "exptrigsimp(exp((I*exp(x + y + pi/4)**-2*(exp(x*y) - exp(-x*y)) + S(1)/2*(1 - exp(2*r))*(exp(x + y + pi/4) + exp(-x + y + pi/4)) + sqrt(2)*(1 + exp(x*y)))/(S(1)/2*exp(-p)**2*exp(x + pi/6)**-2 + 1)))",
    ),
    (
        "",
        "simplify(3*cot(y)*cos(x) + sin(-1*x) + S(1)/2*csc(x)*csc(x)*tan(x) + x*csc(x + pi)*tan(x)**4)",
    ),
    ("", "exptrigsimp(x*(exp(x) - 1) + -exp(x*y)*(1 + exp(r)))"),
    ("", "trigsimp(-3*(1 - exp(2*x + -x))**-2 + I*sin(x))"),
    (
        "",
        "simplify((exp(x + pi/6) + exp(-x + pi/6)) + -3*(1 - exp(2*p))*(1 - exp(2*p))**2)",
    ),
    (
        "",
        "exptrigsimp((exp(x)**S(1)/2 + -3*exp(-2*p)**3)/((exp(r) + exp(-r))*(exp(2*x - y) + exp(-2*x - y)) + 2))",
    ),
    ("", "trigsimp(S(1)/2*coth(3*r) + -3*sin(x), method='fu')"),
    ("", "simplify(x*sin(x)*sin(y)**-1 + x*sin(x + -y)**2)"),
    ("", "trigsimp(sqrt(2)*cos(p) + (exp(y) + exp(-y)) + 2*cos(x*y)**3)"),
    (
        "",
        "exptrigsimp(-exp(p)**3*sin(y) + 2*cos(pi/5)**-2*cos(x/2)*sin(x) + cosh(y)**3*sin(2*y)**-1 + -1)",
    ),
    ("", "trigsimp(S(1)/2*sec(y) + sin(y)**-2*tan(x)**4)"),
    ("", "simplify(atan2(-cos(r), -cos(r)), inverse=True)"),
    (
        "",
        "exptrigsimp(sin(x*(exp(p) - 1)*(exp(p) - 1) + 2*(exp(S(3)/2*y) + exp(-S(3)/2*y))*exp(x*y)**-1))",
    ),
    ("", "simplify(S(1)/2*csc(x/2)**3*sec(y))"),
    ("", "exptrigsimp(-3*exp(-2*x - y)**2*exp(y)**-2)"),
    ("", "exptrigsimp((exp(x) + exp(-x))**3)"),
    ("", "trigsimp(2*sin(2*x)*cosh(p) + 2*tanh(x)**2, method='fu')"),
    ("", "exptrigsimp((exp(2*x) + exp(-2*x)))"),
    ("", "simplify(sqrt(2)*exp(3*x) + -(exp(I*p) - exp(-I*p))**-1*exp(-x*y))"),
    ("", "trigsimp(x*sinh(y) + I*csch(x)*sec(r)*coth(x + y + pi/4))"),
    ("", "trigsimp(sin(x)*cos(3*y)**4*cos(2*y))"),
    (
        "",
        "exptrigsimp(sqrt(3)*csc(x)*tan(2*x + y)**4*tan(x + pi)**2 + sin(y)*cos(x + pi)**3*sin(y) + 2*sin(y)**4*cos(x + pi)**-1*tan(x + -y))",
    ),
    ("", "trigsimp(I*coth(r)**-1*coth(y), method='fu')"),
    ("", "exptrigsimp(S(1)/2*sin(x + -y)**3 + 2*sec(y)**2 + sin(S(1)/2*x)**-1)"),
    (
        "",
        "exptrigsimp(2*(1 - exp(2*-2*r)) + 0.5*(1 - exp(2*2*x - y))*exp(-r)*(exp(x) + exp(-x))**S(1)/2 + x*(exp(x) + exp(-x))*exp(-r)**-2)",
    ),
    ("", "trigsimp(((3*tanh(x/2) + 2)/(2*tanh(y) + -1))**2)"),
    ("", "simplify(2*exp(2*x - y)*cosh(x)*tan(r) + -3*(1 - exp(2*I*p)))"),
    (
        "",
        "simplify((I*exp(x + y + pi/4))/((exp(y + -x) - exp(-y + -x))*(1 + exp(x))**2 + -1))",
    ),
    (
        "",
        "simplify(sqrt(cos(r)*exp(3*p) + -(1 - exp(2*y))*(exp(x) - 1)*csc(S(1)/2*y)))",
    ),
    ("", "trigsimp(cot(x + 2*y)*sin(2*y)*tan(-1*x)**2 + cot(y) + 3*tan(-1*x))"),
    ("", "trigsimp(sqrt(0.5*sin(p)**-2*exp(r) + I*exp(p + 1)))"),
    ("", "trigsimp(2*csch(r)*(exp(y) - exp(-y))**2)"),
    (
        "",
        "exptrigsimp(2*csc(y)*tan(2*x + y)**-1 + 2*cos(y) + cos(x + -y)*cot(x) + S(1)/2*cos(2*y))",
    ),
    ("", "simplify(atan(tan(r)) + csch(2*x - y)**-2, inverse=True)"),
    ("", "trigsimp(sqrt(2)*coth(S(3)/2*p)*sech(2*x - y), method='fu')"),
    (
        "",
        "exptrigsimp(S(1)/2*(exp(-2*x) + exp(--2*x))*(1 + exp(y))**2 + exp(2*p)**2*(exp(S(3)/2*r) + exp(-S(3)/2*r))**2)",
    ),
    ("", "exptrigsimp((I*(exp(2*x - y) + exp(-2*x - y))*exp(p))/(-exp(x) + 1))"),
    ("", "trigsimp(x*(exp(2*x - y) + exp(-2*x - y)))"),
    (
        "",
        "simplify(0.5*(exp(x + -x) + exp(-x + -x)) + x*exp(p)**-1*(exp(I*y) - 1)**-1*(1 - exp(2*p + -x))**-2)",
    ),
    ("", "trigsimp(3*sec(x)**-1 + sec(y)**-1)"),
    ("", "trigsimp(S(1)/2*sin(y)*sin(x)*sin(x) + cos(-1*y) + cos(y)*cos(y) + -1)"),
    (
        "",
        "trigsimp(0.5*(exp(3*x) + exp(-3*x))**3*cot(S(1)/2*x)*tan(S(1)/2*y) + sqrt(2)*exp(x*y))",
    ),
    ("", "exptrigsimp(S(1)/2*exp(-p)*(exp(x) - exp(-x))**-2 + -(1 - exp(2*p))**-2)"),
    ("", "trigsimp(cos(x + -y)*sin(y)*sin(y) + 2*cos(x - y)*cos(x))"),
    ("", "exptrigsimp((1 + exp(x))**-2 + -3*exp(2*x - y))"),
    (
        "",
        "exptrigsimp(exp(x)**2*sin(x + pi/3) + -cos(x + y)**-1*sinh(x - y)*sinh(2*pi/7) + 2*sin(x + pi)**2*cos(y)**-2 + sqrt(2)*sinh(y) + -1)",
    ),
    ("", "exptrigsimp(sqrt(3)*cot(2*pi/7) + 2*csc(x + pi/3))"),
    ("", "simplify(atan2(cos(2*x - y), -cos(2*x - y)), inverse=True)"),
    ("", "exptrigsimp(x*exp(2*r)**2*(exp(x + -x) - exp(-x + -x)) + I*(exp(y) - 1))"),
    (
        "",
        "trigsimp(sqrt(2)*sec(x*y)*exp(p + pi/2)**2 + x*(1 + exp(x))**-1*sec(x)**2*tan(r))",
    ),
    ("", "trigsimp(sqrt(2)*sinh(p)*csc(x))"),
    ("", "exptrigsimp(2*(exp(I*r) - 1)*exp(-r)*tanh(p) + cos(p) + S(1)/2*tan(y)**-2)"),
    (
        "",
        "exptrigsimp(-(1 + exp(r))*(exp(x*y) - 1)**-1 + S(1)/2*exp(x + y + pi/4)**-2*(exp(2*x - y) - exp(-2*x - y)))",
    ),
    ("", "trigsimp(x*cos(p + pi/2) + cos(p)**2)"),
    (
        "",
        "trigsimp(-3*sinh(y + pi/6) + S(1)/2*sech(r)**3 + x*cos(y)**-1*sech(r + y)**S(1)/2*sin(x*y), method='fu')",
    ),
    ("", "simplify((cot(S(1)/2*x) + -1)**2)"),
    ("", "simplify(sqrt(3)*cos(x)**4*cosh(y)**3*sinh(x)**3 + x)"),
    (
        "",
        "exptrigsimp((sqrt(3)*cos(x)*sin(y)**2*cos(x/2)**2 + x*sin(x)**-2*cos(2*x + y)**3)**2)",
    ),
    (
        "",
        "exptrigsimp(f(sinh(r)*cot(p)**-1*(exp(x) - 1) + 0.5*exp(-2*x)*(exp(y) + exp(-y))*sec(S(3)/2*x)**2))",
    ),
    ("", "trigsimp(x*exp(x)**3 + -3*exp(y) + -(1 + exp(x*y))*coth(-2*p)**-1)"),
    (
        "",
        "exptrigsimp(2*exp(-2*x - y)*cos(S(1)/2*x) + -3*(exp(r + pi/2) - 1)*tan(x*y))",
    ),
    ("", "trigsimp(2*sin(x + pi/3) + 3*sin(x + y)*sin(2*x + y)*sin(pi/5))"),
    ("", "simplify(sqrt(2)*sin(3*y)*sin(pi/5) + sqrt(2)*sin(y)**4 + cosh(2*y))"),
    (
        "",
        "trigsimp(3*sin(y)**4*cos(y)*sin(pi/7) + 2*cos(2*x + y)*cos(y) + cos(y)**-1*sin(y)*cos(pi/5))",
    ),
    (
        "",
        "exptrigsimp(sqrt(0.5*(exp(p) - 1) + 0.5*(exp(y + pi/2) - exp(-y + pi/2)) + (exp(-2*x) + exp(--2*x))**-2*exp(-p)))",
    ),
    ("", "exptrigsimp(S(1)/2*(1 + exp(p)))"),
    ("", "trigsimp(cos(2*x - y) + sec(r + y)*coth(x + y + pi/4)**2, method='fu')"),
    (
        "",
        "exptrigsimp(sqrt(3)*sec(x + 2*y) + sqrt(2)*sec(x - y)*csc(x)**-1 + x*cos(y)*tan(q)**-1*cos(y))",
    ),
    (
        "",
        "trigsimp((sqrt(2)*sin(x - y) + S(1)/2*sin(x) + sin(-1*y))/(sin(S(1)/2*x) + 1))",
    ),
    ("", "exptrigsimp(-cos(2*x) + S(1)/2*sin(x))"),
    ("", "exptrigsimp(-exp(y + pi/2)*tan(x + 1)*exp(-y))"),
    ("", "simplify(coth(y)*exp(y)**-2*exp(-1*y) + sqrt(3)*exp(y)**-2*sinh(p)**-1)"),
    ("", "simplify(-cos(x) + -sin(x/2) + sqrt(2)*sin(y))"),
    ("", "simplify(I*exp(S(1)/2*p)**-2*(exp(r) + exp(-r)))"),
    ("", "trigsimp(atan2(sin(-2*y), cos(-2*y)), inverse=True)"),
    ("", "simplify(acos(cos(x)), inverse=True)"),
    (
        "",
        "trigsimp(2*(exp(2*x - y) - 1)*cos(x) + sqrt(2)*cosh(S(3)/2*p)**2*(exp(y) - exp(-y)))",
    ),
    ("", "trigsimp(-cot(2*x - y)*coth(p + pi/6) + 2*sin(y), method='fu')"),
    (
        "",
        "simplify(S(1)/2*exp(r + pi/2)**S(1)/2*(1 - exp(2*x*y))**S(1)/2*exp(-r) + S(1)/2*(exp(-2*r) - exp(--2*r))**2 + x*(exp(y + pi/6) - exp(-y + pi/6))*(1 - exp(2*x + y + pi/4))**2)",
    ),
    ("", "trigsimp(sqrt(2)*csc(y) + 3*csc(y) + sin(x + y))"),
    (
        "",
        "exptrigsimp(exp((S(1)/2*csch(S(1)/2*p)*cot(r)*(exp(r) - 1)**2 + (exp(y) + exp(-y))*cos(2*y)**3*coth(2*x - y)**2)/((exp(r) + exp(-r))**2 + 1)))",
    ),
    ("", "trigsimp(acsc(csc(p)) + I*cos(x + y + pi/4)*cot(I*y), inverse=True)"),
    (
        "",
        "trigsimp(sec(S(1)/2*x) + 2*sec(2*y)**-1*cot(2*y) + sqrt(2)*sin(2*x + y) + -sin(y)*cos(S(1)/2*x)**4)",
    ),
    ("", "simplify(atan2(sin(x*y), -sin(x*y)), inverse=True)"),
    (
        "",
        "simplify((0.5*(exp(3*y) - exp(-3*y))**-2 + S(1)/2*(exp(y) - exp(-y))*exp(-p)**2)/(x*exp(r)**3*exp(-p)*(exp(p) + exp(-p)) + 2))",
    ),
    ("", "trigsimp(acot(cot(x*y)), inverse=True)"),
    (
        "",
        "exptrigsimp(cos(y)**2 + sqrt(2)*sin(y)*sin(2*x + y) + sqrt(2)*sin(x)**2 + 2)",
    ),
    ("", "simplify((3*sin(x)*cos(S(1)/2*x) + cos(y))/(3*cos(pi/5)*cos(x + -y) + 1))"),
    (
        "",
        "trigsimp(-exp(x + y + pi/4) + S(1)/2*exp(-p)*cosh(y)**2*(1 - exp(2*2*x - y))**-1)",
    ),
    (
        "",
        "exptrigsimp(cosh(2*y) + sqrt(2)*cosh(x) + sqrt(2)*sinh(x + pi/3)**4*exp(2*y)**4)",
    ),
    ("", "exptrigsimp(-exp(x + y + pi/4)**3 + 0.5*exp(-S(1)/2*x))"),
    ("", "exptrigsimp((sin(y)*sin(x) + x*sin(y)**4 + 1)/(3*cos(x/2) + x))"),
    (
        "",
        "trigsimp(exp((tan(x + y + pi/4)*tanh(y) + tanh(y) + S(1)/2*coth(p)*cosh(x))/(tanh(2*y)*tanh(2*x - y)**2*sinh(x) + 2)), method='fu')",
    ),
    ("", "simplify(0.5*(exp(y) - 1)**S(1)/2*(1 - exp(2*p))*exp(2*r)**2)"),
    ("", "exptrigsimp(3*cos(y)*sin(x) + sin(x + -y) + 1)"),
    ("", "trigsimp(sqrt(3)*cos(3*x)*cos(y)**2 + 2*sin(-1*x)**-1)"),
    (
        "",
        "simplify(sqrt(2)*exp(-x + pi/6)*(exp(r + 1) + exp(-r + 1)) + (exp(2*p) - exp(-2*p))*exp(-r))",
    ),
    ("", "trigsimp(atan2(-cos(x + y), -sin(x + y)), inverse=True)"),
    ("", "trigsimp(x*sin(x) + cos(y)**4 + cot(x)*tan(x + pi)**2*sec(3*x))"),
    ("", "simplify(-(exp(y) - exp(-y))**2 + x*(1 + exp(r))**-1)"),
    (
        "",
        "exptrigsimp(3*cosh(y)*sinh(x + 2*y)*cos(y)**-1 + 2*sin(-1*y) + sinh(3*x)*cosh(x)*exp(y))",
    ),
    ("", "exptrigsimp(0.5*cos(3*x)*(exp(-2*y) - 1))"),
    (
        "",
        "simplify(log((0.5*(exp(-2*x) + exp(--2*x)))/((exp(2*x - y) + exp(-2*x - y))*exp(p) + -1)))",
    ),
    (
        "",
        "exptrigsimp(S(1)/2*exp(-y + pi)**2*(exp(p + pi/6) - exp(-p + pi/6))**-2 + 0.5*(1 + exp(r))*(exp(y) + exp(-y))*(exp(y) + exp(-y)))",
    ),
    (
        "",
        "exptrigsimp(-cos(pi/5) + sqrt(3)*cos(3*x) + x*sin(y)**2*sin(S(1)/2*y)**3*cos(x)**2)",
    ),
    ("", "exptrigsimp(tan(-1*x) + sqrt(3)*csc(pi/5) + x*csc(y)**2)"),
    ("", "trigsimp(3*cos(x + y)*cot(2*x) + -sec(2*x + y)*sec(-1*y)*cos(x - y))"),
    (
        "",
        "exptrigsimp((exp(I*r) + exp(-I*r)) + S(1)/2*(exp(y) - 1)**3*(exp(r + pi/6) + exp(-r + pi/6)) + -exp(-S(1)/2*r)**2)",
    ),
    ("", "trigsimp(-sec(x)*cot(r + -x) + I*sin(y + 1)*sin(x))"),
    ("", "simplify(sqrt(2)*exp(r + pi/6)**2 + (exp(x) + exp(-x))**-2 + 2*exp(-p))"),
    (
        "",
        "exptrigsimp(x*sin(x + pi/3)**-2 + -sinh(x + pi/4)*exp(x + y)**-1 + sqrt(3)*sinh(3*y)**4*exp(x)**4 + x)",
    ),
    ("", "trigsimp(f(-sinh(r) + -3*cosh(r)**-2), method='fu')"),
    (
        "",
        "exptrigsimp((3*tan(x - y)**2 + 2*cot(x)**-2*tan(x)**4*cos(x + y)**2 + 1)/(sqrt(2)*tan(x + pi)**4*csc(y)*tan(y) + -1))",
    ),
    (
        "",
        "trigsimp(sqrt(2)*(exp(2*x - y) + exp(-2*x - y))*cos(x*y) + cosh(3*x)**S(1)/2 + 2*exp(x)*exp(2*x - y)*tan(-2*y))",
    ),
    ("", "trigsimp(sin(p)*sin(y)**S(1)/2 + x*exp(x)**S(1)/2*exp(-2*p))"),
    (
        "",
        "exptrigsimp(sqrt(3)*sec(x + pi/2)*csc(y)**2*sec(x) + S(1)/2*cos(pi/7)*sec(x) + sqrt(3)*cot(pi/5)**3 + S(1)/2*cot(x + y)**-2)",
    ),
    ("", "exptrigsimp(sec(I*p)**-1 + -(exp(x) - 1)**S(1)/2*(exp(r) + exp(-r)))"),
    (
        "",
        "trigsimp((exp(-S(1)/2*x)**-1*cosh(x)**2*exp(p)**S(1)/2 + -(exp(p) - 1))/(I*cot(y) + 1))",
    ),
    ("", "simplify(-sin(x + -y)**2*sin(x))"),
    ("", "trigsimp(asec(sec(x)), inverse=True)"),
    ("", "trigsimp(I*sin(x*y)**3 + cosh(p), method='fu')"),
    (
        "",
        "exptrigsimp(-3*csch(3*y)*cot(x + y + pi/4)*(exp(x) - 1) + cosh(r) + -3*exp(x))",
    ),
    (
        "",
        "trigsimp(S(1)/2*sin(S(1)/2*y)*sec(r + 1)*cos(y + y) + 0.5*sin(2*x - y)**-1*cot(p)*sech(y)**-1 + -3*sin(x*y)**-2, method='fu')",
    ),
    ("", "simplify(sinh(y)**2*(1 + exp(I*p)) + x*(1 + exp(y + pi/6))*cos(-2*y))"),
    ("", "simplify(tanh(x - y)*tanh(y)**-1*cosh(x))"),
    ("", "simplify(sin(x + pi/4)**3*sin(y))"),
    (
        "",
        "exptrigsimp((exp(x*y) + exp(-x*y)) + (1 - exp(2*x*y)) + -exp(-y + -x)**-1*(exp(y) + exp(-y)))",
    ),
    ("", "trigsimp(0.5*(exp(p) + exp(-p))**S(1)/2 + x*sech(I*y)**2*sec(p))"),
    ("", "trigsimp(x*sin(r) + (exp(r) - 1))"),
    (
        "",
        "exptrigsimp((-sin(-1*x) + x*sinh(pi/7)*exp(y)**3*cos(x + 2*y))/(sinh(x) + 1))",
    ),
    ("", "trigsimp(atan2(-sin(S(1)/2*p), -sin(S(1)/2*p)), inverse=True)"),
    ("", "trigsimp(atan(tan(S(3)/2*y)), inverse=True)"),
    ("", "simplify(acos(cos(2*x - y)), inverse=True)"),
    (
        "",
        "exptrigsimp(3*sin(x)**2*cos(3*y)**4 + -sin(y) + sqrt(2)*cos(x)**-1 + x*sin(y)**2*cos(y))",
    ),
    ("", "exptrigsimp(2*exp(y)**2 + -3*sin(y)**-2)"),
    (
        "",
        "simplify(sqrt(3)*sinh(2*pi/7)*sinh(S(1)/2*y)*cosh(x + pi/4) + cosh(x)*exp(x/2)**3 + exp(pi/7)*exp(x) + -1)",
    ),
    (
        "",
        "exptrigsimp(sec(2*x + y)**2 + -sin(S(1)/2*x)**4*cot(pi/7)**3*sec(x + pi/4) + cos(x + pi/4)*csc(x + pi)**2)",
    ),
    (
        "",
        "exptrigsimp((3*sin(x) + cos(y)**4*cot(x + pi/3)**-2 + sqrt(3)*cot(x + 2*y)**-2*cos(p))**2)",
    ),
    ("", "trigsimp((sqrt(2)*exp(S(1)/2*x))/(S(1)/2*cos(pi/7)**-2 + -1))"),
    (
        "",
        "exptrigsimp(-(exp(p) - 1)*(exp(r) - 1) + S(1)/2*(exp(p) - exp(-p))*(1 + exp(x*y)))",
    ),
    (
        "",
        "exptrigsimp(-cos(2*x + y)*cos(x + pi/3)**-1 + S(1)/2*sin(pi/5) + sqrt(3)*sin(x)*sin(x + pi/2)**4)",
    ),
    ("", "simplify(-exp(-r)**-1)"),
    (
        "",
        "exptrigsimp(S(1)/2*(exp(I*y) - 1)**-1*exp(p) + x*exp(-r)*exp(r)**-2*exp(-x))",
    ),
    ("", "simplify(I*exp(-p)*(exp(x) + exp(-x)) + sqrt(2)*(exp(S(1)/2*y) - 1)*exp(y))"),
    ("", "simplify(exp(y) + coth(pi/7)*sinh(pi/7) + x*tanh(x)*tanh(S(1)/2*x)**-1)"),
    ("", "trigsimp(-exp(2*x - y) + exp(y + pi/6)*exp(-x)*(exp(x*y) + exp(-x*y))**2)"),
    ("", "simplify(sin(S(1)/2*x))"),
    ("", "simplify(atan2(cos(S(1)/2*x), -sin(S(1)/2*x)), inverse=True)"),
    (
        "",
        "exptrigsimp(I*(exp(x) - exp(-x))*exp(p)**2*exp(-2*x - y) + exp(3*r)*exp(x + pi/2))",
    ),
    (
        "",
        "exptrigsimp(x*exp(-2*y)*sin(p) + S(1)/2*coth(x + y + pi/4)**2*(exp(S(1)/2*y) + exp(-S(1)/2*y)) + S(1)/2*exp(-p)*exp(S(1)/2*x)**3)",
    ),
    ("", "exptrigsimp(sqrt(2)*sinh(x))"),
    (
        "",
        "exptrigsimp(exp(exp(r)*(1 + exp(2*x - y))**2 + sqrt(2)*exp(x)*(exp(x) - 1) + (exp(x) + exp(-x))*(1 + exp(2*y))**2))",
    ),
    ("", "simplify(csc(x)*cot(y) + sqrt(2)*tan(y)**4)"),
    ("", "trigsimp(I*sin(p)*exp(y))"),
    (
        "",
        "trigsimp(Eq((csc(-2*r)*tan(x*y)**2*cot(p))/(S(1)/2*sin(p)*tan(3*x)*sinh(I*r)**3 + 1), I*coth(y + pi)**3*tanh(I*y)**-1))",
    ),
    (
        "",
        "simplify(sin(((exp(3*x) - exp(-3*x))*exp(r)**-1 + S(1)/2*exp(x + y + pi/4)**-2*exp(-r))/(-exp(y)**-2 + 2)))",
    ),
    (
        "",
        "trigsimp(sqrt(2)*cosh(x + y)**2*coth(S(3)/2*y) + -sinh(p) + -sin(2*y)*cot(r)**-1*cosh(y), method='fu')",
    ),
    ("", "trigsimp(atan(tan(y)), inverse=True)"),
    ("", "trigsimp(atan2(-sin(p), -cos(p)), inverse=True)"),
    (
        "",
        "exptrigsimp((I*(exp(-2*p) - 1)**-1*(exp(x) + exp(-x)) + (1 - exp(2*y))*(exp(x) - 1)**S(1)/2)/(exp(y)**2 + x))",
    ),
    (
        "",
        "exptrigsimp(sec(S(1)/2*y) + S(1)/2*sin(x)**2 + 2*cot(2*x)*sin(y)**3 + sin(y)**-2*cos(2*x + y)**-2*csc(y)**2)",
    ),
    ("", "simplify(atan2(-cos(-2*r), -cos(-2*r)), inverse=True)"),
    ("", "trigsimp(sqrt(3)*tan(3*y)*cot(x)*sin(y)**3)"),
    ("", "trigsimp(sin(y)**-1*sin(x - y) + sqrt(2)*cosh(x + pi/2)*cos(2*y)**-2 + 2)"),
    ("", "simplify(atan2(-cos(y), cos(y)), inverse=True)"),
    (
        "",
        "simplify((S(1)/2*exp(y)*(exp(y) + exp(-y))**2)/(sqrt(2)*exp(x)*exp(2*p) + -1))",
    ),
    (
        "",
        "exptrigsimp((exp(-x)**3*(exp(r) + exp(-r))**-2 + I*(1 + exp(y + pi/6))**2*exp(-2*p) + 0.5*(1 + exp(p))**2*(1 - exp(2*I*y))**2*exp(-p))/(-(exp(x) - 1)**2*(exp(-2*r) + exp(--2*r))**3*(1 - exp(2*y))**2 + 2))",
    ),
    ("", "simplify(0.5*(1 - exp(2*x*y)) + csch(3*p))"),
    ("", "trigsimp(acos(cos(x*y)), inverse=True)"),
    (
        "",
        "exptrigsimp((S(1)/2*exp(-2*r) + -3*exp(p)*exp(-3*r))/(sqrt(2)*(exp(y) - exp(-y))**2 + -1))",
    ),
    ("", "exptrigsimp(I*(exp(y) + exp(-y))**3*exp(-x + y + pi/4))"),
    ("", "simplify(csc(x + pi/2))"),
    ("", "trigsimp(sqrt(2)*sin(2*pi/7)**3 + S(1)/2*cos(x)*sin(3*x) + x)"),
    ("", "exptrigsimp(-cos(y)*sin(y)**2 + S(1)/2*sin(y)*cos(x)**2)"),
    (
        "",
        "exptrigsimp(cos(y) + tan(x)**4*cot(q)*cot(x - y) + 2*csc(x + pi)*tan(y) + x)",
    ),
    ("", "simplify(-sinh(p)**2 + (exp(r + pi/6) - exp(-r + pi/6))*exp(-2*x)**-2)"),
    (
        "",
        "trigsimp(((S(1)/2*sin(y)**3*sec(y)*sin(y) + S(1)/2*sec(x))/(tan(y)*cos(y) + -1))**2)",
    ),
    ("", "simplify(cosh(r + pi/6))"),
    (
        "",
        "exptrigsimp(S(1)/2*(exp(x) + exp(-x)) + x*(exp(r) - 1)*exp(r)*exp(y) + 2*exp(-r)*exp(x + y + pi/4)*exp(x + y + pi/4)**3)",
    ),
    ("", "simplify(x*(exp(p + 1) - 1) + sqrt(2)*(exp(r) - 1)**S(1)/2*exp(x))"),
    (
        "",
        "exptrigsimp(sin(2*x)*sin(pi/7) + sqrt(3)*sin(y)*cos(y)*cos(x)**-2 + sqrt(2)*sin(3*y)**3)",
    ),
    (
        "",
        "exptrigsimp(log(x*(exp(2*x - y) + exp(-2*x - y))*(exp(y) - 1)**2*cos(x) + x*csc(x)*(1 - exp(2*y + -x))*cos(3*x) + S(1)/2*tanh(3*y)*cos(p + -x)**-2))",
    ),
    (
        "",
        "simplify(0.5*(exp(y) + exp(-y))**3*(1 + exp(r))**2 + exp(x*y)**-1*(exp(2*p) + exp(-2*p))*exp(2*x - y))",
    ),
    (
        "",
        "trigsimp((sin(x + pi/2)**2 + S(1)/2*sin(-1*y)*cos(x + y) + 1)/(sqrt(2)*sin(x + 2*y)*sin(q) + x))",
    ),
    ("", "trigsimp(cos(-1*y)*cos(x + 2*y) + sin(x))"),
    (
        "",
        "exptrigsimp((-3*(exp(y) + exp(-y))*exp(y) + exp(-x)*exp(x)**2)/((exp(2*x - y) - exp(-2*x - y))**2 + 2))",
    ),
    ("", "trigsimp(acot(cot(2*x - y)) + cot(2*x - y)*csc(x), inverse=True)"),
    ("", "trigsimp(0.5*csc(x + y + pi/4), method='fu')"),
    ("", "simplify(-sin(x)*sin(x)**3 + 3*sin(2*pi/7))"),
    ("", "simplify(sqrt(2)*cot(x)**2*tan(S(1)/2*x) + sec(x - y)*sin(x/2))"),
    ("", "exptrigsimp(S(1)/2*sin(q) + sqrt(2)*sin(y) + x)"),
    (
        "",
        "exptrigsimp(-cot(p)**2*sin(x)*csc(p)**-1 + csc(y)**4*sin(p)*sec(x + pi/3) + sqrt(2)*cos(-1*x)**-2)",
    ),
    ("", "exptrigsimp(-(1 - exp(2*r)) + 2*(1 - exp(2*2*p))**3)"),
    (
        "",
        "simplify(sqrt(2)*(exp(I*y) + exp(-I*y)) + 2*(exp(S(1)/2*r) - exp(-S(1)/2*r)))",
    ),
    ("", "trigsimp((sin(3*y))**2)"),
    (
        "",
        "trigsimp(Eq(sin(x*y)**-1 + x*cos(2*x - y)*tan(2*y), 2*sinh(y + y)*sec(y + pi)**S(1)/2 + -3*csch(x*y)))",
    ),
    ("", "trigsimp(atan2(cos(S(3)/2*x), sin(S(3)/2*x)), inverse=True)"),
    ("", "trigsimp(sqrt(3)*cos(2*pi/7) + cos(x)*csc(2*x + y) + sqrt(3)*cot(y))"),
    ("", "exptrigsimp(-exp(I*p) + x*(exp(-2*y) + exp(--2*y))**-2*exp(-p) + exp(y))"),
    ("", "exptrigsimp(S(1)/2*cos(x) + S(1)/2*sec(x)*csc(3*x))"),
    (
        "",
        "simplify((sqrt(2)*(exp(3*x) - exp(-3*x))*(exp(p) - exp(-p)) + x*(exp(p) + exp(-p)))/((exp(-2*p) - exp(--2*p))*(exp(p + y) + exp(-p + y)) + x))",
    ),
    ("", "exptrigsimp(cos(x + pi/3)*sinh(p) + -2)"),
    (
        "",
        "exptrigsimp(I*(exp(p) - exp(-p))*exp(I*x)**2 + exp(-2*r)**2*exp(2*x - y) + 0.5*exp(-S(3)/2*y)**-1)",
    ),
    ("", "trigsimp(acsc(csc(r)) + -cosh(x + y + pi/4), inverse=True)"),
    ("", "exptrigsimp(exp(-2*y) + x*exp(y)*(exp(x) + exp(-x))*exp(x)**2)"),
    ("", "exptrigsimp(-3*exp(x)*exp(r))"),
    ("", "exptrigsimp(sqrt(2)*sin(y) + sqrt(2)*cos(x)*cos(x + pi/2))"),
    ("", "exptrigsimp(tan(p)**4 + sqrt(2)*tan(y)**4 + 2)"),
    ("", "simplify(cot(2*x)*csc(pi/7) + sqrt(2)*tan(x)*csc(y)*sin(pi/5) + 1)"),
    ("", "exptrigsimp(-(exp(r) - 1)*(1 - exp(2*y)) + -exp(r + 1)**2*exp(-2*x))"),
    (
        "",
        "exptrigsimp(exp(r)*(exp(x + y + pi/4) - exp(-x + y + pi/4))**S(1)/2*(1 - exp(2*2*x - y))**-2)",
    ),
    ("", "trigsimp(atan2(sin(S(1)/2*y), -sin(S(1)/2*y)), inverse=True)"),
    ("", "exptrigsimp(S(1)/2*cot(x/2)**4*sin(x + y) + -1)"),
    (
        "",
        "exptrigsimp((S(1)/2*(exp(2*r) + exp(-2*r))**-2 + 0.5*(exp(S(3)/2*y) + exp(-S(3)/2*y))*(exp(3*y) - 1)**2*(exp(p) + exp(-p))**S(1)/2)/(x*(exp(S(3)/2*r) - 1)*exp(p + y) + 2))",
    ),
    ("", "simplify(sqrt(2)*cot(S(1)/2*y)**-1*tan(y) + x*sec(S(1)/2*x) + sin(y))"),
    ("", "trigsimp(asin(sin(I*r)), inverse=True)"),
    (
        "",
        "exptrigsimp((exp(x)**4*cos(x + pi)**-2 + cos(S(1)/2*y)**3*sinh(y)*sinh(x) + sin(x)**2*cosh(y))**2)",
    ),
    ("", "exptrigsimp((3*cos(x - y))/(x*sin(pi/5)**-1*sinh(x + pi) + -1))"),
    ("", "trigsimp((cos(x + pi/3))**2)"),
    (
        "",
        "trigsimp(S(1)/2*sinh(x + pi/2)**-2*sin(2*x - y) + 2*csch(r)**2*cos(S(3)/2*p)*tanh(r), method='fu')",
    ),
    (
        "",
        "exptrigsimp((2*sinh(x) + exp(y)**3*sin(pi/7)**-2*sin(y) + cos(x)*sin(x)**-1 + sqrt(3)*cos(x + 2*y) + 2)/(S(1)/2*cos(p)*cosh(y) + -1))",
    ),
    (
        "",
        "exptrigsimp(x*cos(x)**4 + sin(x) + sqrt(3)*sin(y)**-2*cos(2*y)*sin(3*x)**3 + -2)",
    ),
    (
        "",
        "simplify(log(2*(1 + exp(y + pi/2))**3*exp(I*y) + (exp(-2*y) - exp(--2*y))**3*(1 + exp(x + 1))**S(1)/2*(exp(r) + exp(-r))**-1))",
    ),
    ("", "exptrigsimp(sqrt(2)*cos(x)**S(1)/2)"),
    (
        "",
        "trigsimp(3*cosh(y) + cosh(y)**-2*exp(x + pi)**2 + sqrt(2)*cosh(y)*cos(x + pi/4))",
    ),
    ("", "trigsimp(exp((1 - exp(2*2*p)) + 2*(exp(y) + exp(-y))))"),
    ("", "simplify((sqrt(2)*exp(x))/(-3*(1 + exp(x + 1))**2 + 1))"),
    (
        "",
        "exptrigsimp(log((exp(-r)*tan(2*y)*tan(y) + exp(y))/(sqrt(2)*(1 - exp(2*r))*(1 + exp(y))*exp(y)**2 + 1)))",
    ),
    (
        "",
        "exptrigsimp(2*csc(x + 2*y)**3 + x*csc(x + pi)**-1*sec(y)*cot(2*x + y)**4 + sin(p)*csc(x))",
    ),
    ("", "simplify((x*cos(x) + x)/(3*cos(x)**2*sin(-1*x)**4 + 1))"),
    (
        "",
        "exptrigsimp(sqrt(2)*(1 - exp(2*I*y))**-2*(1 + exp(y))**-1 + x*exp(3*p)**-2*(exp(2*r) - 1)**2*exp(-p + y)**S(1)/2)",
    ),
    ("", "exptrigsimp((sqrt(2)*csc(S(1)/2*x))/(2*cot(x/2) + 1))"),
    (
        "",
        "exptrigsimp(I*(1 - exp(2*y))*exp(2*r) + (1 + exp(x*y))*(1 - exp(2*3*x))*exp(x)**S(1)/2)",
    ),
    ("", "exptrigsimp(cosh(x + pi/4) + sqrt(2)*cosh(x)*sinh(x))"),
    ("", "trigsimp(sqrt(S(1)/2*cosh(2*x)**2*sinh(2*x) + I*csc(x)**3), method='fu')"),
    (
        "",
        "trigsimp(S(1)/2*exp(-x + y + pi/4)**-1*(1 + exp(y))**3 + -3*exp(r)*(1 - exp(2*y)))",
    ),
    ("", "exptrigsimp(x*sin(x)*cosh(y) + S(1)/2*cos(y)*cos(x + pi)*cosh(x))"),
    ("", "simplify(-cos(y)*sin(3*y)**2)"),
    (
        "",
        "trigsimp((-3*csc(y) + x*csc(r)**2*coth(p)**-1*cos(2*x - y))/(cos(2*x - y)*sec(x + y + pi/4)**S(1)/2 + 2), method='fu')",
    ),
    ("", "simplify(-exp(y + 1) + -exp(y + 1)**2 + 0.5*exp(-r)*exp(2*x - y)**S(1)/2)"),
    ("", "exptrigsimp(-exp(-y + -x)**2*exp(-r))"),
    ("", "exptrigsimp(sqrt(3)*exp(x) + cosh(3*y)**2*coth(y)*sinh(x))"),
    ("", "exptrigsimp(exp(p + 1) + 2*(exp(p) - 1)**3*exp(p)**-2 + -(1 + exp(r + y)))"),
    ("", "simplify(x*cot(q)*tan(3*y) + 2*sin(y)*cos(x + pi/3) + x)"),
    ("", "exptrigsimp(2*exp(x*y) + 2*(exp(x) - 1)**2)"),
    ("", "exptrigsimp(I*exp(-r) + exp(p))"),
    (
        "",
        "exptrigsimp(sqrt(2)*cos(y)*exp(x + pi/2) + sqrt(2)*cos(y)*sin(3*y)**2 + -cos(2*y) + -sin(x + pi/2)**-1 + 2)",
    ),
    ("", "trigsimp(sqrt(S(1)/2*sec(-2*p) + I*sin(r)))"),
    ("", "simplify((1 - exp(2*3*y))*(1 + exp(p)) + exp(y + y)*(exp(y) + exp(-y)))"),
    ("", "trigsimp(sin(x)**4 + -sin(x + pi/2)**3 + -exp(3*y)**-2)"),
    ("", "trigsimp(2*exp(-r) + (exp(p) - exp(-p)))"),
    (
        "",
        "simplify((-3*(exp(x + y + pi/4) - exp(-x + y + pi/4)) + 2*(exp(2*r) + exp(-2*r)))/(-3*(1 + exp(x*y)) + -1))",
    ),
    ("", "simplify(2*exp(-y) + (1 - exp(2*x*y)) + 0.5*exp(-x + pi/2)*exp(-S(1)/2*r))"),
    ("", "exptrigsimp((S(1)/2*cos(y)**-1 + sinh(x) + 3*cos(x)*cos(p)*sin(x + pi))**2)"),
    ("", "exptrigsimp((sin(x))/(sqrt(3)*sin(S(1)/2*x)**4 + 1))"),
    ("", "exptrigsimp(exp(p)*exp(-2*p)**3)"),
    (
        "",
        "simplify((sqrt(2)*(exp(x) + exp(-x))*cosh(y)*csc(p) + cot(x*y)**-2*csc(r + pi/2))/(0.5*(1 + exp(2*x)) + 2))",
    ),
    (
        "",
        "trigsimp(I*(1 + exp(2*r)) + 0.5*(1 + exp(y + pi))**2*exp(y + pi)**-1*exp(S(1)/2*x) + I*exp(-S(3)/2*y)*(1 + exp(y))**S(1)/2)",
    ),
    ("", "simplify((3*cos(x/2)*cos(-1*x) + 2*cos(-1*x)*sin(x))/(x*cos(y) + x))"),
    ("", "simplify(atan(tan(p)), inverse=True)"),
    (
        "",
        "exptrigsimp(cosh(y)**3 + 3*cos(x - y)**2*cos(y) + x*sin(x + -y) + 2*cos(x + pi/3)**2*sinh(x + pi))",
    ),
    ("", "exptrigsimp((cos(y) + -sec(3*x)*sin(x + pi/3)**2)/(sin(2*pi/7) + -1))"),
    (
        "",
        "simplify((-3*exp(-x*y)**3 + sqrt(2)*cos(r))/(cot(x + y + pi/4)*(exp(p) + exp(-p))**-2 + -1))",
    ),
    ("", "exptrigsimp(-cos(x/2)**3 + 2*cos(x) + -cos(x) + -2)"),
    ("", "simplify((csc(I*y)*cosh(x*y)**2)/(x*(exp(y) - 1)**-2 + x))"),
    (
        "",
        "simplify((sin(y)*cos(pi/5)**3 + 2*sin(x)**-1)/(2*cos(S(1)/2*y)*cos(x)*cos(x) + x))",
    ),
    ("", "simplify(asin(sin(x + y + pi/4)), inverse=True)"),
    ("", "exptrigsimp(cos(x) + x*cos(3*x)**-1 + S(1)/2*sin(y)**4*cos(3*y))"),
    ("", "trigsimp(S(1)/2*sinh(p)*cos(x)**-2, method='fu')"),
    ("", "trigsimp(S(1)/2*cos(x + pi/3)*cos(S(1)/2*y)**-2*cos(x - y) + 3*sin(x))"),
    ("", "trigsimp(asin(sin(r)) + -3*csch(S(3)/2*p)*cos(I*y), inverse=True)"),
    (
        "",
        "simplify(exp(I*(exp(3*r) - 1)**-1*exp(3*x) + S(1)/2*exp(r)*exp(-x) + -exp(r)))",
    ),
    (
        "",
        "simplify(exp(x + y + pi/4)**-2 + -3*(exp(2*p) - exp(-2*p))*(1 - exp(2*r))**2*exp(r)**-2)",
    ),
    (
        "",
        "exptrigsimp(exp(y + pi/6)*exp(y) + exp(r)*(1 - exp(2*y + 1))**-1 + 0.5*(exp(2*x - y) + exp(-2*x - y))**2*(1 + exp(x)))",
    ),
    ("", "exptrigsimp((exp(-2*y) + exp(--2*y))**2*exp(p) + S(1)/2*exp(-y + pi)**3)"),
    (
        "",
        "trigsimp((exp(3*y) + S(1)/2*tanh(-1*x)*coth(S(1)/2*y))/(sqrt(3)*sinh(2*x) + -1))",
    ),
    (
        "",
        "exptrigsimp((S(1)/2*(1 + exp(y))**2 + I*exp(y + pi/2)**S(1)/2*exp(-x)*exp(p + pi/6))/(-3*(1 + exp(r + -x))*exp(x)**2 + -1))",
    ),
    (
        "",
        "exptrigsimp(exp(-3*x)**-2*(exp(S(1)/2*x) - 1)**3*(exp(r) + exp(-r)) + sqrt(2)*(1 - exp(2*y)))",
    ),
    ("", "simplify(cosh(p + -x)**S(1)/2*tanh(p))"),
    ("", "trigsimp(cos(3*x) + x*csc(x)**2*sec(x/2)*csc(y))"),
    ("", "exptrigsimp((x*sin(x + pi/3)**2 + sin(x))**2)"),
    ("", "exptrigsimp(-3*exp(-p)**-2*exp(p)**2*exp(p)**-2 + -exp(p + -x))"),
    ("", "exptrigsimp(I*(1 - exp(2*r)) + tan(x*y)**-2*cos(x)*tanh(r))"),
    ("", "trigsimp(sin(I*(exp(y) - exp(-y))**2*(1 + exp(y))**-1))"),
    ("", "trigsimp(3*sin(x))"),
    ("", "simplify(I*(exp(p) - exp(-p)))"),
    ("", "trigsimp(0.5*exp(y))"),
    (
        "",
        "simplify((0.5*exp(-y)*exp(r))/((exp(2*x - y) + exp(-2*x - y))*(exp(y) + exp(-y))**2 + -1))",
    ),
    (
        "",
        "exptrigsimp(-3*exp(x)**-1*(exp(p) + exp(-p)) + sqrt(2)*exp(x)**-1*exp(S(3)/2*r)**2 + sqrt(2)*exp(y + -x)*exp(-y + pi/6)**2)",
    ),
    (
        "",
        "simplify(log(0.5*(exp(y + pi/6) + exp(-y + pi/6))**3 + (exp(x) - exp(-x))**2*(exp(3*x) - 1)**2*(1 + exp(y))**2))",
    ),
    ("", "trigsimp(-exp(3*r)**3*(exp(x + y + pi/4) + exp(-x + y + pi/4)))"),
    ("", "exptrigsimp(sqrt(2)*sin(3*x)**4 + -cos(x + pi/4)*cos(q)**-2)"),
    (
        "",
        "exptrigsimp((exp(p) + exp(-p))*(exp(p) - 1) + -(exp(r) - exp(-r))**3 + 2*exp(y)*(exp(r + 1) - 1)**-2)",
    ),
    (
        "",
        "simplify(0.5*(exp(S(1)/2*y) + exp(-S(1)/2*y))**3*exp(r)**2 + (exp(x) - 1)*(exp(x) + exp(-x))**-1)",
    ),
    (
        "",
        "trigsimp(2*sin(S(3)/2*x)**-2*cos(S(3)/2*y) + sin(y)*sinh(-2*p)**3, method='fu')",
    ),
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
    expected = sympy_reference.expected(case, lambda: run(sympy, setup, src))
    actual = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, setup, src))
    if src == "simplify(eq.expand())":
        # The factored form is shorter; SymPy leaves the sum.
        x, y = sympy_bela.symbols("x y")
        assert actual == sympy_bela.srepr((x + 1) * (x + 2 * y) * 2)
        assert expected == sympy_bela.srepr(sympy_bela.expand((x + 1) * (x + 2 * y) * 2))
    else:
        assert actual == expected
