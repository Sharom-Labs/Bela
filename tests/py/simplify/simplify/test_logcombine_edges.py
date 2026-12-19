"""Log combination preserves SymPy's results and dictionary-pop exceptions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


@pytest.mark.parametrize(
    "source",
    [
        f"{operation}(log(p)*{coefficient})"
        for operation in ("logcombine", "simplify")
        for coefficient in ("zoo", "oo", "(-oo)", "nan", "I", "(-1)", "2")
    ]
    + [
        "polylog(2,log(p)*zoo)",
        "expand(polylog(2,log(p)*factorial(-1)))",
        "solve(log(w**2)*zoo,x)",
        "solve(sin(log(p)/x),x)",
        "logcombine(log(p)+log(q))",
    ],
)
def test_logcombine_infinite_coefficient(source):
    def run(M):
        ns = public(M)
        ns.update(p=M.Symbol("p", positive=True), q=M.Symbol("q", positive=True))
        ns.update(w=M.Symbol("w", nonzero=True), x=M.Symbol("x"))
        try:
            value = eval(source, ns)
            return "ok", M.srepr(value)
        except Exception as error:  # noqa: BLE001 - exceptions are oracle results
            return "error", type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


def test_logcombine_error_does_not_poison_later_calls():
    for M in (sympy, sympy_bela):
        p = M.Symbol("p", positive=True)
        for function in (M.logcombine, M.simplify):
            with pytest.raises(KeyError):
                function(M.zoo * M.log(p))
            assert M.simplify((p + 1) ** 2 - p**2) == 2 * p + 1
