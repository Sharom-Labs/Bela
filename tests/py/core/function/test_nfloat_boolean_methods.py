"""nfloat reaches the numbers inside Boolean functions, where SymPy has an AttributeError."""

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


# The input, and the same with Floats of N digits in place of its numbers.
BOOLEANS = {
    "Not(x)": "Not(x)",
    "And(x,y)": "And(x,y)",
    "Or(x,y)": "Or(x,y)",
    "Xor(x,y)": "Xor(x,y)",
    "Implies(x,y)": "Implies(x,y)",
    "Equivalent(x,y)": "Equivalent(x,y)",
    "ITE(x,y,z)": "ITE(x,y,z)",
    "And(x>0,y<2)": "And(x>Float(0,N),y<Float(2,N))",
    "Piecewise((x,Not(y)),(1,True))": "Piecewise((x,Not(y)),(Float(1,N),True))",
    "Piecewise((x,And(y,z)),(1,True))": "Piecewise((x,And(y,z)),(Float(1,N),True))",
}


@pytest.mark.parametrize("source", BOOLEANS)
@pytest.mark.parametrize("exponent", [False, True])
@pytest.mark.parametrize("n", [15, 30])
def test_nfloat_of_boolean_functions(source, exponent, n):
    reference = outcome(sympy, source, exponent=exponent, n=n)
    assert reference == "ERR AttributeError"
    ns = vars(sympy_bela) | dict(zip("xyz", sympy_bela.symbols("x y z"))) | {"N": n}
    wanted = eval(BOOLEANS[source], ns)
    assert sympy_bela.nfloat(eval(source, ns), exponent=exponent, n=n) == wanted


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
        # x = -1 where y is false, and x = 0 where it is true.
        x, y = sympy_bela.symbols("x y")
        ns = vars(sympy_bela) | {"x": x, "y": y}
        found = sympy_bela.solve(eval(source, ns), x)
        for value, root in ((sympy_bela.false, -1), (sympy_bela.true, 0)):
            values = [solution.subs(y, value) for solution in found]
            numbers = [float(v) for v in values if v is not sympy_bela.nan]
            assert numbers == [root]
        return
    assert run(sympy_bela) == reference
