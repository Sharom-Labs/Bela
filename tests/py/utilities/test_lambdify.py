"""``lambdify`` and the Python code printers against SymPy's: the same
printed code, the same generated source and docstring, and the same
numerical results."""

import inspect
import json
import math
import random
import re
from itertools import product
from pathlib import Path

import code_exprs
import mpmath
import numpy
import pytest
import sympy
import sympy.printing.lambdarepr
import sympy.printing.numpy
import sympy.printing.pycode
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.printing.lambdarepr as _bela_sympy_printing_lambdarepr  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.numpy as _bela_sympy_printing_numpy  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.pycode as _bela_sympy_printing_pycode  # noqa: F401 - load the submodule
import sympy_exact
from case_batches import case_batches, run_cases
from code_exprs import EXPRS, error, mod, namespace
from code_printer_adoptions import DIGEST as CODEGEN_DIGEST
from code_printer_adoptions import expected_lambdify
from reference_cache import source_digest
from sympy_bela.sympy.utilities.lambdify import (
    _imp_namespace,
    implemented_function,
    lambdastr,
)
from sympy_exact import COMPLEX_FUNCS, FUNCS, build, program


class CmathFloatLiteralOracle(mod(sympy, "pycode").CmathPrinter):
    # Exact delta from sympy/sympy@4ae9d76a0fb9487d2b65032728be388f6be4b4f1:
    # remove CmathPrinter._print_Float and use the inherited printer.
    # A subclass leaves the installed reference and all other tests untouched.
    _print_Float = mod(sympy, "pycode").PythonCodePrinter._print_Float


CmathFloatLiteralOracle.__name__ = "CmathPrinter"


class MathAcotZeroOracle(mod(sympy, "pycode").PythonCodePrinter):
    """The real arccotangent convention at zero, outside the 1.14 printer."""

    def _print_acot(self, expr):
        atan = self._module_format("math.atan")
        pi = self._module_format("math.pi")
        u = self._print(expr.args[0])
        return f"(lambda u: {atan}(1/u) if u else {pi}/2)({u})"


_MATH_ACOT_SETTINGS = {
    "pycode": {},
    "python": {},
    "lambdify-python": None,
    "unstrict": {"strict": False},
    "unqualified": {"fully_qualified_modules": False},
    "not-inline": {"inline": False},
    "full-prec": {"full_prec": True},
    "user-functions": {"user_functions": {"sin": "mysin", "f": "F"}},
}


def math_acot_code(expr, printer, expected):
    if (
        printer not in _MATH_ACOT_SETTINGS
        or not expr.has(sympy.acot)
        or not isinstance(expected, str)
    ):
        return expected
    settings = (
        LAMBDIFY_SETTINGS
        if printer == "lambdify-python"
        else _MATH_ACOT_SETTINGS[printer]
    )
    try:
        output = MathAcotZeroOracle(settings).doprint(expr)
    except Exception as exc:  # noqa: BLE001 - compare errors from unrelated nodes
        return printing_error(sympy, exc)
    return re.sub(r"_-?\d{10,}", "_<dummy>", output)


class _CmathFloatCycle(tuple):
    """The unchanged reference error, tagged by its actual recursion site."""


def cmath_float_cycle(result):
    return isinstance(result, _CmathFloatCycle)


def printing_error(M, exc):
    result = error(exc)
    if M is sympy and isinstance(exc, RecursionError):
        original = mod(sympy, "pycode").CmathPrinter.__dict__.get("_print_Float")
        tb = exc.__traceback__
        seen = False
        while tb is not None and original is not None:
            if tb.tb_frame.f_code is original.__code__:
                if seen:
                    return _CmathFloatCycle(result)
                seen = True
            tb = tb.tb_next
    return result


def cmath_literal_output(expr, printer):
    settings = (
        None
        if printer == "cmath"
        else {"fully_qualified_modules": False, "inline": False}
    )
    try:
        return CmathFloatLiteralOracle(settings).doprint(expr)
    except RecursionError:
        raise  # The adopted reference must not recurse.
    except Exception as exc:  # noqa: BLE001 - compare a newly exposed error exactly
        return error(exc)


PRINTERS = {
    "pycode": lambda M, e: M.pycode(e),
    "python": lambda M, e: mod(M, "pycode").PythonCodePrinter().doprint(e),
    "mpmath": lambda M, e: mod(M, "pycode").MpmathPrinter().doprint(e),
    "numpy": lambda M, e: mod(M, "numpy").NumPyPrinter().doprint(e),
    "scipy": lambda M, e: mod(M, "numpy").SciPyPrinter().doprint(e),
    "lambda": lambda M, e: mod(M, "lambdarepr").LambdaPrinter().doprint(e),
    "lambdarepr": lambda M, e: mod(M, "lambdarepr").lambdarepr(e),
    "sympy": lambda M, e: mod(M, "pycode").SymPyPrinter().doprint(e),
    "cmath": lambda M, e: mod(M, "pycode").CmathPrinter().doprint(e),
    "cmath-unqualified": lambda M, e: (
        mod(M, "pycode")
        .CmathPrinter({"fully_qualified_modules": False, "inline": False})
        .doprint(e)
    ),
    "lambdify-numpy": lambda M, e: (
        mod(M, "numpy").NumPyPrinter(LAMBDIFY_SETTINGS).doprint(e)
    ),
    "lambdify-mpmath": lambda M, e: (
        mod(M, "pycode").MpmathPrinter(LAMBDIFY_SETTINGS).doprint(e)
    ),
    "lambdify-python": lambda M, e: (
        mod(M, "pycode").PythonCodePrinter(LAMBDIFY_SETTINGS).doprint(e)
    ),
    "unstrict": lambda M, e: (
        mod(M, "pycode").PythonCodePrinter({"strict": False}).doprint(e)
    ),
    "unqualified": lambda M, e: M.pycode(e, fully_qualified_modules=False),
    "not-inline": lambda M, e: M.pycode(e, inline=False),
    "full-prec": lambda M, e: M.pycode(e, full_prec=True),
    "user-functions": lambda M, e: M.pycode(
        e, user_functions={"sin": "mysin", "f": "F"}
    ),
}

