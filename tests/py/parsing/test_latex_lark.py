"""The Lark LaTeX backend against SymPy: expressions, unevaluated forms and
the errors (Lark's own, and transformer errors wrapped in ``VisitError``)."""

import sys
import tempfile
from importlib import import_module
from pathlib import Path

# Repository paths for the catalog runner used by the transformer cases.
sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import LT, M, T
from inequality_display import display_expected

from just.capi.gen_capi_native_tests import call

pytest.importorskip("lark")

# The transformer imports the quantum module on first use; SymPy's fails to
# import inside evaluate(False), so load both up front.
import_module("sympy.physics.quantum")
import_module("sympy_bela.sympy.physics.quantum")

LATEX = [
    r"x",
    r"x'",
    r"\alpha'",
    r"\varphi",
    r"x_1",
    r"x_{ab}",
    r"x_\beta",
    r"x_{\varepsilon'}",
    r"\theta_{n}",
    r"\theta_\phi",
    r"\mathit{foo}",
    r"\mathit{foo}''",
    r"x_1''",
    r"1.5 + 2",
    r"\imaginaryunit",
    r"\infty",
    r"-x + 3",
    r"+x",
    r"x - y",
    r"a \cdot b \times c",
    r"a / b \div c",
    r"\frac{x}{y}",
    r"\frac12",
    r"\frac{d}{dx} x^2",
    r"\dfrac{1}{x}",
    r"\binom{n}{k}",
    r"x = y",
    r"x \neq y",
    r"x < y",
    r"x \leq y",
    r"x > y",
    r"x \geq y",
    r"x^2",
    r"x^{y+1}",
    r"x^{'}",
    r"x^\prime",
    r"(x+y)'",
    r"\int x dx",
    r"\int_0^1 x dx",
    r"\int^1_0 dx",
    r"\int dx",
    r"\int \frac{dx}{x}",
    r"\int_0^1 \frac{x dx}{x+1}",
    r"\int x",
    r"\int_0 x dx",
    r"\sum_{n = 0}^{10} n^2",
    r"\prod_{k = 1}^{5} k",
    r"\lim_{x \to 0} \frac{\sin x}{x}",
    r"\lim_{x \to 0^+} x",
    r"\lim_{x \to 0^{-}} x",
    r"f(x, y)",
    r"\min(1, x, 3)",
    r"\max(x)",
    r"\sin x",
    r"\cos^2 x",
    r"\tan^{-1} x",
    r"\sec^{-1} x",
    r"\arcsin x + \arccot y",
    r"\sinh x \cosh x",
    r"\arsinh x",
    r"|x|",
    r"\lfloor x \rfloor + \lceil y \rceil",
    r"x!",
    r"\overline{z}",
    r"\overline2",
    r"\sqrt{x}",
    r"\sqrt[3]{x}",
    r"\exp x",
    r"\log x",
    r"\ln x",
    r"\lg x",
    r"\log_2 x",
    r"\log_{b} x",
    r"\langle x|",
    r"|x\rangle",
    r"\langle x|y\rangle",
    r"2x",
    r"(x)(y)",
    r"x \, y \quad z",
    r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
    r"\begin{bmatrix} a & b \\ c & d \\ \end{bmatrix}",
    r"\left(\begin{matrix} 1 & 0 \\ 0 & 1 \end{matrix}\right)",
    r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}^T",
    r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}^H",
    r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}'",
    r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}^{\prime\prime}",
    r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}^{**}",
    r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}^\ast",
    r"\begin{pmatrix} 1 \\ 2 \end{pmatrix} + \begin{pmatrix} 3 \\ 4 \end{pmatrix}",
    r"\begin{pmatrix} 1 \\ 2 \end{pmatrix} - \begin{pmatrix} 3 \\ 4 \end{pmatrix}",
    r"-\begin{pmatrix} 1 \\ 2 \end{pmatrix}",
    r"2 \cdot \begin{pmatrix} 1 \\ 2 \end{pmatrix}",
    r"\begin{pmatrix} 1 \\ 2 \end{pmatrix} / 2",
    r"\frac{1}{\begin{pmatrix} 1 \end{pmatrix}}",
    r"\begin{vmatrix} 1 & 2 \\ 3 & 4 \end{vmatrix}",
    r"\det \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
    r"\det x",
    r"\trace \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
    r"\trace x",
    r"\adjugate \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
    r"\adjugate x",
    r"(x)'",
    r"x^{**}",
    r"x +",
    r"\frac{x}",
    r"100,1",
]


def outcome(compute):
    try:
        return ["ok", repr(compute())]
    except Exception as error:  # noqa: BLE001 - compare the error
        return ["err", type(error).__name__, str(error)]


