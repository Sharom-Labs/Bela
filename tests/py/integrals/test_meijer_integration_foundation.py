"""Live structural/branch contracts for the native Mellin/Meijer engine."""

import pytest
import sympy
import sympy.integrals.meijerint
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.integrals.meijerint as _bela_sympy_integrals_meijerint  # noqa: F401 - load the submodule
import verified_sympy_bugs


def evaluate(module, source):
    ns = {name: getattr(module, name) for name in dir(module)}
    ns.update(vars(module.integrals.meijerint))
    ns.update(zip("xab", module.symbols("x a b")))
    ns["p"] = module.Symbol("p", positive=True)
    ns["n"] = module.Symbol("n", negative=True)
    ns["r"] = module.Symbol("r", real=True)
    ns["c"] = module.Symbol("c", complex=True)
    ns["s"] = module.Symbol("s")

    def encode(value):
        if isinstance(value, tuple):
            return tuple(encode(v) for v in value)
        if isinstance(value, list):
            return [encode(v) for v in value]
        return module.srepr(value)

    return encode(eval(source, ns))


CONTRACTS = [
    "meijerint_indefinite(exp(x), x)",
    "meijerint_indefinite(exp(-x**2), x)",
    "meijerint_indefinite(erf(x**3), x)",
    "meijerint_indefinite(x**a*exp(-x), x)",
    "meijerint_indefinite(x*besselj(0,x), x)",
    "meijerint_indefinite(besselj(1,x), x)",
    "meijerint_indefinite(sin(x-1), x)",
    "meijerint_definite(x**a*exp(-x), x, 0, oo)",
    "meijerint_definite(x**a*exp(-b*x), x, 0, oo)",
    "meijerint_definite(x**p*exp(-x), x, 0, oo)",
    "meijerint_definite(x**n*exp(-x), x, 0, oo)",
    "meijerint_definite(exp(-x), x, 0, oo)",
    "meijerint_definite(exp(x), x, 0, oo)",
    "meijerint_definite(sin(x), x, 0, oo)",
    "meijerint_definite(exp(-x)*sin(x), x, 0, oo)",
    "meijerint_definite(exp(-2*x)*sin(3*x), x, 0, oo)",
    "meijerint_definite(exp(-x)*cos(x), x, 0, oo)",
    "meijerint_definite(erfc(x), x, 0, oo)",
    "meijerint_definite(besselk(0,x), x, 0, oo)",
    "meijerint_definite(exp(-x**2), x, 0, 2)",
    "meijerint_definite(exp(-x**2), x, 2, 0)",
    "meijerint_definite(exp(-x**2), x, -5, 0)",
    "meijerint_definite(exp(-x**2), x, -oo, oo)",
    "meijerint_definite(exp(-x**2)*log(x), x, 0, oo)",
]
CONTRACTS += [
    f"integrate(x**a*exp(-p*x), (x,0,oo), meijerg={flag}, conds='{conds}')"
    for flag in ("True", "None")
    for conds in ("piecewise", "separate", "none")
]
CONTRACTS += [
    "Integral(erf(x**3),x).doit(meijerg=True)",
    "integrate(exp(-2*x)*sin(3*x), (x,0,oo), meijerg=True)",
    "integrate(x**p*meijerg([],[],[0],[],x), (x,0,oo), meijerg=False)",
    "integrate(exp(-x**2), x, meijerg=True)",
    "integrate(exp(-x**2), x, meijerg=False)",
    "integrate(1/(1+x**2),x)",
    "integrate(x*exp(x**2),x, risch=True)",
    "integrate(x*sin(x),x,manual=True)",
    "integrate(sin(x),x,heurisch=True)",
    "integrate(sin(x**a)*sin(x**b),(x,0,oo),meijerg=True)",
]

