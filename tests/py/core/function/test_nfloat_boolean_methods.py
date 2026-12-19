"""nfloat dispatches through .n, which Boolean functions do not inherit."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def outcome(module, source, **kwargs):
    ns = vars(module).copy()
    ns.update(zip("xyz", module.symbols("x y z")))
    try:
        return module.srepr(module.nfloat(eval(source, ns), **kwargs))
    except Exception as error:  # noqa: BLE001 - compare the error
        return "ERR " + type(error).__name__


@pytest.mark.parametrize(
    "source",
    [
        "Not(x)",
        "And(x,y)",
        "Or(x,y)",
        "Xor(x,y)",
        "Implies(x,y)",
        "Equivalent(x,y)",
        "ITE(x,y,z)",
        "And(x>0,y<2)",
        "Piecewise((x,Not(y)),(1,True))",
        "Piecewise((x,And(y,z)),(1,True))",
    ],
)
@pytest.mark.parametrize("exponent", [False, True])
@pytest.mark.parametrize("n", [15, 30])
def test_nfloat_boolean_lacks_numeric_method(source, exponent, n):
    reference = outcome(sympy, source, exponent=exponent, n=n)
    assert reference == "ERR AttributeError"
    assert outcome(sympy_bela, source, exponent=exponent, n=n) == reference


@pytest.mark.parametrize(
    "source",
    [
        "true",
        "false",
        "x",
        "x>2",
        "Eq(x,1)",
        "Piecewise((x,y),(1,True))",
        "sin(x/2)+x**2",
    ],
)
@pytest.mark.parametrize("exponent", [False, True])
def test_nfloat_atoms_relationals_and_expressions(source, exponent):
    assert outcome(sympy_bela, source, exponent=exponent) == outcome(
        sympy, source, exponent=exponent
    )


@pytest.mark.parametrize("rational", [None, True, False])
def test_solve_float_restore_boolean_method(rational):
    source = 'Piecewise((0,y),(1,True))+Piecewise((x,Ne(Float("-2.5"),x)),(I,True))'

    def run(module):
        ns = vars(module).copy()
        x, y = module.symbols("x y")
        ns.update(x=x, y=y)
        try:
            return module.srepr(module.solve(eval(source, ns), x, rational=rational))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "ERR " + type(error).__name__

    reference = run(sympy)
    if rational is None:
        assert reference == "ERR AttributeError"
    assert run(sympy_bela) == reference
