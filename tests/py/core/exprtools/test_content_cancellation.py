"""Content extraction after rebuilding an unevaluated sum can collapse it."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions

SHARED_ADOPTIONS = load_adoptions("shared_kernel_alias_adoptions.json")


@pytest.mark.parametrize(
    "source",
    [
        "Add(x,-x,evaluate=False)",
        "Add(1,-1,evaluate=False)",
        "Add(Float(0),Float(0),evaluate=False)",
        "Add(1,1,evaluate=False)",
        "Add(-1,-1,evaluate=False)",
        "Add(-x,-x,evaluate=False)",
        "Add(-x/2,-x/2,evaluate=False)",
        "Add(x/3,x/3,evaluate=False)",
        "Add(x,-x,-2,evaluate=False)",
        "Add(Float(-2)*x,Float(-2)*x,evaluate=False)",
        "Add(2**(1+log(y/2)/log(2)),-y,evaluate=False)",
        "Add(2*2**(log(-r/2-Rational(1,2))/log(2)),r,1,evaluate=False)",
    ],
)
@pytest.mark.parametrize("clear", [False, True])
@pytest.mark.parametrize("radical", [False, True])
def test_reconstructed_content(source, clear, radical, sympy_reference):
    def run(module):
        x, y = module.symbols("x y")
        r = module.Symbol("r", real=True)
        ns = vars(module).copy()
        ns.update(x=x, y=y, r=r)
        e = eval(source, ns)
        return module.srepr(e.as_content_primitive(clear=clear, radical=radical))

    expected = sympy_reference.expected_value(
        (
            "test_reconstructed_content",
            source,
            clear,
            radical,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("case", ["shift", "coefficient"])
@pytest.mark.parametrize("minimal", [False, True])
@pytest.mark.parametrize("numerical", [False, True])
def test_checksol_cancelling_content(case, minimal, numerical):
    def run(module):
        x, z = module.symbols("x z")
        r = module.Symbol("r", real=True)
        if case == "shift":
            e, candidate = 2 ** (x + 1) - z, module.log(z / 2) / module.log(2)
        else:
            e = 1 + 2 * 2**x + r
            candidate = module.log(-r / 2 - module.Rational(1, 2)) / module.log(2)
        return (
            module.checksol(e, x, candidate, minimal=minimal, numerical=numerical),
            module.srepr(module.solve(e, x)),
        )

    reference = run(sympy)
    assert reference[0] is True
    assert run(sympy_bela) == reference


@pytest.mark.parametrize("source", ["2+x**Rational(3,2)/z", "1+z/2+tan(x**6)"])
def test_radical_solve_cancelling_content(source, sympy_reference):
    def run(module):
        ns = vars(module).copy()
        x, z = module.symbols("x z")
        ns.update(x=x, z=z)
        return module.srepr(module.solve(eval(source, ns), x))

    expected = sympy_reference.expected_value(
        (
            "test_radical_solve_cancelling_content",
            source,
        ),
        lambda: run(sympy),
    )
    expected = adopted_expected(SHARED_ADOPTIONS, f"solve({source},x)", expected)
    assert run(sympy_bela) == expected