CONTRACTS += [
    "meijerint_definite(exp(-I*x**2),x,-oo,oo)",
    "meijerint_definite(exp(-x),x,0,x)",
    "meijerint_definite(exp(x),x,0,I)",
    "meijerint_definite(exp(-x**p),x,0,oo)",
    "meijerint_definite(x**a*exp(-x**2),x,0,oo)",
    "meijerint_definite(exp(-x**Rational(3,2)),x,0,oo)",
    "meijerint_definite(exp(-1/x)/x**2,x,0,oo)",
    "meijerint_definite(x**r*exp(-x),x,0,oo)",
    "meijerint_definite(x**c*exp(-x),x,0,oo)",
    "meijerint_definite(exp(-p*x),x,0,oo)",
    "meijerint_definite(exp(-n*x),x,0,oo)",
    "meijerint_definite(exp(-r*x),x,0,oo)",
    "meijerint_definite(exp(-c*x),x,0,oo)",
    "meijerint_definite(exp(-a*x),x,0,oo)",
    "meijerint_definite(exp(-x)/x,x,0,oo)",
    "meijerint_definite(cos(x),x,0,oo)",
    "meijerint_definite(exp(-x)*sin(x)*x**2,x,0,oo)",
    "meijerint_definite(besselj(a,x)*besselj(b,x)/x,x,0,oo)",
    "meijerint_definite(sinc(x)**2,x,0,oo)",
    "meijerint_definite(0,x,0,oo)",
    "meijerint_definite(DiracDelta(x),x,0,oo)",
    "meijerint_indefinite((b+x)**(-a),x)",
    "meijerint_indefinite(cosh(x)*exp(-x*a),x)",
    "integrate(exp(-x**2),(x,-5,0),meijerg=True)",
    "integrate(exp(-x**2),(x,2,0),meijerg=True)",
    "integrate(exp(x),(x,0,oo))",
    "integrate(exp(x),(x,0,oo),meijerg=True)",
    "integrate(exp(-x)/x,(x,0,oo),meijerg=True,conds='none')",
]

CONTRACTS += [
    "meijerint_definite(meijerg([],[],[a/2],[-a/2],x/4)*meijerg([],[],[b/2],[-b/2],x/4)*x**(s-1),x,0,oo)",
    "meijerint_definite(besselj(a,x)**2/x,x,0,oo)",
    "integrate(meijerg([],[],[a/2],[-a/2],x/4)*meijerg([],[],[b/2],[-b/2],x/4)*x**(s-1),(x,0,oo),meijerg=True,conds='separate')",
    "meijerint_indefinite(sqrt(x)*exp(x),x)",
    "meijerint_indefinite(sqrt(x)*exp(x**2),x)",
    "meijerint_indefinite(exp(x)/x,x)",
    "meijerint_indefinite(exp(-p*x)/x,x)",
    "meijerint_definite(exp(-I*x**2),x,0,oo)",
    "meijerint_definite(exp(-x**2),x,0,-I)",
    "meijerint_definite(DiracDelta(x),x,0,0)",
    "integrate(x*exp(-x**2),(x,r,oo))",
    "integrate(exp(-x**2),(x,-oo,r))",
]

CONTRACTS += [
    "_rewrite_single(meijerg([a],[b],[c],[r],x**2+a*x**2),x)",
    "_rewrite_single(meijerg([a],[b],[c],[r],x**p),x)",
    "_rewrite1(5*x**3*meijerg([a],[b],[c],[r],x**2+a*x**2),x)",
    "_rewrite_single(exp(-x)*sin(x),x,recursive=False)",
    "_rewrite_single(exp(-x)*sin(x),x)",
    "_rewrite_single(exp(x)*sin(x),x)",
    "_inflate_g(meijerg([a],[b],[c],[r],2*x**3),3)",
    "meijerint_definite(sin(x)/x,x,0,oo)",
    "meijerint_definite(sin(x)/x**2,x,0,oo)",
    "meijerint_definite(x**a*sin(x),x,0,oo)",
    "meijerint_definite(x**a*cos(x),x,0,oo)",
    "meijerint_definite(exp(I*x**2),x,0,oo)",
    "meijerint_definite(exp(-(1+I)*x**2),x,0,oo)",
    "meijerint_definite(exp(-0*x),x,0,oo)",
]

CONTRACTS += [
    "meijerint_indefinite(besselj(1,x)**2/x,x)",
    "meijerint_indefinite(besselj(0,x)**2/x**2,x)",
    "meijerint_indefinite(besselj(0,x)*besselj(1,x),x)",
    "meijerint_indefinite(x**2*besselj(0,x)*besselj(1,x),x)",
    "meijerint_indefinite(besselj(0,x)*besselj(1,x)/x,x)",
    "meijerint_indefinite(besselj(2,x)**2/x,x)",
    "meijerint_indefinite(besselj(3,x)**2/x,x)",
    "meijerint_indefinite(x*besselj(1,x)**2,x)",
    "meijerint_indefinite(besselj(1,x**2)**2/x,x)",
    "Integral(x**2*besselj(0,x)*besselj(1,x),x).doit(meijerg=True)",
]

CONTRACTS += [
    "meijerint_definite(exp(-a*x)/x,x,1,oo)[1]",
    "meijerint_definite(exp(-a*x)/x**2,x,1,oo)[1]",
]

CONTRACTS += [
    "meijerint_indefinite(sin(x**2),x)",
    "meijerint_indefinite(cos(x**2),x)",
    "meijerint_indefinite(sin(2*x**2),x)",
    "meijerint_indefinite(sin(p*x**2),x)",
]

