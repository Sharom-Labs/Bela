"""Shared helpers of the sympy.codegen comparison tests: a case is an
expression evaluated in a prelude under SymPy and bela, compared through
``srepr`` (and ``repr`` of what isn't a SymPy object)."""

import ast
import json

from module_namespace import public
from relational_display import normalize_relational_display


def show(M, r):
    if isinstance(r, (list, tuple)):
        return [show(M, t) for t in r]
    if isinstance(r, (set, frozenset)):
        return sorted(show(M, t) for t in r)
    if isinstance(r, dict):
        return sorted([show(M, k), show(M, v)] for k, v in r.items())
    if isinstance(r, type):
        return f"{r.__module__.replace(M.__name__, 'sympy')}.{r.__name__}"
    return M.srepr(r) if hasattr(r, "args") and not isinstance(r, str) else repr(r)


def run(M, prelude, expr):
    ns = public(M)
    exec(prelude.format(M=M.__name__), ns)  # noqa: S102
    try:
        return show(M, eval(expr, ns))
    except (
        ValueError,
        TypeError,
        KeyError,
        IndexError,
        NotImplementedError,
        AttributeError,
    ) as e:
        return type(e).__name__


def check(sympy_reference, name, prelude, expr):
    import sympy
    import sympy_bela.sympy as sympy_bela
    from fortran_intrinsic_adoptions import fortran_intrinsic_expected

    case = [name, expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, prelude, expr))
    expected = json.loads(
        sympy_reference.expected(case, lambda: json.dumps(run(sympy, prelude, expr)))
    )
    if name == "codegen-functions" and expr == (
        "log1p(pi).evalf(), log1p(Rational(1, 10**30)).evalf(20)"
    ):
        # Reviewed evalf accuracy adoption: 1.14 cancels the tiny nonzero
        # increment. Fresh pinned master 33ba4758 retains its full value.
        assert expected == [
            "Float('1.4210804127942926', precision=53)",
            "Integer(0)",
        ]
        expected = [
            "Float('1.4210804127942926', precision=53)",
            "Float('9.9999999999999999999962e-31', precision=70)",
        ]
    expected = fortran_intrinsic_expected(case, expected)
    if case == ["codegen-printing", "str(whl), repr(whl)"] and got != expected:
        # `show` quotes the returned display strings. Normalize only those
        # fragments, not the code-printer output or structural serialization.
        display, structural = expected
        expected = [
            repr(normalize_relational_display(ast.literal_eval(display))),
            structural,
        ]
    assert got == expected
