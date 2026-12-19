"""Sparse elimination must preserve exact solutions, free variables and float behavior."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "([], (x,y,z))",
    "([0,0], (x,y))",
    "([0,1], (x,y))",
    "([x+y-1, 2*x+2*y-2], (x,y,z))",
    "([x+y-1, 2*x+2*y-3], (x,y))",
    "([y-2, z-3, x-1], (x,y,z))",
    "([x+z-2, y+z-3], (x,y,z))",
    "([x+y+z-1, 2*x-y+z, -x+3*y+2*z], (x,y,z))",
    "([a*x+y-1, x+a*y-2], (x,y))",
    "([x/a+y-1, x-y/a-2], (x,y))",
    "([S(1)/3*x+y-S(2)/7, x-S(2)/3*y-1], (x,y))",
    "([0.01*x+y-1, 2.0*x-y-2], (x,y))",
    "([1.0*x+y-1, 2.0*x+2.0*y-2], (x,y,z))",
    "([x+y-1, y+z-2], (z,y,x))",
    "([Eq(x+y,1), Eq(y-z,2)], (x,y,z))",
    "([x**2+y-1, x**2-y-2], (x**2,y))",
    "([f(x)+y-1, f(x)-y-2], (f(x),y))",
]


@pytest.mark.parametrize("source", CASES)
def test_exact_and_float_solutions_match_sympy(source):
    results = []
    for engine in (sympy, sympy_bela):
        ns = {name: getattr(engine, name) for name in ("Eq", "S")}
        ns.update(zip("xyza", engine.symbols("x y z a"), strict=True))
        ns["f"] = engine.Function("f")
        equations, symbols = eval(source, ns)
        results.append(engine.srepr(engine.linsolve(equations, symbols)))
    if ".0" not in source and ".01" not in source:
        assert results[0] == results[1]
    else:
        # SymPy attaches Float(1) to free variables; bela leaves them bare.
        # Compare mathematical equality exactly, not a tolerance or sampling,
        # while requiring identical expression representations over QQ.
        left, right = [eval(result, vars(sympy)) for result in results]
        assert len(left) == len(right)
        for expected, actual in zip(left, right, strict=True):
            assert all(
                sympy.simplify(a - b) == 0
                for a, b in zip(expected, actual, strict=True)
            )
