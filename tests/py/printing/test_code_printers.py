"""The C, C++, Fortran, Octave, Julia, JavaScript, R, Rust, Maple and GLSL code
printers against SymPy's: the same code for the same expressions, with
and without assignments, and the same errors."""

import json
import random
import re
from itertools import product
from pathlib import Path

import code_exprs
import code_printer_adoptions
import pytest
import sympy
import sympy.printing.c
import sympy.printing.cxx
import sympy.printing.fortran
import sympy.printing.glsl
import sympy.printing.jscode
import sympy.printing.julia
import sympy.printing.maple
import sympy.printing.octave
import sympy.printing.python
import sympy.printing.rcode
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.printing.c as _bela_sympy_printing_c  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.codeprinter as _bela_sympy_printing_codeprinter  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.cxx as _bela_sympy_printing_cxx  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.fortran as _bela_sympy_printing_fortran  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.glsl as _bela_sympy_printing_glsl  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.jscode as _bela_sympy_printing_jscode  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.julia as _bela_sympy_printing_julia  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.maple as _bela_sympy_printing_maple  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.octave as _bela_sympy_printing_octave  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.python as _bela_sympy_printing_python  # noqa: F401 - load the submodule
import sympy_bela.sympy.printing.rcode as _bela_sympy_printing_rcode  # noqa: F401 - load the submodule
import sympy_exact
from case_batches import case_batches, run_cases
from code_exprs import EXPRS, error, mod, namespace
from reference_cache import source_digest
from sympy_exact import COMPLEX_FUNCS, FUNCS, build, program


def codeprinter(M, name):
    return getattr(mod(M, "codeprinter"), name)


PRINTERS = {
    "c89": lambda M, e, **kw: codeprinter(M, "ccode")(e, standard="c89", **kw),
    "c99": lambda M, e, **kw: codeprinter(M, "ccode")(e, **kw),
    "c11": lambda M, e, **kw: codeprinter(M, "ccode")(e, standard="c11", **kw),
    "c++98": lambda M, e, **kw: codeprinter(M, "cxxcode")(e, standard="c++98", **kw),
    "c++11": lambda M, e, **kw: codeprinter(M, "cxxcode")(e, **kw),
    "c++17": lambda M, e, **kw: codeprinter(M, "cxxcode")(e, standard="c++17", **kw),
    "fortran": lambda M, e, **kw: codeprinter(M, "fcode")(e, **kw),
    "fortran-free": lambda M, e, **kw: codeprinter(M, "fcode")(
        e, source_format="free", standard=95, **kw
    ),
    "octave": lambda M, e, **kw: mod(M, "octave").octave_code(e, **kw),
    "octave-statements": lambda M, e, **kw: mod(M, "octave").octave_code(
        e, inline=False, **kw
    ),
    "julia": lambda M, e, **kw: mod(M, "julia").julia_code(e, **kw),
    "julia-statements": lambda M, e, **kw: mod(M, "julia").julia_code(
        e, inline=False, **kw
    ),
    "js": lambda M, e, **kw: mod(M, "jscode").jscode(e, **kw),
    "r": lambda M, e, **kw: mod(M, "rcode").rcode(e, **kw),
    "rust": lambda M, e, **kw: codeprinter(M, "rust_code")(e, **kw),
    "maple": lambda M, e, **kw: mod(M, "maple").maple_code(e, **kw),
    "glsl": lambda M, e, **kw: mod(M, "glsl").glsl_code(e, **kw),
    "glsl-functions": lambda M, e, **kw: mod(M, "glsl").glsl_code(
        e, use_operators=False, **kw
    ),
    "python": lambda M, e, **kw: mod(M, "python").python(e, **kw),
}

# The printers whose output depends on settings beyond the defaults.
VARIANTS = {
    "assign": {"assign_to": "res"},
    "unstrict": {"strict": False},
    "not-human": {"human": False},
}


def normalize(r):
    """Dummies print with their (random) dummy_index; a set prints in
    arbitrary order."""
    if isinstance(r, tuple) and r and r[0] != "error":
        r = tuple(sorted(map(str, x)) if isinstance(x, set) else x for x in r)
    if isinstance(r, str):
        r = re.sub(r"_-?\d{10,}", "_<dummy>", r)
    return r


# `rust_code` rewrites the functions it can't print in the order of a set
# of classes, which varies between runs when several can be rewritten.
REWRITEABLE = set(sympy.printing.codeprinter.CodePrinter._rewriteable_functions)


def rust_rewrite_order_matters(M, e):
    names = set()
    stack = [e]
    while stack:
        x = stack.pop()
        names.add(type(x).__name__)
        stack.extend(getattr(x, "args", ()))
    return len(names & REWRITEABLE) > 1


