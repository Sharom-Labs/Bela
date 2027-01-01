"""Log combination with infinite coefficients, where SymPy can raise a KeyError."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

# zoo is its own negative, for which SymPy removes one coefficient twice.
ZOO = "Mul(zoo, log(Symbol('p', positive=True)))"
OWN_NEGATIVE = {
    "logcombine(log(p)*zoo)": ("ok", ZOO),
    "simplify(log(p)*zoo)": ("ok", ZOO),
    "polylog(2,log(p)*zoo)": ("ok", f"polylog(Integer(2), {ZOO})"),
    "expand(polylog(2,log(p)*factorial(-1)))": ("ok", f"polylog(Integer(2), {ZOO})"),
    "solve(log(w**2)*zoo,x)": ("ok", "[]"),
    # solve returns its generic principal root; solveset gives the families.
    "solve(sin(log(p)/x),x)": (
        "ok",
        "[Mul(Pow(pi, Integer(-1)), log(Symbol('p', positive=True)))]",
    ),
}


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

    expected, found = run(sympy), run(sympy_bela)
    if source in OWN_NEGATIVE:
        assert expected[:2] == ("error", "KeyError")
        assert found[:2] == OWN_NEGATIVE[source]
        return
    assert found == expected


def test_logcombine_with_zoo_does_not_change_later_calls():
    M = sympy_bela
    p = M.Symbol("p", positive=True)
    for function in (M.logcombine, M.simplify):
        assert function(M.zoo * M.log(p)) == M.zoo * M.log(p)
        assert M.simplify((p + 1) ** 2 - p**2) == 2 * p + 1
