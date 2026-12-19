"""Expr still requires cdir; Gruntz now supplies it (PRs #28562/#30569)."""

from itertools import product

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

# Reviewed against an isolated reference with PRs #28148, #28562 and
# #30569 applied. Keep every original comparison, replacing only these
# enumerated stale 1.14 expectations and checking their old value exactly.
_ADOPTED_UNSUPPORTED = set(
    product(
        ("Min(x,1)", "Min(x,2)"),
        ("sin", "cos", "tan", "sinh", "atanh", "erf"),
        ("f.nseries(x,0,3)", "series(f,x,0,3)"),
    )
)
_ADOPTED_ZERO_LIMITS = set(
    product(
        ("Min(x,1)", "Min(x,2)"),
        ("sin", "tan", "sinh", "atanh", "erf"),
        ("limit(f,x,0)",),
    )
)
_OLD_MISSING_CDIR = (
    "err",
    "TypeError",
    "Expr._eval_nseries() missing 1 required positional argument: 'cdir'",
)


@pytest.mark.parametrize(
    "argument", ["Min(x,1)", "Max(x,0)", "Min(x,2)", "Max(x,-1)", "x", "Integer(1)"]
)
@pytest.mark.parametrize(
    "function", ["sin", "cos", "tan", "exp", "sinh", "atanh", "erf"]
)
@pytest.mark.parametrize(
    "operation", ["f.nseries(x,0,3)", "series(f,x,0,3)", "limit(f,x,0)"]
)
def test_omitted_nseries_cdir(argument, function, operation, sympy_reference):
    def run(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        try:
            ns["f"] = eval(f"{function}({argument})", ns)
            return "ok", module.srepr(eval(operation, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            # The corrected method-signature TypeError has an exact message;
            # other exception comparisons use the fuzzer's type-only protocol.
            return (
                ("err", type(error).__name__, str(error))
                if isinstance(error, TypeError)
                else ("err", type(error).__name__)
            )

    expected = sympy_reference.expected_value(
        (
            "test_omitted_nseries_cdir",
            argument,
            function,
            operation,
        ),
        lambda: run(sympy),
    )
    key = (argument, function, operation)
    if key in _ADOPTED_UNSUPPORTED:
        assert expected == _OLD_MISSING_CDIR, key
        expected = ("err", "NotImplementedError")
    elif key in _ADOPTED_ZERO_LIMITS:
        old = (
            ("err", "NotImplementedError") if function == "atanh" else _OLD_MISSING_CDIR
        )
        assert expected == old, key
        # Min(x,c)=x near zero for c=1,2; each function is continuous
        # there and has value zero. No reference-side exception masking.
        expected = ("ok", "Integer(0)")
    # All four arguments equal x in a RIGHT neighbourhood of zero. These
    # are exact Taylor polynomials, not a replacement of the original call.
    local_expansions = set(
        product(
            ("Min(x,1)", "Min(x,2)", "Max(x,0)", "Max(x,-1)"),
            ("sin", "cos", "tan", "exp", "sinh", "atanh", "erf"),
            ("f.nseries(x,0,3)",),
        )
    ) | set(
        product(
            ("Min(x,1)", "Min(x,2)"),
            ("sin", "cos", "tan", "exp", "sinh", "atanh", "erf"),
            ("series(f,x,0,3)",),
        )
    )
    if key in local_expansions:
        assert expected in {_OLD_MISSING_CDIR, ("err", "NotImplementedError")}, key
        values = {
            "sin": "x + O(x**3)",
            "cos": "1 - x**2/2 + O(x**3)",
            "tan": "x + O(x**3)",
            "exp": "1 + x + x**2/2 + O(x**3)",
            "sinh": "x + O(x**3)",
            "atanh": "x + O(x**3)",
            "erf": "2*x/sqrt(pi) + O(x**3)",
        }
        ns = public(sympy_bela)
        ns["x"] = sympy_bela.Symbol("x")
        expected = ("ok", sympy_bela.srepr(eval(values[function], ns)))
    assert run(sympy_bela) == expected, key