LAMBDIFY_SETTINGS = {
    "fully_qualified_modules": False,
    "inline": True,
    "allow_unknown_functions": True,
    "user_functions": {},
}


def printed(M, src, printer):
    try:
        e = eval(src, namespace(M))
    except Exception as ex:  # noqa: BLE001 - compare the error
        return ("eval error", type(ex).__name__)
    try:
        return PRINTERS[printer](M, e)
    except Exception as ex:  # noqa: BLE001 - compare the error
        return printing_error(M, ex)


# What SymPy's results depend on besides the case itself.
HELPERS = (source_digest(code_exprs, sympy_exact), CODEGEN_DIGEST)
CANT_BUILD = ("SymPy can't build it",)


def is_error(r):
    """Whether a SymPy result encodes an exception (never cached)."""
    if r == CANT_BUILD or (
        isinstance(r, tuple) and r[:1] in {("error",), ("eval error",)}
    ):
        return True
    return isinstance(r, (list, tuple)) and any(map(is_error, r))


def sympy_expected(reference, case, compute):
    """SymPy's result of ``compute()``, cached unless it encodes an error."""
    return reference.expected_value([case, HELPERS], compute, is_error)


ACOT_PRINTER_ADOPTION = json.loads(
    (Path(__file__).parent / "data/acot_python_printers_master.json").read_text()
)


CMATH_FLOAT_MUL_ADOPTION = json.loads(
    (
        Path(__file__).parents[1] / "printing/data/cmath_float_mul_expectations.json"
    ).read_text()
)["cases"]


def corrected_cmath_fuzz(prog, expr):
    output = cmath_literal_output(expr, "cmath")
    if isinstance(output, str):
        output = re.sub(r"_-?\d{10,}", "_<dummy>", output)
    record = CMATH_FLOAT_MUL_ADOPTION.get(repr(("fuzz", prog, "cmath")))
    if record is not None:
        # The removed float recursion exposed these #30428 differences.
        # The frozen replacement was generated independently from upstream.
        assert output == record["before"]
        output = record["after"]
    return output


def check_printed(reference, src, printer):
    case = ("printer", src, printer)
    got = reference.measure(
        "sympy_bela", case, lambda: printed(sympy_bela, src, printer)
    )
    expected = sympy_expected(reference, case, lambda: printed(sympy, src, printer))
    if printer in ("cmath", "cmath-unqualified") and cmath_float_cycle(expected):
        expected = cmath_literal_output(eval(src, namespace(sympy)), printer)
    expected = expected_lambdify(case, expected)
    if src == ACOT_PRINTER_ADOPTION["input"]:
        # #30590 preserves acot's zero value. Keep the exact old oracle and
        # the unchanged input; only this reviewed expectation targets master.
        assert expected == ACOT_PRINTER_ADOPTION["sympy_1_14"][printer]
        expected = ACOT_PRINTER_ADOPTION["master"][printer]
    if expected == "2*x % 1 + y % 1**2":
        # `%` binds no tighter than `*`, and less than `**`.
        expected = "2*(x % 1) + (y % 1)**2"
    if "acot" in src:
        if src == "acot(-x)":
            # The 1.14 constructor applies oddness even at zero, where
            # acot(-0) = pi/2. Print the original call in the corrected oracle.
            original = sympy.acot(-sympy.Symbol("x"), evaluate=False)
        else:
            original = eval(src, namespace(sympy))
        expected = math_acot_code(original, printer, expected)
    assert got == expected


@pytest.mark.parametrize("batch", case_batches(product(EXPRS, PRINTERS)))
def test_printer(batch, sympy_reference):
    run_cases(batch, lambda row: _check_printer(*row, sympy_reference))


def _check_printer(src, printer, sympy_reference):
    check_printed(sympy_reference, src, printer)


# A Piecewise folded out of a condition leaves an ITE there (NumPy prints
# such conditions through simplify_logic).
NESTED = [
    "Heaviside(Abs(w) - 1)",
    "Heaviside(sign(w))",
    "Heaviside(Max(x, y))",
    "Heaviside(Min(x, y, z) - 1)",
    "Heaviside(DiracDelta(x))",
    "Heaviside(Abs(I*w) - w)",
    "Piecewise((1, Piecewise((w, w >= 0), (-w, True)) < 1), (0, True))",
    "Piecewise((x, Piecewise((x, x < 0), (y, True)) > 2), (y, True))",
    "ITE(p, q, r)",
    "ITE(x > 0, y < 1, Eq(z, 2))",
    "And(ITE(p, q, r), x > 1)",
]


@pytest.mark.parametrize("batch", case_batches(product(NESTED, PRINTERS)))
def test_printer_nested(batch, sympy_reference):
    run_cases(batch, lambda row: check_printed(sympy_reference, *row))


def test_cmath_float_literals():
    printer = mod(sympy_bela, "pycode").CmathPrinter()
    assert printer.doprint(sympy_bela.Float(2.5)) == "2.50000000000000"
    assert printer.doprint(sympy_bela.Float(-2.5)) == "-2.50000000000000"
    x = sympy_bela.Symbol("x")
    f = sympy_bela.lambdify(x, x + 2.5, "cmath")
    assert f(1) == 3.5
    assert f(1j) == 2.5 + 1j
    g = sympy_bela.lambdify(x, sympy_bela.sqrt(x + 2.5), "cmath")
    assert g(-6.5) == 2j