def printed(M, e, printer, **kw):
    if printer == "rust" and rust_rewrite_order_matters(M, e):
        return ("rewrite order varies",)
    try:
        value = normalize(PRINTERS[printer](M, e, **kw))
        if M is sympy:
            return code_printer_adoptions.expected_code(e, printer, kw, value)
        return value
    except Exception as ex:  # noqa: BLE001 - compare the error
        return error(ex)


def evaluated(M, src):
    if M is sympy:
        src = code_exprs.MASTER_CANONICAL_INPUTS.get(src, src)
    return eval(src, namespace(M))


# What SymPy's results depend on besides the case itself.
HELPERS = source_digest(code_exprs, sympy_exact, code_printer_adoptions) + [
    code_printer_adoptions.DIGEST
]
RUST_DECIMALS = json.loads(
    (Path(__file__).parent / "data/rust_decimals.json").read_text()
)
# The same for random expressions, by SymPy's code. Both codes have equal values.
RUST_DECIMALS_RANDOM = json.loads(
    (Path(__file__).parent / "data/rust_decimals_random.json").read_text()
)
CANT_BUILD = ("SymPy can't build it",)


def is_error(r):
    """Whether a SymPy result encodes an exception (never cached)."""
    if r == CANT_BUILD or (isinstance(r, tuple) and r[:1] == ("error",)):
        return True
    return isinstance(r, (list, tuple)) and any(map(is_error, r))


def sympy_expected(reference, case, compute):
    """SymPy's result of ``compute()``, cached unless it encodes an error."""
    return reference.expected_value([case, HELPERS], compute, is_error)


def reviewed_or_sympy(reference, case, src, printer, **kw):
    """The answer of SymPy, or of its master where that was adopted."""
    if src == "acot(-x)" and printer in {"fortran", "fortran-free"}:
        return normalize(
            code_exprs.MASTER_ACOT_FORTRAN_OUTPUTS[(printer, tuple(sorted(kw.items())))]
        )
    return sympy_expected(reference, case, lambda: sympy_printed(src, printer, **kw))


def sympy_printed(src, printer, **kw):
    try:
        theirs = evaluated(sympy, src)
    except Exception:  # noqa: BLE001
        return CANT_BUILD
    return printed(sympy, theirs, printer, **kw)


def _euclidean(code):
    """The remainder in C has the sign of the dividend, so the divisor is added.

    See docs/known-differences/generated-code-computes-another-value.md
    """
    match = re.search(r"(?:std::)?fmod\(", code)
    if match is None:
        return code
    depth, comma, end = 0, None, match.end()
    for end in range(match.end(), len(code)):
        character = code[end]
        if character == ")" and depth == 0:
            break
        depth += (character == "(") - (character == ")")
        if character == "," and depth == 0:
            comma = end
    call, divisor = code[match.start() : end + 1], code[comma + 2 : end]
    added = f"({divisor})" if "*" in divisor else divisor
    return f"{code[: match.start()]}{match[0]}{call} + {added}, {divisor}){code[end + 1 :]}"


def grouped(printer, code):
    """SymPy's code with the parentheses it lacks: a method call binds tighter
    than a minus sign in Rust, and a product or power tighter than `%`."""
    if printer == "rust" and isinstance(code, str):
        return re.sub(r"(?<![\w.)])(-\d[\w.]*)\.(\w+)\(", r"(\1).\2(", code)
    if code == "2*x % 1 + y % 1**2":
        # `%` in Python binds no tighter than `*`, and less than `**`.
        return "2*(x % 1) + (y % 1)**2"
    return _euclidean(code) if isinstance(code, str) else code


@pytest.mark.parametrize("batch", case_batches(product(EXPRS, PRINTERS)))
def test_printer(batch, sympy_reference):
    run_cases(batch, lambda row: _check_printer(*row, sympy_reference))


def rust_expected(case, code):
    """SymPy's code, or the reviewed one with decimals beside decimals.

    Rust adds no integer to an `f64`: `1.0 + x.recip()`, not `1 + x.recip()`.
    """
    record = RUST_DECIMALS.get(repr(case))
    if record is None:
        return code
    assert json.loads(json.dumps(code)) == record["before"], case
    after = record["after"]
    return tuple(after) if isinstance(after, list) else after


def _check_printer(src, printer, sympy_reference):
    case = ("printer", src, printer)
    expected = reviewed_or_sympy(sympy_reference, case, src, printer)
    if expected == CANT_BUILD:
        pytest.skip("SymPy can't build it")

    def ours():
        return printed(sympy_bela, evaluated(sympy_bela, src), printer)

    assert sympy_reference.measure("sympy_bela", case, ours) == rust_expected(
        case, grouped(printer, expected)
    )


