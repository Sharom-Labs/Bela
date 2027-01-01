"""The ANF function's literal fast path is not an instance method: SymPy's
`simplify` of an `Xor` with a relation calls it as one and raises
`AttributeError`, where bela answers."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "simplify(Equivalent(Xor(x,Le(1+x,x)),-z))",
    "simplify(ITE(x,Xor(x,Eq(0,x**x)),Gt(0,y/0)))",
    "simplify(Xor(Lt(pi,Rational(1,3)-e),Equivalent(Ne(Abs(p),lowergamma(pi,m)),Lt(o*6,k)),x))",
    'simplify(Xor(Lt(z**4,Float("1e-20",30)*3),Not(Ge(elliptic_k(-1),Piecewise((r,Le(y,x)),(m,True))))))',
    "simplify(Xor(x,Le(1+x,x)))",
    "simplify(Xor(x,Eq(x**x,0)))",
    "to_anf(Xor(x,Eq(x**x,0)))",
    "to_anf(Eq(x**x,0),deep=False)",
    "to_anf(x)",
    "to_anf(Eq(x,0))",
    "to_anf(Xor(x,Eq(x,0)))",
    "to_anf(Xor(x,Eq(x**x,0)),deep=False)",
    "to_anf(Or(x,And(y,z)))",
    "simplify(Xor(x,y,z))",
    "simplify(Xor(Lt(x+1,x),Gt(x+2,x)))",
    "simplify(Xor(Lt(x+1,x),Lt(x+2,x)))",
    "to_anf(And(x,Eq(x**x,0)))",
    "to_anf(Or(x,Eq(x**x,0)))",
    "to_anf(Implies(x,Eq(x**x,0)))",
    "to_anf(Equivalent(x,Eq(x**x,0)))",
    "to_anf(ITE(x,Eq(x**x,0),y))",
    "to_anf(Not(Eq(x**x,0)))",
]

WITHOUT_A_METHOD_IN_SYMPY = {
    # A number is no operand of a Boolean function.
    "simplify(Equivalent(Xor(x,Le(1+x,x)),-z))": "TypeError",
    "simplify(ITE(x,Xor(x,Eq(0,x**x)),Gt(0,y/0)))": "(x & Ne(x**x, 0)) | (~x & (zoo*y < 0))",
    "simplify(Xor(Lt(pi,Rational(1,3)-e),Equivalent(Ne(Abs(p),lowergamma(pi,m)),Lt(o*6,k)),x))": (
        "x ^ (e < 1/3 - pi) ^ (Eq(p, lowergamma(pi, m)) & (k <= 6*o)) "
        "^ ((6*o < k) & Ne(p, lowergamma(pi, m)))"
    ),
    'simplify(Xor(Lt(z**4,Float("1e-20",30)*3),Not(Ge(elliptic_k(-1),Piecewise((r,Le(y,x)),(m,True))))))': (
        "(1.0*z**4 < 3.0e-20) ^ "
        "(sqrt(2)*gamma(1/4)**2/(8*sqrt(pi)) < Piecewise((r, y <= x), (m, True)))"
    ),
    "simplify(Xor(x,Le(1+x,x)))": "x",
    "simplify(Xor(x,Eq(x**x,0)))": "x ^ Eq(x**x, 0)",
    "simplify(Xor(Lt(x+1,x),Gt(x+2,x)))": "True",
    "simplify(Xor(Lt(x+1,x),Lt(x+2,x)))": "False",
}


@pytest.mark.parametrize("source", CASES)
def test_anf_method_dispatch(source):
    def run(module, text=None):
        ns = public(module)
        assumptions = {
            "x": {},
            "y": {},
            "z": {},
            "p": {"positive": True},
            "e": {"even": True},
            "m": {"integer": True, "nonnegative": True},
            "o": {"odd": True},
            "k": {"integer": True},
            "r": {"real": True},
        }
        ns.update(
            {name: module.Symbol(name, **facts) for name, facts in assumptions.items()}
        )
        try:
            return (text or module.srepr)(eval(source, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    expected = run(sympy)
    if expected == "AttributeError":
        assert run(sympy_bela, str) == WITHOUT_A_METHOD_IN_SYMPY[source]
        return
    assert run(sympy_bela) == expected