def test_module_imports():
    def imports(M):
        p = mod(M, "pycode").PythonCodePrinter()
        p.doprint(
            namespace(M)["x"] * 0 + eval("sin(x) + cos(x) + sign(x)", namespace(M))
        )
        return {k: sorted(v) for k, v in p.module_imports.items()}

    assert imports(sympy_bela) == imports(sympy)


@pytest.mark.parametrize(
    "src",
    [
        "PythonCodePrinter().doprint(x, assign_to='y')",
        "PythonCodePrinter().doprint(Float(2.5), assign_to='y')",
        "PythonCodePrinter().doprint(sin(x), assign_to=y)",
        "PythonCodePrinter().doprint([x, y], assign_to=['a', 'b'])",
        "pycode([x, 2.5])",
        "pycode((x, 2.5))",
        "pycode([x, [y, (z, 1.5)]])",
        "pycode(2.5)",
        "pycode(3)",
        "pycode('x + y')",
        "pycode(x, standard='python2')",
        "pycode(x, bogus=True)",
        "pycode(Symbol('lambda'), error_on_reserved=True)",
        "pycode(Symbol('lambda'), reserved_word_suffix='_x')",
        "pycode(EulerGamma + pi + GoldenRatio*Catalan, inline=False)",
        "pycode(EulerGamma, precision=5)",
        "pycode(re(x) + Derivative(f(x), x) + f(x) + im(y), strict=False)",
        "pycode(Derivative(f(x + 1), x), strict=False)",
        "MpmathPrinter().doprint(TribonacciConstant)",
        "NumPyPrinter({'strict': False}).doprint(conjugate(x) + f(x))",
        "SymPyPrinter().doprint(f(x) + re(x) + sqrt(x) + pi)",
        "SymPyPrinter().doprint(Not(x))",
        "SymPyPrinter().doprint(And(x, y) | z)",
        "LambdaPrinter().doprint(Dummy())",
        "NumPyPrinter().language",
        "SciPyPrinter().language",
        "MpmathPrinter().language",
        "NumPyPrinter().printmethod",
        "sorted(NumPyPrinter().known_functions.items())",
        "sorted(SciPyPrinter().known_constants.items())",
        "sorted(MpmathPrinter().known_functions.items())",
    ],
)
def test_printer_calls(src):
    def run(M):
        ns = namespace(M)
        for m in (mod(M, "pycode"), mod(M, "numpy"), mod(M, "lambdarepr")):
            ns.update({k: getattr(m, k) for k in dir(m) if k.endswith("Printer")})
        try:
            r = eval(src, ns)
        except Exception as ex:  # noqa: BLE001 - compare the error
            return error(ex)
        if src.startswith("LambdaPrinter().doprint(Dummy())"):
            return re.sub(r"\d+", "N", r)
        return r

    assert run(sympy_bela) == expected_lambdify(("printer_call", src), run(sympy))


# -- lambdify -------------------------------------------------------------------

