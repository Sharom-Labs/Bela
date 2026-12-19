"""`Symbol(name)` keeps a `str` subclass name as it is (lark's `Token`,
which the Lark LaTeX transformer passes as `SYMBOL = Symbol`), so `srepr`
shows `Symbol(Token('SYMBOL', 'x'))`; the symbol equals and hashes like
`Symbol('x')`. `srepr` prints a name with Python's `repr` (differential
fuzzer: 563 findings). Which of two equal symbols a sum or product keeps
can depend on SymPy's cache (`Pow(t, 2)` may return a cached `x**2`), so
those cases are left out."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

pytest.importorskip("lark")


@pytest.fixture(autouse=True)
def _forget_token_symbols():
    """Caches can hand out an equal symbol of either name (as SymPy's):
    start each case from empty caches, as the SymPy reference does, and
    don't leave the Token-named ones to later tests in this process."""
    sympy_bela.core.cache.clear_cache()
    sympy.core.cache.clear_cache()
    yield
    sympy_bela.core.cache.clear_cache()
    sympy.core.cache.clear_cache()


CASES = [
    "parse_latex('x', backend='lark')",
    "parse_latex('z \\\\cdot 0.5^{3}', backend='lark')",
    "str(parse_latex('x + y', backend='lark'))",
    "latex(parse_latex('x_1 + \\\\alpha', backend='lark'))",
    "parse_latex('\\\\mathit{abc}', backend='lark')",
    "parse_latex(\"\\\\mathit{abc}''\", backend='lark')",
    "parse_latex(\"x'\", backend='lark')",
    "parse_latex('\\\\int x dx', backend='lark')",
    "parse_latex('x', backend='lark') == x",
    "hash(parse_latex('x', backend='lark')) == hash(x)",
    "parse_latex('x', backend='lark').subs(x, 2)",
    "parse_latex('\\\\left|e + x + z \\\\cdot x\\\\right|', backend='lark')",
    "parse_latex('e', backend='lark')",
    "parse_latex('12 + z', backend='lark')",
    "Symbol(Token('SYMBOL', 'y'), positive=True)",
    "Tuple(Symbol(Token('SYMBOL', 'x')), Symbol('x'))",
    'Symbol("x\'")',
    "Symbol('a\"b')",
]


def run(M, src):
    from lark import Token

    ns = public(M)
    ns.update(public(__import__(M.__name__ + ".parsing.latex", fromlist=["_"])))
    ns.update({s: M.Symbol(s) for s in "xyz"}, Token=Token)
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    return v if isinstance(v, str) else M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