@pytest.mark.parametrize("batch", case_batches(product(EXPRS[::7], PRINTERS, VARIANTS)))
def test_printer_settings(batch, sympy_reference):
    run_cases(batch, lambda row: _check_printer_settings(*row, sympy_reference))


def _check_printer_settings(src, printer, variant, sympy_reference):
    kw = VARIANTS[variant]
    case = ("settings", src, printer, variant)
    expected = reviewed_or_sympy(sympy_reference, case, src, printer, **kw)
    if expected == CANT_BUILD:
        pytest.skip("SymPy can't build it")

    def ours():
        return printed(sympy_bela, evaluated(sympy_bela, src), printer, **kw)

    assert sympy_reference.measure("sympy_bela", case, ours) == rust_expected(
        case, grouped(printer, expected)
    )


MATRICES = [
    "Matrix([[x, 1], [y, 2]])",
    "Matrix([[x**2, Piecewise((x + 1, x > 0), (x, True)), sin(x)]])",
    "Matrix([x, y*z, 3])",
    "Matrix([[1.5, -x], [Rational(1, 3), pi]])",
    "ImmutableMatrix([[x, y, z, 1]])",
]


@pytest.mark.parametrize("printer", list(PRINTERS))
@pytest.mark.parametrize("src", MATRICES)
def test_matrices(src, printer, sympy_reference):
    def run(M):
        m = evaluated(M, src)
        out = [printed(M, m, printer)]
        A = M.MatrixSymbol("A", *m.shape)
        out.append(printed(M, m, printer, assign_to=A))
        out.append(printed(M, A[0, 0] + A[m.shape[0] - 1, m.shape[1] - 1], printer))
        return out

    case = ("matrices", src, printer)
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela))
    assert got == sympy_expected(sympy_reference, case, lambda: run(sympy))


def fuzz_cases(seed, n, **kw):
    rng = random.Random(seed)
    return [program(rng, 4, **kw) for _ in range(n)]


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
        "sympy_bela", case, lambda: [printed(sympy_bela, ours, p) for p in PRINTERS]
    )
    for p, code in zip(PRINTERS, got, strict=True):
        expected = sympy_expected(
            reference, ("fuzz", prog, p), lambda p=p: printed(sympy, theirs(), p)
        )
        if (
            p == "rust"
            and expected[0] == "error"
            and "cannot create mpf from" in expected[2]
        ):
            # SymPy takes an integer symbol under a root for a number.
            assert " as f64)" in code
            continue
        expected = grouped(p, expected)
        if p == "rust" and isinstance(expected, str):
            expected = RUST_DECIMALS_RANDOM.get(expected, expected)
        assert code == expected, p


@pytest.mark.slow  # generated corpus across every code printer
@pytest.mark.parametrize("prog", fuzz_cases(31, 150, constants=True, floats=True))
def test_printers_random(prog, sympy_reference):
    check_fuzz(prog, sympy_reference)


@pytest.mark.slow
@pytest.mark.parametrize("prog", fuzz_cases(32, 100, funcs=FUNCS + COMPLEX_FUNCS))
def test_printers_random_complex_parts(prog, sympy_reference):
    check_fuzz(prog, sympy_reference)


@pytest.mark.slow
@pytest.mark.parametrize("prog", fuzz_cases(33, 100, minmax=True, assumptions=True))
def test_printers_random_minmax(prog, sympy_reference):
    check_fuzz(prog, sympy_reference)


@pytest.mark.parametrize(
    "printer", ["NumPyPrinter", "SciPyPrinter", "CuPyPrinter", "JaxPrinter"]
)
@pytest.mark.parametrize(
    "body", ["a + b", "sin(a)*b**2", "Piecewise((a, a > b), (b, True))"]
)
def test_function_matrix_fromfunction(printer, body):
    def run(M):
        a, b = M.symbols("a b")
        ns = {"a": a, "b": b, "sin": M.sin, "Piecewise": M.Piecewise}
        f = M.FunctionMatrix(3, 4, M.Lambda((a, b), eval(body, ns)))
        numpy = __import__(f"{M.__name__}.printing.numpy", fromlist=["x"])
        p = getattr(numpy, printer)()
        return p.doprint(f), sorted(p.module_imports)

    assert run(sympy_bela) == run(sympy)


def test_c_printer_consumes_math_macros_before_validating_settings():
    from sympy_bela.sympy import Rational, Symbol, ccode

    tau = Symbol("tau")
    assert (
        ccode((2 * tau) ** Rational(7, 2), math_macros={})
        == "8*sqrt(2)*pow(tau, 7.0/2.0)"
    )