CONTRACTS += [
    "integrate(sin(p*x)*(x**2-1)**(-a-S.Half),(x,1,oo),meijerg=True,conds='none').simplify()",
    "integrate(sin(c*x)*(x**2-1)**(-a-S.Half),(x,1,oo),meijerg=True,conds='none').simplify()",
]

CONTRACTS += [
    "hyperexpand(meijerg([],[],[0],[],x))",
    "hyperexpand(meijerg([],[],[a],[],x))",
    "hyperexpand(meijerg([],[1],[0,S.Half],[],x))",
    "hyperexpand(hyper([],[],x)+meijerg([],[],[0],[],x))",
    "hyperexpand(meijerg([],[1],[0],[],x))",
    "hyperexpand(meijerg([1],[],[],[0],x))",
    "hyperexpand(meijerg([],[1],[0],[],S.One))",
    "hyperexpand(meijerg([],[],[0,0],[],x))",
    "Integral(((x-1)*(x+1))**(-a-S.Half)*sin(n*x),(x,1,oo)).simplify()",
    "Integral(2*x,(x,1,a)).simplify()",
    "Integral(x,(x,1,a+1)).simplify(doit=False)",
]

CONTRACTS += [
    "hyperexpand(meijerg([1],[],[],[0],S.One))",
    "hyperexpand(meijerg([],[1],[0],[],-S.One))",
    "hyperexpand(meijerg([],[1],[0],[],exp_polar(2*pi*I)))",
    "hyperexpand(meijerg([],[1],[0],[],S.Half))",
    "hyperexpand(meijerg([],[1],[0],[],2))",
]

CONTRACTS += [
    "hyperexpand(meijerg([],[],[a],[0,S.Half,Rational(1,3)],x))",
    "hyperexpand(meijerg([a,b,c],[],[0],[s],x))",
]


JUMPS_AT_UNITY = {
    "hyperexpand(meijerg([],[1],[0],[],S.One))",
    "hyperexpand(meijerg([1],[],[],[0],S.One))",
}


@pytest.mark.parametrize("source", CONTRACTS)
def test_live_structure(source, sympy_reference):
    expected = sympy_reference.expected(source, lambda: evaluate(sympy, source))
    if source in JUMPS_AT_UNITY:
        # The step function has no value at its jump.
        held = source.removeprefix("hyperexpand(")[:-1]
        expected = evaluate(sympy_bela, held)
    for _ in range(2):
        actual = sympy_reference.measure(
            "sympy_bela", source, lambda: evaluate(sympy_bela, source)
        )
        want = verified_sympy_bugs.replaced(
            ("test_meijer_integration_foundation", source), expected, actual
        )
        assert actual == want


def test_original_callback_exception():
    marker = RuntimeError("meijer callback identity")

    class Bad(sympy_bela.Function):
        @classmethod
        def eval(cls, arg):
            if arg != sympy_bela.Symbol("x"):
                raise marker

    x = sympy_bela.Symbol("x")
    with pytest.raises(RuntimeError, match="meijer callback identity"):
        sympy_bela.integrals.meijerint.meijerint_definite(Bad(x), x, 0, sympy_bela.oo)
    assert sympy_bela.integrals.meijerint.meijerint_definite(
        sympy_bela.exp(-x), x, 0, sympy_bela.oo
    ) == (sympy_bela.S.One, sympy_bela.S.true)


@pytest.mark.parametrize(
    "src",
    ["exp(-x)*sin(x)", "exp(-x)*cos(x)", "exp(-2*x)*sin(3*x)"],
)
def test_special_basis_answers_like_sympy(src):
    # With the Bessel bases of hyperexpand's collection the Meijer answer is
    # SymPy's (a sum of Bessel products), not an unevaluated Integral.
    def run(M):
        x = M.Symbol("x")
        ns = {"x": x, "exp": M.exp, "sin": M.sin, "cos": M.cos}
        return M.srepr(M.integrate(eval(src, ns), x, meijerg=True))

    assert run(sympy_bela) == run(sympy)


def test_hyperexpand_original_callback_exception():
    x = sympy_bela.Symbol("x")
    g = sympy_bela.meijerg([], [], [0], [], x)
    marker = RuntimeError("hyperexpand callback identity")

    class Bad(sympy_bela.Function):
        @classmethod
        def eval(cls, arg):
            if arg != g:
                raise marker

    held = Bad(g)
    with pytest.raises(RuntimeError, match="hyperexpand callback identity"):
        sympy_bela.hyperexpand(held)
    assert sympy_bela.hyperexpand(g) == sympy_bela.exp(-x)
