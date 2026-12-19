"""simplify runs exptrigsimp on its short form when it has an ExpBase,
which includes exp_polar: expand_power_exp's exp_polar(1)*exp_polar(x)
is recombined."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "simplify(x**-2+exp_polar(x+1))",
    "simplify(1+exp_polar(Symbol('n',negative=True)-1))",
    "simplify(1+exp_polar(x-1))",
    "simplify(y+exp_polar(x+1))",
    "simplify(1/y+exp_polar(x+1))",
    "simplify(exp_polar(x+1)/x)",
    "simplify(x*exp_polar(x+2)+exp_polar(x))",
    "simplify(exp_polar(x)*exp_polar(y)+1/x)",
    "simplify(x**-2+exp(x+1))",
    "simplify(x**-2+exp_polar(I*pi+x))",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