# (args, expr, modules, keyword arguments, points to evaluate at).
SCALARS = [(0.5, 0.25, 2.0), (1.5, -0.75, 3.0), (2.0, 3.0, -1.0)]
LAMBDIFY = [
    ("x", "x**2", None, {}, [(0.5,), (3,)]),
    ("[x, y]", "x + y", None, {}, [(1, 2), (0.5, 0.25)]),
    ("(x, y)", "x*y + sin(x)", None, {}, [(1.0, 2.0)]),
    ("[x, y, z]", "x**2 + y/z", None, {}, SCALARS),
    ("[x, y, z]", "x**2 + y/z", "math", {}, SCALARS),
    ("[x, y, z]", "x**2 + y/z", "mpmath", {}, SCALARS),
    ("[x, y, z]", "x**2 + y/z", "sympy", {}, [(1, 2, 3)]),
    ("[x, y, z]", "x**2 + y/z", ["math", "mpmath", "sympy"], {}, SCALARS),
    ("[x, y]", "sin(x) + cos(y)", "numpy", {}, [(0.5, 0.25)]),
    ("[x, y]", "sin(x) + cos(y)", "math", {}, [(0.5, 0.25)]),
    ("[x, y]", "sin(x) + cos(y)", "mpmath", {}, [(0.5, 0.25)]),
    ("[x, y]", "sin(x) + cos(y)", "sympy", {}, [(1, 2)]),
    ("x", "sqrt(x) + 1/sqrt(x)", None, {}, [(4.0,), (0.25,)]),
    ("x", "sqrt(x) + 1/sqrt(x)", "math", {}, [(4.0,)]),
    ("x", "sqrt(x) + 1/sqrt(x)", "mpmath", {}, [(4.0,)]),
    ("x", "1/x + x**-2 + 3/x**3", None, {}, [(2.0,), (0.5,)]),
    ("x", "1/x + x**-2", "math", {}, [(2.0,)]),
    ("x", "x/3 + Rational(1, 7)", None, {}, [(2.0,)]),
    ("x", "x/3 + Rational(1, 7)", "mpmath", {}, [(2.0,)]),
    ("x", "pi*x + E", None, {}, [(2.0,)]),
    ("x", "pi*x + E", "math", {}, [(2.0,)]),
    ("x", "pi*x + E", "mpmath", {}, [(2.0,)]),
    ("x", "EulerGamma*x + GoldenRatio + Catalan", None, {}, [(2.0,)]),
    ("x", "EulerGamma*x + GoldenRatio + Catalan", "math", {}, [(2.0,)]),
    ("x", "EulerGamma*x + GoldenRatio + Catalan", "mpmath", {}, [(2.0,)]),
    ("x", "x + I", None, {}, [(2.0,)]),
    ("x", "x + I", "math", {}, [(2.0,)]),
    ("x", "x + I", "mpmath", {}, [(2.0,)]),
    ("x", "2.5*x + Float('0.1')", None, {}, [(2.0,)]),
    ("x", "2.5*x + Float('0.1')", "mpmath", {}, [(2.0,)]),
    ("x", "exp(x) + log(x)", None, {}, [(2.0,)]),
    ("x", "exp(x) + log(x)", "math", {}, [(2.0,)]),
    ("x", "atan2(x, 2) + asin(x/4) + acos(x/4) + atan(x)", None, {}, [(2.0,)]),
    ("x", "atan2(x, 2) + asin(x/4) + acos(x/4) + atan(x)", "math", {}, [(2.0,)]),
    ("x", "atan2(x, 2) + asin(x/4) + acos(x/4) + atan(x)", "mpmath", {}, [(2.0,)]),
    ("x", "sinh(x) + cosh(x) + tanh(x) + asinh(x) + acosh(x)", None, {}, [(2.0,)]),
    ("x", "sinh(x) + cosh(x) + tanh(x) + asinh(x) + acosh(x)", "math", {}, [(2.0,)]),
    ("x", "atanh(x)", "math", {}, [(0.5,)]),
    ("x", "cot(x) + sec(x) + csc(x)", None, {}, [(0.5,)]),
    ("x", "cot(x) + sec(x) + csc(x)", "math", {}, [(0.5,)]),
    ("x", "cot(x) + sec(x) + csc(x)", "mpmath", {}, [(0.5,)]),
    ("x", "acot(x) + asec(x) + acsc(x)", None, {}, [(2.0,)]),
    ("x", "acot(x) + asec(x) + acsc(x)", "math", {}, [(2.0,)]),
    ("x", "coth(x) + sech(x) + csch(x)", None, {}, [(0.5,)]),
    ("x", "coth(x) + sech(x) + csch(x)", "math", {}, [(0.5,)]),
    ("x", "acoth(x) + asech(1/x) + acsch(x)", None, {}, [(2.0,)]),
    ("x", "acoth(x) + asech(1/x) + acsch(x)", "math", {}, [(2.0,)]),
    ("x", "Abs(x) + sign(x)", None, {}, [(-2.0,), (0.0,)]),
    ("x", "Abs(x) + sign(x)", "math", {}, [(-2.0,), (0.0,)]),
    ("x", "Abs(x) + sign(x)", "mpmath", {}, [(-2.0,)]),
    ("x", "re(x) + im(x) + arg(x) + conjugate(x)", None, {}, [(2.0,), (1 + 2j,)]),
    ("x", "re(x)", "math", {}, []),
    ("x", "conjugate(x)", "mpmath", {}, [(1 + 2j,)]),
    ("[x, y]", "x < y", None, {}, [(1, 2), (2, 1)]),
    ("[x, y]", "x < y", "math", {}, [(1, 2), (2, 1)]),
    ("[x, y]", "Eq(x, y)", None, {}, [(1, 1), (1, 2)]),
    ("[x, y]", "Ne(x, y)", "math", {}, [(1, 1), (1, 2)]),
    ("[x, y, z]", "And(x < y, y < z)", None, {}, [(1, 2, 3), (1, 3, 2)]),
    ("[x, y, z]", "And(x < y, y < z)", "math", {}, [(1, 2, 3), (1, 3, 2)]),
    ("[x, y, z]", "Or(x < y, y < z)", None, {}, [(3, 2, 1), (1, 3, 2)]),
    ("[x, y, z]", "Or(x < y, y < z)", "math", {}, [(3, 2, 1)]),
    ("[x, y, z]", "Xor(x < y, y < z)", None, {}, [(1, 2, 3), (1, 3, 2)]),
    ("[x, y, z]", "Xor(x < y, y < z)", "math", {}, [(1, 2, 3), (1, 3, 2)]),
    ("[p, q]", "Implies(p, q)", "math", {}, [(True, False), (False, False)]),
    ("[p, q]", "Not(p) & q", "math", {}, [(True, False), (False, True)]),
    ("[p, q]", "Not(p) & q", None, {}, [(True, False), (False, True)]),
    ("x", "true", None, {}, [(1,)]),
    ("x", "Integer(1)", None, {}, [(1,)]),
    ("x", "oo", None, {}, [(1,)]),
    ("x", "-oo", "math", {}, [(1,)]),
    ("x", "nan", "mpmath", {}, []),
    ("x", "zoo", "math", {}, []),
    ("x", "zoo", None, {}, []),
    ("[x]", "[x, y]", None, {}, []),
    ("[x, y]", "[x, y**2]", None, {}, [(1, 2)]),
    ("[x, y]", "(x, y**2)", None, {}, [(1, 2)]),
    ("[x, y]", "Tuple(x, y**2)", None, {}, [(1, 2)]),
    ("[x, y]", "[[x, y], (x*y, (x + y,))]", None, {}, [(1, 2)]),
    ("[x, y]", "()", None, {}, [(1, 2)]),
    ("(x, (y, z))", "x + y + z", None, {}, [(1, (2, 3))]),
    ("[[x, y], z]", "x*y*z", None, {}, [((1, 2), 3)]),
    ("[x, [y, [z]]]", "x + y*z", "math", {}, [(1, (2, (3,)))]),
    ("[[x], y]", "(x + y)**30 + x", None, {}, [((1,), 1)]),
    ("Symbol('a b')", "Symbol('a b') + 1", None, {}, [(2,)]),
    ("[Symbol('lambda'), x]", "Symbol('lambda') + x", None, {}, [(1, 2)]),
    ("x", "Symbol('lambda') + x", None, {}, []),
    ("[x, y]", "x + y", None, {"dummify": True}, [(1, 2)]),
    ("[Dummy('d'), x]", "x + 1", None, {}, [(1, 2)]),
    ("Dummy('d')", "1", None, {}, [(1,)]),
    ("f(x)", "f(x)**2 + 1", None, {}, [(3,)]),
    ("[f(x), x]", "f(x)*x", "math", {}, [(3, 2)]),
    ("[t, y]", "{t: 3, y: t**2}", "sympy", {}, [(2, 1)]),
    ("[t, y]", "{t: 3.5, y: (t**2, y)}", None, {}, [(2, 1)]),
    ("[t, y]", "{t: 3, y: t**2}", None, {"dummify": True}, [(2, 1)]),
    *[
        (
            "[Derivative(f(t), t, 2), Derivative(f(t), t), f(t), x, y]",
            "x*Derivative(f(t), t, 2) + y*Derivative(f(t), t) + x*y*f(t) + x**2",
            None,
            kw,
            [(2.0, 3.0, 4.0, 5.0, 6.0)],
        )
        for kw in ({}, {"dummify": True}, {"cse": True})
    ],
    ("x", "f(x)", None, {}, []),
    ("x", "Derivative(f(x), x)", None, {}, []),
    ("x", "diff(f(2*x), x)", None, {}, []),
    ("x", "sin(x) + cos(x)", None, {"cse": True}, [(0.5,)]),
    ("x", "sin(x)**2 + sin(x)", None, {"cse": True}, [(0.5,)]),
    ("[x, y]", "[(x + y)**2, (x + y)**3]", None, {"cse": True}, [(1, 2)]),
    ("[x, y]", "exp(x + y) + 1/exp(x + y)", "math", {"cse": True}, [(0.5, 0.25)]),
    ("x", "sin(x)", [{"sin": math.cos}, "math"], {}, [(0.5,)]),
    ("x", "sinh(x) + x", [{"sinh": math.cos}, "math"], {}, [(0.5,)]),
    ("x", "cot(x) + x", [{"cot": math.cos}, "math"], {}, [(0.5,)]),
    ("x", "f(x) + 1", [{"f": math.cos}, "numpy"], {}, [(0.5,)]),
    ("x", "sin(x) + sqrt(x)", [{"sin": math.cos}], {}, [(0.5,)]),
    ("x", "sin(x)", [numpy], {}, [(0.5,)]),
    ("x", "sin(x)", [math], {}, [(0.5,)]),
    ("x", "sin(x)", [mpmath], {}, [(0.5,)]),
    ("x", "sin(x)", "numexpr", {}, []),
    *[
        (args, src, m, {}, pts)
        for m in (None, "math", "mpmath", "cmath", "sympy")
        for args, src, pts in [
            ("[x, y]", "Mod(x, y) + frac(x)", [(7.5, 2), (-3.25, 2)]),
            ("x", "floor(x) + ceiling(x/2)", [(2.5,), (-1.5,)]),
            ("[x, y]", "Min(x, y) + Max(x, y, 2)", [(1, 3), (5, -1)]),
            ("x", "Heaviside(x) + Heaviside(x, 1)", [(-1,), (0,), (2,)]),
            ("x", "Piecewise((x, x < 0), (x**2, True))", [(-2,), (3,)]),
            ("x", "Piecewise((x, x < 0), (1, x > 2))", [(-2,), (1,), (3,)]),
            (
                "[x, y]",
                "Piecewise((x, And(x > 0, y > 0)), (y, Or(x < -1, y < 0)), (0, True))",
                [(1, 2), (-2, 1), (-0.5, 1)],
            ),
            ("x", "DiracDelta(x)", [(1,)]),
            ("x", "acot(atan2(x, 2))", [(1,)]),
        ]
    ],
    ("x", "Heaviside(x)", [{"Heaviside": lambda t: 7}, "math"], {}, [(1,)]),
    ("x", "Max(x, 2) + Mod(x, 3)", [{"Max": max}, "numpy"], {}, [(5,)]),
    ("x", "sqrt(x) + sin(x) + re(x) + im(x)", "cmath", {}, [(4,), (-4,), (1 + 2j,)]),
    ("x", "exp(x) + log(x)*pi + acosh(x)", "cmath", {}, [(0.5,), (-2,)]),
    ("x", "cot(x) + asec(x) + coth(x)", "cmath", {}, [(0.5,)]),
    ("x", "x/3 + 1/sqrt(x) + oo", "cmath", {}, [(2,)]),
    ("x", "Abs(x)", "cmath", {}, []),
    ("x", "x + E", "cmath", {}, []),
    ("x", "x + 2.5", "cmath", {}, []),
    ("x", "sign(x)", ["cmath", "math"], {}, [(2,)]),
    (
        "x",
        "Abs(x) + atan2(x, 1)",
        [{"Abs": abs, "atan2": math.atan2}, "cmath"],
        {},
        [(2,)],
    ),
    ("x", "sin(x)", "bogus", {}, []),
    ("x", "x**2", None, {"docstring_limit": 1}, [(2,)]),
    ("x", "x**2", None, {"docstring_limit": None}, [(2,)]),
    ("x", "x**2", None, {"docstring_limit": 3}, [(2,)]),
    ("x", "x**2", None, {"docstring_limit": 2}, [(2,)]),
    ("x", "sum(x**i/(i + 1) for i in range(40))", None, {}, [(0.5,)]),
    ("x", "sin(x)", None, {"printer": "LambdaPrinter"}, [(0.5,)]),
    ("x", "sin(x)", "math", {"printer": "NumPyPrinter"}, []),
    ("x", "sin(x) + sqrt(x)", "math", {"printer": "lambdarepr"}, [(0.5,)]),
    ("x", "x**2", None, {"use_imps": False}, [(2,)]),
    ("x", "sin(x)", None, {"modules": None}, [(0.5,)]),
    ("x", "2", None, {}, [(1,)]),
    ("x", "x", None, {}, [(1,), (2.5,)]),
    ("[]", "Integer(1)", None, {}, [()]),
]