def parse(m, text, evaluate):
    parse_latex = import_module(m.__name__ + ".parsing.latex").parse_latex
    with m.evaluate(evaluate):
        return parse_latex(text, backend="lark")


# SymPy's own Matrix.det fails inside as_content_primitive under
# evaluate(False); determinants are compared evaluated only.
UNEVALUATED = [t for t in LATEX if "vmatrix" not in t and r"\det" not in t]


# Cases SymPy's own test_latex_lark.py asserts (unevaluated, evaluated or
# both); they run through the guarded upstream suite instead.
_UPSTREAM_BOTH = {
    r"2x",
    r"\frac12",
    r"x^2",
    r"\int x dx",
    r"\binom{n}{k}",
    r"x!",
    r"\sqrt{x}",
    r"|x|",
    r"\overline{z}",
    r"\exp x",
    r"\log x",
    r"\ln x",
    r"\lg x",
    r"\log_2 x",
}
_UPSTREAM_UNEVALUATED = _UPSTREAM_BOTH | {
    r"x",
    r"\infty",
    r"\alpha'",
    r"\mathit{foo}''",
    r"x = y",
    r"x \neq y",
    r"x < y",
    r"x \leq y",
    r"x > y",
    r"x \geq y",
}


@pytest.mark.parametrize(
    "text, evaluate",
    [(t, True) for t in LATEX if t not in _UPSTREAM_BOTH]
    + [(t, False) for t in UNEVALUATED if t not in _UPSTREAM_UNEVALUATED],
)
def test_parse_latex_lark(text, evaluate, sympy_reference):
    expected = sympy_reference.expected_value(
        ("latex_lark", text, evaluate),
        lambda: outcome(lambda: parse(sympy, text, evaluate)),
    )
    assert outcome(lambda: parse(sympy_bela, text, evaluate)) == display_expected(
        __name__, expected
    )


def custom_number(m):
    """A transformer reading decimal commas, overriding one rule."""
    base = import_module(m.__name__ + ".parsing.latex.lark").TransformToSymPyExpr

    class Comma(base):
        def number(self, tokens):
            return m.Float(tokens[0].replace(",", "."))

    return Comma


def custom_parse(m, text):
    lark_mod = import_module(m.__name__ + ".parsing.latex.lark")
    sympy_grammar = import_module("sympy.parsing.latex.lark.latex_parser").__file__

    grammar = (Path(sympy_grammar).parent / "grammar" / "latex.lark").read_text()
    grammar += "\n%override number: /\\d+(,\\d*)?/\n"
    with tempfile.NamedTemporaryFile(suffix=".lark") as f:
        f.write(grammar.encode())
        f.flush()
        parser = lark_mod.LarkLaTeXParser(
            grammar_file=f.name, transformer=custom_number(m)
        )
    return parser.doparse(text)


@pytest.mark.parametrize("text", ["2,5 x", "3 + 0,25"])
def test_custom_transformer(text, sympy_reference):
    expected = sympy_reference.expected_value(
        ("latex_lark_custom", text), lambda: outcome(lambda: custom_parse(sympy, text))
    )
    assert outcome(lambda: custom_parse(sympy_bela, text)) == expected


def tree(m, text):
    lark_mod = import_module(m.__name__ + ".parsing.latex.lark")
    return lark_mod.LarkLaTeXParser(transform=False).doparse(text)


def test_untransformed_tree(sympy_reference):
    expected = sympy_reference.expected_value(
        ("latex_lark_tree",), lambda: outcome(lambda: tree(sympy, r"x^2 + \sin y"))
    )
    assert outcome(lambda: tree(sympy_bela, r"x^2 + \sin y")) == expected


TRANSFORMER_SUB_CASES = [
    # TransformToSymPyExpr.sub: `-x` of a Python int or float stays one
    # (was Integer(-1)).
    ("TransformToSymPyExpr.sub", [LT(), [T("-"), 1]], {}),
    ("TransformToSymPyExpr.sub", [LT(), [T("-"), 2.5]], {}),
    (
        "TransformToSymPyExpr.sub",
        [LT(), [M("((1,), (2,))"), T("-"), M("((3,), (4,))")]],
        {},
    ),
]


@pytest.mark.parametrize("op,args,kwargs", TRANSFORMER_SUB_CASES)
def test_transformer_sub_keeps_python_operand_types(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)
    # The fuzzer's rendering tells Python ints from SymPy Integers.
    from just.fuzzing._fuzz_table_run import _render

    def typed(lib):
        return call(lib, op, args, kwargs, render=lambda v: _render(v, lib))

    assert typed(sympy_bela) == typed(sympy)