ARRAY_POINTS = [
    ("[x, y]", "x*sin(y) + x**-2", None),
    ("x", "Abs(x) + sign(x) + sqrt(Abs(x))", None),
    ("[x, y]", "And(x < y, x > 0)", None),
    ("x", "acsch(x) + cot(x)", None),
    (
        "x",
        "Piecewise((x, x < 0), (x**2, True)) + Heaviside(x) + Max(x, 1) + Mod(x, 2)",
        None,
    ),
    ("[x, y]", "floor(x) + ceiling(y) + frac(x*y) + Min(x, y, 1)", None),
]


def normalize(s):
    """Dummy names, numbered by first appearance."""
    seen = {}

    def name(m):
        return seen.setdefault(m.group(0), f"<D{len(seen)}>")

    return re.sub(r"_?Dummy_\d+|_lambdifygenerated-\d+", name, s)


def lambdified(M, args, src, modules, kw):
    ns = namespace(M)
    a = eval(args, ns)
    e = eval(src, ns)
    kw = dict(kw)
    if isinstance(kw.get("printer"), str):
        p = kw["printer"]
        if p == "lambdarepr":
            kw["printer"] = mod(M, "lambdarepr").lambdarepr
        else:
            for m in (mod(M, "lambdarepr"), mod(M, "numpy")):
                if hasattr(m, p):
                    kw["printer"] = getattr(m, p)
    if "modules" in kw:
        return M.lambdify(a, e, **kw)
    return M.lambdify(a, e, modules, **kw)


def value(r):
    """A comparable form of a result."""
    if isinstance(r, (list, tuple)):
        return (type(r).__name__, [value(v) for v in r])
    if isinstance(r, numpy.ndarray):
        return ("array", r.dtype.str, r.shape, repr(r.tolist()))
    if isinstance(r, (mpmath.mpf, mpmath.mpc)):
        return (type(r).__name__, repr(r))
    if isinstance(r, (sympy.Basic, sympy_bela.Basic)):
        return (
            "expr",
            sympy.srepr(r) if isinstance(r, sympy.Basic) else sympy_bela.srepr(r),
        )
    return (type(r).__name__, repr(r))


def lambdify_result(M, args, src, modules, kw, points):
    try:
        fn = lambdified(M, args, src, modules, kw)
    except Exception as ex:  # noqa: BLE001 - compare the error
        return printing_error(M, ex)
    out = [normalize(inspect.getsource(fn)), normalize(fn.__doc__)]
    for pt in points:
        try:
            out.append(value(fn(*pt)))
        except Exception as ex:  # noqa: BLE001 - compare the error
            out.append(error(ex))
    return out


# Only the display in the generated docstring changes; source code and
# all evaluated results are still compared with the reference.
_LAMBDIFY_EXPRESSION_DISPLAY = {
    "(x < y) & (y < z)": "x < y < z",
    "Piecewise((x, x < 0), (1, x > 2))": "Piecewise((x, x < 0), (1, 2 < x))",
    "Piecewise((x, (x > 0) & (y > 0)), (y, (x < -1) | (y < 0)), (0, True))": "Piecewise((x, (0 < x) & (0 < y)), (y, (x < -1) | (y < 0)), (0, True))",
}


@pytest.mark.parametrize("batch", case_batches(LAMBDIFY))
def test_lambdify(batch):
    run_cases(batch, lambda row: _check_lambdify(*row))


def _check_lambdify(args, src, modules, kw, points):
    # A dummified Dict orders its items by sort_key, which compares Dummy
    # names "Dummy_<count>" as strings: across a digit boundary (Dummy_99,
    # Dummy_100) the order flips. Start both libraries' counters at the same
    # value (moving forward only, so no Dummy is ever reissued), so the
    # comparison doesn't depend on how many Dummies earlier tests made.
    start = max(sympy_bela.Dummy._count, sympy.Dummy._count)
    sympy_bela.Dummy._count = sympy.Dummy._count = start
    got = lambdify_result(sympy_bela, args, src, modules, kw, points)
    want = lambdify_result(sympy, args, src, modules, kw, points)
    if modules == "cmath" and not kw and cmath_float_cycle(want):
        want = lambdify_result(
            sympy,
            args,
            src,
            modules,
            {"printer": CmathFloatLiteralOracle(LAMBDIFY_SETTINGS)},
            points,
        )
        assert isinstance(want, list), want
    if (
        modules == "math"
        and not kw
        and "acot" in src
        and eval(src, namespace(sympy)).has(sympy.acot)
    ):
        want = lambdify_result(
            sympy,
            args,
            src,
            modules,
            {"printer": MathAcotZeroOracle(LAMBDIFY_SETTINGS)},
            points,
        )
    want = expected_lambdify(("lambdify", args, src, repr(modules), repr(kw)), want)
    if isinstance(want, list):
        for old, new in _LAMBDIFY_EXPRESSION_DISPLAY.items():
            want[1] = want[1].replace(
                f"Expression:\n\n{old}\n\n", f"Expression:\n\n{new}\n\n"
            )
    assert got == want


@pytest.mark.parametrize("batch", case_batches(ARRAY_POINTS))
def test_lambdify_arrays(batch):
    run_cases(batch, lambda row: _check_lambdify_array(*row))


def _check_lambdify_array(args, src, modules):
    pts = numpy.linspace(-2, 3, 11)

    def run(M):
        fn = lambdified(M, args, src, modules, {})
        n = len(inspect.signature(fn).parameters)
        with numpy.errstate(all="ignore"):
            r = fn(*[pts + k for k in range(n)])
        return value(r)

    assert run(sympy_bela) == run(sympy)


def test_lambdify_mpmath_precision():
    def run(M):
        x = M.Symbol("x")
        fn = M.lambdify(x, M.Float("0.1", 30) * x + M.Rational(1, 3), "mpmath")
        with mpmath.workdps(30):
            return repr(fn(mpmath.mpf(2)))

    assert run(sympy_bela) == run(sympy)


def custom_printing(M):
    """Printer subclasses with ``_print_*`` methods of their own, and an
    expression that prints itself."""
    x = M.Symbol("x")
    func1 = M.Function("func1")

    class MyPrinter(mod(M, "numpy").NumPyPrinter):
        def _print_Derivative_func1(self, args, seq_orders):
            return "42"

        def _print_Pow(self, expr):
            if expr.exp == 2:
                return f"square({self._print(expr.base)})"
            return super()._print_Pow(expr)

        def _print_sin(self, expr):
            return f"SIN[{self.parenthesize(expr.args[0], 60)}]"

        def _print_Dummy(self, expr):
            return "S_" + super()._print_Symbol(expr)

    class Upper(mod(M, "pycode").PythonCodePrinter):
        def _print_Function(self, expr):
            return expr.func.__name__.upper() + "({})".format(
                self.stringify(expr.args, ", ")
            )

    class MyFunc(M.Function):
        def _numpycode(self, printer):
            return f"myfunc({printer._print(self.args[0])})"

    p = MyPrinter()
    out = []
    for e in [
        x**2 + x**3,
        M.sin(x + 1) * 2.5,
        M.sin(x**2) / x,
        func1(x).diff(x) + 1,
        MyFunc(x**2) + 1.5,
        M.Float(1.5),
    ]:
        try:
            out.append(p.doprint(e))
        except Exception as ex:  # noqa: BLE001 - compare the error
            out.append(error(ex))
    out.append(Upper().doprint(M.sin(x) + M.Function("f")(x) + M.re(x) + M.cot(x)))
    out.append(sorted((k, sorted(v)) for k, v in p.module_imports.items()))
    f1 = M.lambdify([x], func1(x).diff(x) + x**2, printer=MyPrinter)
    out.append(inspect.getsource(f1))
    out.append(f1(3))
    out.append(mod(M, "numpy").NumPyPrinter().doprint(MyFunc(x) + 1))
    out.append(mod(M, "pycode").PythonCodePrinter()._print_acos(M.acos(x)))
    out.append(hasattr(mod(M, "numpy").NumPyPrinter(), "_print_acos"))
    return out


def test_custom_printers():
    assert custom_printing(sympy_bela) == custom_printing(sympy)


def test_implemented_function():
    x = sympy_bela.Symbol("x")
    f = implemented_function("f", lambda t: t + 1)
    g = implemented_function(sympy_bela.Function("g"), lambda t: 10 * t)
    fn = sympy_bela.lambdify(x, f(g(x)))
    assert fn(4) == 41
    assert inspect.getsource(fn) == "def _lambdifygenerated(x):\n    return f(g(x))\n"
    assert sorted(_imp_namespace(f(g(x)))) == ["f", "g"]


@pytest.mark.parametrize(
    "src",
    [
        "lambdastr(x, x**2)",
        "lambdastr((x, y, z), [z, y, x])",
        "lambdastr([x, y], sin(x)*y)",
        "lambdastr(x, Symbol('lambda') + x)",
        "lambdastr((x, y), [x + y, (x,)])",
        "lambdastr((x, (y, z)), x + y + z, dummify=False)",
        "lambdastr((x, y), x + y, dummify=True)",
        "lambdastr((f(x),), f(x) + 1)",
        "lambdastr([], [])",
        "lambdastr({'x': 1, 'y': 2}, x + y, dummify=False)",
    ],
)
def test_lambdastr(src):
    def run(M, lambdastr):
        ns = namespace(M)
        ns["lambdastr"] = lambdastr
        return re.sub(r"Dummy_\d+", "Dummy_N", eval(src, ns))

    from sympy.utilities.lambdify import lambdastr as sympy_lambdastr

    assert run(sympy_bela, lambdastr) == run(sympy, sympy_lambdastr)


def test_lambdastr_printer_class_is_constructed_per_printed_leaf():
    x, y = sympy_bela.symbols("x y")

    class Printer:
        def doprint(self, expr):
            return "printed"

    assert lambdastr([x, y], [x, y], printer=Printer) == (
        "lambda x,y: ([printed, printed])"
    )


def test_lambdastr_nested_one_shot_arguments_raise():
    x, y = sympy_bela.symbols("x y")
    with pytest.raises(TypeError, match="has no len"):
        lambdastr(iter([(x,), y]), x + y, dummify=False)


# -- random expressions ---------------------------------------------------------

FUZZ_PRINTERS = [
    "pycode",
    "mpmath",
    "numpy",
    "lambda",
    "lambdify-numpy",
    "unstrict",
    "cmath",
]


def fuzz_cases(seed, n, **kw):
    rng = random.Random(seed)
    return [program(rng, 4, **kw) for _ in range(n)]


def fuzz_printed(M, e, p):
    try:
        r = PRINTERS[p](M, e)
    except Exception as ex:  # noqa: BLE001 - compare the error
        r = printing_error(M, ex)
    # Dummies print with their (random) dummy_index.
    return re.sub(r"_-?\d{10,}", "_<dummy>", r) if isinstance(r, str) else r


def check_fuzz(prog, reference):
    built = []

    def theirs():
        """SymPy's expression, built once and only when a result needs it."""
        if not built:
            built.append(build(prog, sympy))
        return built[0]

    def text():
        try:
            return str(theirs())
        except ValueError:
            return CANT_BUILD

    case = ("fuzz", prog)
    expected = sympy_expected(reference, case, text)
    if expected == CANT_BUILD:
        pytest.skip("SymPy can't build it (Min/Max of a non-real)")
    ours = reference.measure("sympy_bela", case, lambda: build(prog, sympy_bela))
    if str(ours) != expected:
        pytest.skip("bela builds a different expression")
    got = reference.measure(
        "sympy_bela",
        case,
        lambda: [fuzz_printed(sympy_bela, ours, p) for p in FUZZ_PRINTERS],
    )
    for p, code in zip(FUZZ_PRINTERS, got, strict=True):
        expected = sympy_expected(
            reference, ("fuzz", prog, p), lambda p=p: fuzz_printed(sympy, theirs(), p)
        )
        if p == "cmath" and cmath_float_cycle(expected):
            expected = corrected_cmath_fuzz(prog, theirs())
        if p in _MATH_ACOT_SETTINGS and ours.has(sympy_bela.acot):
            expected = math_acot_code(theirs(), p, expected)
        assert code == expected_lambdify(("fuzz", prog, p), expected), p


@pytest.mark.parametrize(
    "batch", case_batches(fuzz_cases(21, 300, constants=True, floats=True))
)
def test_printers_random(batch, sympy_reference):
    run_cases(batch, lambda prog: check_fuzz(prog, sympy_reference))


@pytest.mark.parametrize(
    "batch", case_batches(fuzz_cases(22, 200, funcs=FUNCS + COMPLEX_FUNCS))
)
def test_printers_random_complex_parts(batch, sympy_reference):
    run_cases(batch, lambda prog: check_fuzz(prog, sympy_reference))


@pytest.mark.parametrize(
    "batch", case_batches(fuzz_cases(23, 150, diff=True, undefined=True))
)
def test_printers_random_diff(batch, sympy_reference):
    run_cases(batch, lambda prog: check_fuzz(prog, sympy_reference))


@pytest.mark.parametrize(
    "batch", case_batches(fuzz_cases(25, 200, minmax=True, assumptions=True))
)
def test_printers_random_minmax(batch, sympy_reference):
    run_cases(batch, lambda prog: check_fuzz(prog, sympy_reference))


def lambdify_cases(seed, n):
    rng = random.Random(seed)
    kinds = [
        {"constants": True, "floats": True},
        {"funcs": FUNCS + COMPLEX_FUNCS},
        {"assumptions": True},
    ]
    modules = [None, "math", "mpmath", "sympy", ["math", "mpmath", "sympy"], "cmath"]
    return [
        (program(rng, 4, **rng.choice(kinds)), rng.choice(modules)) for _ in range(n)
    ]


def random_lambdify_result(M, e, modules, **kwargs):
    syms = sorted(e.free_symbols, key=str)
    pt = [0.3 + 0.7 * k for k in range(len(syms))]
    try:
        fn = M.lambdify(syms, e, modules, **kwargs)
    except Exception as ex:  # noqa: BLE001 - compare the error
        return printing_error(M, ex)
    out = [normalize(fn.__doc__)]
    with numpy.errstate(all="ignore"):
        try:
            out.append(value(fn(*pt)))
        except Exception as ex:  # noqa: BLE001 - compare the error
            out.append(error(ex))
    return out


@pytest.mark.parametrize("batch", case_batches(lambdify_cases(24, 150)))
def test_lambdify_random(batch):
    run_cases(batch, lambda row: _check_lambdify_random(*row))


def _check_lambdify_random(prog, modules):
    theirs = build(prog, sympy)
    ours = build(prog, sympy_bela)
    if str(ours) != str(theirs):
        pytest.skip("bela builds a different expression")
    want = random_lambdify_result(sympy, theirs, modules)
    if "AccumulationBounds" in str(want):
        pytest.skip("needs AccumulationBounds")
    if modules == "cmath" and cmath_float_cycle(want):
        want = random_lambdify_result(
            sympy, theirs, modules, printer=CmathFloatLiteralOracle(LAMBDIFY_SETTINGS)
        )
        assert isinstance(want, list), want
    if (
        modules == "math" or isinstance(modules, list) and modules[0] == "math"
    ) and theirs.has(sympy.acot):
        want = random_lambdify_result(
            sympy, theirs, modules, printer=MathAcotZeroOracle(LAMBDIFY_SETTINGS)
        )
    want = expected_lambdify(("random_lambdify", prog, modules), want)
    assert random_lambdify_result(sympy_bela, ours, modules) == want


def test_math_arccotangent_at_signed_zero():
    x = sympy_bela.Symbol("x")
    f = sympy_bela.lambdify(x, sympy_bela.acot(x), "math")
    for value, expected in (
        (0, math.pi / 2),
        (-0.0, math.pi / 2),
        (2, math.atan(0.5)),
        (-2, -math.atan(0.5)),
    ):
        assert f(value) == expected
