"""Exceptions SymPy raises on purpose (its own checks, not crashes of its
internals) that the differential fuzzer found bela answering instead:
bela raises the same exception type. SymPy's outcomes, which these tests
compare by exception name (and, where specified, the error payload), come
from pinned SymPy references; bela always runs live."""

import re

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from integral_answers import assert_same_or_as_good, plain_integral
from module_namespace import public
from nan_sort_adoptions import EXPRESSION_EXPECTATIONS
from verified_sympy_bugs import replaced

EXCEPTION_ADOPTIONS = {
    **load_adoptions("polygamma_relational_adoptions.json"),
    **load_adoptions("finite_ratint_adoptions.json"),
    **load_adoptions("relational_infinite_adoptions.json"),
}

LARGE_ZETA = "zeta(-Integer(18446744073709551617))"

CASES = [
    # Factors(dict) compares the dict with S.One, sympifying it to a Dict
    # whose ordered items compare LambertW(2) with LambertW(nan).
    "gcd_terms(1 - exp(-2*LambertW(2)) + zoo*exp(-2*LambertW(nan)))",
    "together(1 - exp(-2*LambertW(2)) + zoo*exp(-2*LambertW(nan)))",
    "gcd_terms(exp(-LambertW(1)) + exp(-LambertW(nan)) + 2)",
    "gcd_terms(x/exp(LambertW(1)) + y/exp(LambertW(nan)))",
    # Expr._random's un-substituted numerical probe must propagate ValueError.
    "simplify(Gt(polygamma(x,-oo),1))",
    # Rational integration must run the coefficient solver's checks.
    'integrate((x/0)/(x*(z+1)-sqrt(Float("2e10"))),x)',
    'integrate(asec(Rational(1,2))*(1/x-Float("1.0",30)),x)',
    # TR10's real bounds become invalid under the hyperbolic-to-trig mask.
    "simplify(sin(-oo+I))",
    "simplify(sin(oo+I))",
    "simplify(sin(-oo-I))",
    "simplify(sin(oo-I))",
    "simplify(cos(-oo+I))",
    "simplify(cos(oo+I))",
    "simplify(cos(-oo-I))",
    "simplify(cos(oo-I))",
    # The low-precision Legendre degree rounds to a wide integer; its
    # parity check must not raise a caught ValueError before hypergeometric evaluation.
    "simplify(legendre(Integer(18446744073709551617)**Rational(3,2),2))",
    "simplify(assoc_legendre(Integer(18446744073709551617)**Rational(3,2),0,2))",
    "simplify(gegenbauer(Integer(18446744073709551617)**Rational(3,2),S.Half,2))",
    # Series limit metadata must preserve the oracle's terminating error.
    'series(exp(lowergamma(Symbol("k",integer=True),x)),x,0,4)',
    'series((cot(Float("-0.0"))+tan(Symbol("r",real=True)))**(Piecewise((E+12,Le(-S.Half,Symbol("z"))),(Symbol("q",rational=True),True))*(Float("3.14159")+x)**-2),x,0,6)',
    # Unevaluated limit commutativity controls real interval validation.
    "simplify(Piecewise((0,-oo<cot(x)),(1,True)))",
    "simplify(Piecewise((0,cot(x)<oo),(1,True)))",
    "simplify(Piecewise((0,-oo<sec(x)),(1,True)))",
    "simplify(Piecewise((0,sec(x)<oo),(1,True)))",
    "simplify(Piecewise((0,-oo<csc(x)),(1,True)))",
    "simplify(Piecewise((0,csc(x)<oo),(1,True)))",
    # Bessel sorting catches NaN comparisons before solve's ValueError.
    'solve(besselj(Symbol("r",real=True)/0,1),x)',
    'solve(bessely(Symbol("r",real=True)/0,1),x)',
    'solve(besseli(Symbol("r",real=True)/0,1),x)',
    'solve(besselk(Symbol("r",real=True)/0,1),x)',
    # TR8 and gamma simplification repeat lists using index-sized integers.
    "simplify(cos(1)**(2**64+1))",
    "simplify(ff(0,x)/x**(2**64+1))",
    "gammasimp(gamma(x)*x**(2**64+1))",
    "gammasimp(gamma(x)/x**(2**64+1))",
    # Simultaneous float substitution temporarily makes interval endpoints
    # symbolic; AccumulationBounds validates their extended reality.
    '(Float("3.14159",60)**(x*cos(-oo))).nseries(x,0,3)',
    '(Float("2.5")**(x*cos(-oo))).nseries(x,0,3)',
    '(Float("0.1")**(x*cos(oo))).nseries(x,0,3)',
    # Rational-coefficient conversion constructs Factors for every coefficient.
    "Matrix([[x,0,1],[-1,0,0**x],[0,oo,1]]).eigenvals()",
    # Clearing rational denominators converts its ground factor as a domain element.
    "apart(x*x/(1-oo*x),x)",
    "apart(x*x/(1+oo*x),x)",
    # Numeric equality self-consistency reaches nsimplify validation.
    'solve((Rational(1,12)+2**DiracDelta(Symbol("z")))**2,x)',
    # _mask_nc includes Boolean conditions with unknown commutativity.
    'factor(Symbol("B",commutative=False)+Piecewise((0,x),(1,True)))',
    'factor(Symbol("B",commutative=False)-Piecewise((0,x),(1,True)))',
    'factor(Symbol("B",commutative=False)+Piecewise((0,Ne(x,0)),(1,True)))',
    'factor(Symbol("B",commutative=False)-Piecewise((0,x>0),(1,True)))',
    # Pretty's ITE-to-Piecewise rewrite propagates invalid comparisons.
    "pretty(ITE(Le(0,Piecewise((-1,x),(zoo,True))),x,0),use_unicode=True)",
    "pretty(ITE(Le(0,Piecewise((-1,x),(zoo,True))),x,0),use_unicode=False)",
    "pretty(ITE(Le(0,Piecewise((-1,x),(I,True))),x,0),use_unicode=True)",
    "pretty(ITE(Le(0,Piecewise((-1,x),(I*oo,True))),x,0),use_unicode=False)",
    # Mul's denominator comparison must propagate the numeric NaN check.
    "(1/besselj(2,nan)/tan(x)).as_real_imag()",
    # Dense polynomial errors retain their BasePolynomialError subtype.
    "apart(Float('1e-20') + 10**(-S.Half), x)",
    "apart(hermite(acoth(1)+Symbol('c',complex=True,finite=True),0),x)",
    # Union.measure uses FiniteSet membership, including its undecided-bool check.
    "Union(Interval(-oo,x),Interval(-oo,0)).measure",
    # The antiderivative's augmented G is constructed before hyperexpansion.
    "integrate(x/(x-oo),x)",
    "integrate(log(x+Symbol('r',real=True)*oo),x)",
    # Conversion shifts beyond the integer index range are not allocations.
    "factor(Float('0.1')**Integer(18446744073709551617)+x)",
    "QQ.convert(RR(Float('0.1')**Integer(18446744073709551617)),RR)",
    # xreplace must propagate validation from reconstructed Min/Max.
    "Max(x,sqrt(x)).xreplace({x:Integer(-1)})",
    "Min(0,loggamma(x)).xreplace({x:-oo})",
    # Generic Function leading terms route TupleArg through Order.
    "series(lowergamma(x,1),x,0,3)",
    "lowergamma(x,1).nseries(x,0,3)",
    # mpc_psi's mixed float/int recurrence bound converts 4*order to
    # a double. Detect its inevitable overflow without expanding huge mpfs.
    "polygamma(Float('1e400'),Float('1e-20'))",
    "polygamma(2**1022,Float('1e-20')).evalf()",
    "polygamma(2**1024,1+I).evalf()",
    # Expr.round's initial n(2) validation raises before a Mod quotient
    # can fall back to symbolic real/imaginary analysis.
    "Mod(1,besselj(-oo,1))",
    "integrate(Mod(1,besselj(-oo,1)),x)",
    # Projection reconstruction must preserve numeric errors raised while
    # asking whether a Bessel argument is zero.
    "besselj(0,chebyshevt(Rational(3,4),Rational(-1,2)))",
    "expand(besselj(0,chebyshevt(Rational(3,4),Rational(-1,2))))",
    "besseli(0,chebyshevt(Rational(3,4),Rational(-1,2)))",
    # Bernoulli's prime sieve exceeds the Python list length protocol.
    "bernoulli(Integer(18446744073709551618))",
    LARGE_ZETA,
    # 0F1's nonfinite asymptotic magnitude uses an unsupported floor division.
    "Gt(x,besselj(airyai(2),sqrt(-oo)))",
    # Cosh's sign assumptions must reject an intermediate NaN comparison.
    "0/sech(x+zoo)",
    "bessely(0,cosh(Symbol('r',real=True)/0))",
    # Simultaneous equality sampling must still validate Piecewise conditions.
    "polylog(2,Piecewise((2,x),(x,True)))",
    "polylog(2,Piecewise((x,x),(0,True)))",
    # A Float zero is an integer (Float._eval_is_integer), so the index
    # check of assoc_legendre applies.
    "assoc_legendre(Float('-0.0', 5), 1, 1)",
    "assoc_legendre(Float(0.0), 0, x)",
    # heurisch's _splitter calls p.as_poly(y).primitive() on a None.
    "integrate(sin(x)*log(1/x+sqrt(Symbol('m',integer=True,nonnegative=True))),x)",
    "integrate(root(x,x-sqrt(2)),x)",
    "integrate(log(-1-(Symbol('p',positive=True)*Float('1e-20',30)*x),tan(x)),x)",
    "integrate((Float('3.14159')+10*rf(x,x))**(1/log(2)),x)",
    "integrate(besseli(1,Rational(7,3)-x/Float('2.0e+10')),x)",
    "integrate(sin(x)*log(1/x+sqrt(2)),x)",
    "integrate(x**(1/(x-1)),x)",
    # TrigSubstitutionRule.eval asserts solve finds one relation.
    "integrate(digamma(oo+x**2),x)",
    "manualintegrate(digamma(oo+x**2),x)",
    "manualintegrate(1/(x**2+oo)**Rational(3,2),x)",
    "manualintegrate(sqrt(zoo*x**2+1),x)",
    # AddWithLimits multiplies the function by the Python int orientation.
    "integrate(Ne(Integer(0),Integer(0)),x)",
    "integrate(S.true,x)",
    "Integral(S.false,(x,0,1))",
    "Integral(And(x>1,Symbol('y')>1),x)",
    "Integral(Interval(0,1),x)",
    "Integral(FiniteSet(1),x)",
    "Integral(x<1,(x,0,1))",
    "Sum(S.true,(x,1,2))",
    "Sum(x>1,(x,1,2))",
    "Product(S.true,(x,1,2))",
    "Integral(Eq(x,1),x)",
    # AssocOp's commutativity is an instance slot, not a known fact: the
    # handler's prerequisites reach the numerical sign probes.
    "pretty((1-polygamma(Rational(2,3),-oo))**x,use_unicode=False)",
    # (Distinct orders: a failed query leaves partial facts behind.)
    "(1-polygamma(Rational(1,3),-oo))**x",
    "(1+polygamma(Rational(3,4),-oo))**x",
    "(3-polygamma(Rational(1,5),-oo))**Symbol('y')",
    "(1-polygamma(Rational(5,6),-oo)*I)**x",
    "assoc_legendre(Float(2.0), 1, x)",
    # expand rebuilds Max, whose argument is then not comparable.
    "expand(Max(Heaviside(x) + (2 + I)**2, 0))",
    "collect(expand(Max(Heaviside(x) + (2 + I)**2, 0)), x)",
    "expand(Max(x*(x + 1), 0))",
    # ... and so does the expansion of the polynomial constructors.
    "factor(Max(0,oo*(x-1+pi)))",
    "Poly(Max(0,oo*(x-1+pi)))",
    "gcd(Max(0,oo*(x-1+pi)),x)",
    "factor(Min(1,oo*(x-1)))",
    # check_target formats its PrecisionExhausted message with str(expr)
    # first: an integer past the interpreter's digit limit raises there.
    "str(ceiling(erfi(Integer(100))))",
    "floor(erfi(Integer(100)))",
    "ceiling(erfi(Integer(10)))",
    "ceiling(exp(Integer(10000)))",
    # _eval_expand_power_base's binary sift turns a TypeError from the
    # is_extended_real query (laguerre's mpmath call) into ValueError.
    "expand((laguerre(Float('1.0',60),0)/x)**x)",
    "expand((laguerre(Float('1.0'),0)*x)**Symbol('y'))",
    "expand((laguerre(Float('1.0'),0)*x)**2)",
    "expand_power_base((laguerre(Float('1.0'),0)*x)**Symbol('y'))",
    "expand((laguerre(2,0)*x)**Symbol('y'))",
    "powsimp((laguerre(Float('1.0'),0)*x)**Symbol('y'))",
    # Function._eval_aseries: PoleError.
    "series(zeta(2, x), x, oo, 4)",
    "series(zeta(x), x, oo, 4)",
    # integrate catches only PolynomialError from heurisch and
    # manualintegrate: RR-coefficient PolynomialDivisionFailed propagates.
    'integrate(sqrt(x*(Symbol("r",real=True)+Float("3.14159")+x/Rational(3,4))),x)',
    'integrate(atan2(2,Symbol("r",real=True)/(Float("2.0e+10")+x)),x)',
    'integrate(atanh((x+Symbol("m",integer=True,nonnegative=True))*Float("0.5")*(x/3)),x)',
    'integrate(sqrt(x*(Symbol("r",real=True)+Rational(314159,100000)+x/Rational(3,4))),x)',
    'integrate(sqrt(x*(Float("3.14159")+x/Rational(3,4))),x)',
    # heurisch's ring conversion failure is a (caught) PolynomialError.
    'integrate(log(x+Float("2.0e+10"))/x**Float("-2.5",5),x)',
    # _get_coeff_exp: a Float, oo or -oo coefficient is a dependent factor
    # of Number.as_coeff_mul (_CoeffExpValueError, a ValueError).
    'integrate(1/(x**Rational(1,3)+Float("0.1")),x)',
    "integrate(Abs(x+zoo),x)",
    "integrate(Abs((x+zoo)/6),x)",
    'integrate(binomial(x,5)/(x+Float("0.1")),x)',
    "integrate(1/(x**Rational(1,3)+Rational(1,10)),x)",
    "integrate(binomial(x,5)/(x+1),x)",
    # Mul._eval_nseries's (self - res).subs(x, 0): the bounds in res absorb
    # self through __rsub__, and the substituted ends are not real.
    "series(Mod(pi+1,-x),x,0,4)",
    "series(Mod(1,x),x,0,3)",
    "series(Mod(2,-x),x,0,3)",
    "series(x*floor(1/x),x,0,3)",
    "series(x*floor(-1/x),x,0,3)",
    '(Symbol("p",positive=True)*floor(-(1+pi)/Symbol("p",positive=True)))._eval_nseries(Symbol("p",positive=True),4,None)',
    # Domain.convert turns the ring's from_expr ValueError into
    # CoercionFailed (rat_clear_denoms' mul_ground).
    'apart(x*x/(1+x*Symbol("y")*-oo),x)',
    'apart(x**2/(1+x*Symbol("y")*-oo)+x,x)',
    'Poly(x*Symbol("y"),x,domain="ZZ[y]").mul_ground(oo*Symbol("y"))',
    'Poly(x*Symbol("y"),x,domain="ZZ[y]").mul_ground(sin(Symbol("y")))',
    'Poly(x*Symbol("y"),x,domain="ZZ(y)").mul_ground(sin(Symbol("y")))',
    'Poly(sin(Symbol("y"))*x,x,domain="ZZ[y]")',
    # solve_univariate_inequality's expr.lhs - expr.rhs is the operator:
    # bounds absorb the other side, and decompogen recurses without end.
    'simplify(Piecewise((0,Ne(beta(2,Symbol("o",odd=True)),cos(-oo))),(1,True)))',
    'solve_univariate_inequality(Ne(beta(2,Symbol("o",odd=True)),cos(-oo)),Symbol("o",odd=True),relational=False)',
    'solve_univariate_inequality(Eq(beta(2,Symbol("o",odd=True)),cos(-oo)),Symbol("o",odd=True),relational=False)',
    'solve_univariate_inequality(Lt(Symbol("r",real=True),AccumBounds(1,2)),Symbol("r",real=True))',
    "reduce_inequalities(Lt(x,cos(oo)+x**2),x)",
    # solve_univariate_inequality and function_range iterate solveset's
    # sets: an Intersection with an undecidable member raises TypeError.
    'integrate(Piecewise((x,Ge(asin(x),Symbol("r",real=True))),(0,True)),x)',
    'integrate(Piecewise((0,Eq(sin(x-Symbol("z")),-1)),(x,True)),x)',
    'integrate(Piecewise((0,Eq(cos(x-Symbol("y")),0)),(x,True)),x)',
    'integrate(log(Piecewise((sin(x/2),Ge(asin(x),Symbol("r",real=True)+Float("9.5",60))),(Symbol("p",positive=True),True))),x)',
    'solve_univariate_inequality(asin(x)>=Symbol("r",real=True),x,relational=False)',
    "solve_univariate_inequality(asin(x)>=Rational(1,2),x,relational=False)",
    'integrate(Piecewise((x,asin(x)>=Symbol("y")),(0,True)),x)',
    # try_shifted_sum loops over range(r - 1) and range(k): a Float bound
    # raises TypeError.
    "hyperexpand(hyper([2.0],[3],x))",
    "hyperexpand(hyper([3],[2.0],x))",
    "hyperexpand(hyper([2],[3],x))",
    "hyperexpand(meijerg([[-1.0,S.Half],[]],[[0],[-2.0]],x))",
    'integrate(1/sqrt(Symbol("y")-x**Float("0.5",30))+Rational(2,3),x)',
    # Integral.doit starts with `if self.is_zero`: its RecursionError
    # (arg(erfi(I)) recurses through atan2) propagates.
    "integrate(erfi(I)**x,x)",
    "integrate(erfi(I)**x,(x,0,1))",
    "Integral(erfi(I)**x,x).doit()",
    "integrate(erf(I)**x,x)",
    "integrate(erfi(2)**x,x)",
    "integrate(x*erfi(I)**2,x)",
    # meijerint's _mul_args repeats a factor `[base]*n` times: an integer
    # power past sys.maxsize raises OverflowError.
    "integrate(x*Abs(x)**(2**64+1),x)",
    "integrate(x*Abs(x)**-(2**64+1),x)",
    "integrate(Abs(x)**(2**63),x)",
    "integrate(Piecewise((-(Rational(1,2)**Symbol('p',positive=True))*E*(Symbol('y')+x)*Abs(x)**(2**64+1),Lt(16,100)),(12+x**Symbol('y')+x*Float('3.14159'),True)),x)",
    # heurisch's _exponent is a Python int; itermonomials then passes the
    # ansatz degree to combinations_with_replacement (a C ssize_t).
    "integrate((x+Symbol('z'))*(sqrt(x**3)+root(Symbol('y'),2**64+1)),x)",
    "integrate(x*(sqrt(x**3)+root(Symbol('y'),-(2**64+1))),x)",
    "integrate(x*(sqrt(x**3)+root(Symbol('y'),2**63)),x)",
    "integrate((x+Symbol('z'))*(sqrt(x**3)+root(Symbol('y'),2**64+1)*Symbol('k',integer=True)**3),x)",
    # _rewrite_single is cacheit: the strip sort's relational TypeError
    # (a LazyExceptionMessage) fails cacheit's args[0].startswith check.
    # bela fixes that (docs/known-differences-index.md, bug 27): the (x+1) and (x+100)
    # cases are pinned in verified_sympy_bugs_declined.json.
    "integrate(exp(x)*(x+1)**(1/Symbol('y')),x)",
    "integrate(exp(x)*x**(1/Symbol('y')),x)",
    "integrate(x+exp(x)*(x+100)**(Symbol('k',integer=True)/Symbol('y')),x)",
    # Piecewise._handle_irel's self.xreplace(reps) rebuilds hermite(-1, 4).
    "integrate(Piecewise((x,Eq(Symbol('y'),1)),(hermite(Piecewise((-1,Symbol('y')<1),(2,True)),4),True)),x)",
    "integrate(Piecewise((x,Symbol('y')>1),(hermite(Piecewise((-1,Symbol('y')<1),(2,True)),4)*x,True)),(x,0,1))",
    "integrate(Piecewise((-x/2,Eq(cos(Piecewise((-2,Le(5,x)),(2**64+1,True)))+EulerGamma,sqrt(Symbol('y')))),(hermite(Piecewise((-1,Le(Symbol('y'),1)),(Symbol('n',negative=True),True)),4)/fresnels(Float('1e-20',5)**x),True)),x)",
    "integrate(Rational(209,2)*Float('0.1',60)/-2*Symbol('r',real=True)+exp(x-7)*(x+100)**(Symbol('k',integer=True)/Symbol('y')),x)",
]


def names(M):
    return {**public(M), "x": M.Symbol("x")}


def run(M, src):
    try:
        return M.srepr(eval(src, names(M)))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


def pinned_outcome(stored_sympy_reference, src):
    return stored_sympy_reference(
        "fuzz exception witness with a plain symbol x: srepr or exception class",
        {"source": src},
        lambda: run(sympy, src),
    )


# asin(x) >= r cannot be solved for x without knowing where r lies. SymPy
# fails with a TypeError about set membership from inside its set code (and
# gives these answers itself when r has no assumptions); bela says that the
# inequality is not solved, and leaves an integral over it unevaluated.
UNDECIDED_INVERSE_INEQUALITIES = {
    'integrate(Piecewise((x,Ge(asin(x),Symbol("r",real=True))),(0,True)),x)': (
        "Integral(Piecewise(ExprCondPair(Symbol('x'), "
        "LessThan(Symbol('r', real=True), asin(Symbol('x')))), "
        "ExprCondPair(Integer(0), true)), Tuple(Symbol('x')))"
    ),
    'integrate(log(Piecewise((sin(x/2),Ge(asin(x),Symbol("r",real=True)+Float("9.5",60))),(Symbol("p",positive=True),True))),x)': (
        "Integral(Piecewise(ExprCondPair(log(sin(Mul(Rational(1, 2), Symbol('x')))), "
        "GreaterThan(asin(Symbol('x')), "
        "Add(Symbol('r', real=True), Float('9.5', precision=203)))), "
        "ExprCondPair(log(Symbol('p', positive=True)), true)), Tuple(Symbol('x')))"
    ),
    'solve_univariate_inequality(asin(x)>=Symbol("r",real=True),x,relational=False)': (
        "ERR NotImplementedError"
    ),
}


# SymPy asks the parameter lists of the meijerg in these derivatives for
# methods they do not have, or goes on from an infinite coefficient. lowergamma(s, 1) has a pole at s = 0, and lowergamma(k, x)
# has no expansion at 0 that holds for every integer k.
SINGULAR_TAYLOR_POINTS = {
    'series(exp(lowergamma(Symbol("k",integer=True),x)),x,0,4)': "ERR ValueError",
}


def test_series_of_uppergamma_in_its_order():
    # SymPy raises an AttributeError here. The series is checked against
    # cos(uppergamma(1/100, 3/2)) = 0.99492607274...
    x, y = sympy_bela.symbols("x y")
    series = sympy_bela.cos(sympy_bela.uppergamma(x, y)).nseries(x, 0, 3).removeO()
    value = series.subs({x: sympy_bela.Rational(1, 100), y: sympy_bela.Rational(3, 2)})
    assert abs(value.evalf() - 0.994926072740602) < 1e-8


# SymPy recurses without end for the argument of erfi(I) = 0.8427...*I.
RECURSIONS = {
    src: "Mul(Pow(log(erfi(I)), Integer(-1)), Pow(erfi(I), Symbol('x')))"
    for src in ("integrate(erfi(I)**x,x)", "Integral(erfi(I)**x,x).doit()")
}
RECURSIONS["integrate(erfi(I)**x,(x,0,1))"] = (
    "Add(Mul(Pow(log(erfi(I)), Integer(-1)), erfi(I)), "
    "Mul(Integer(-1), Pow(log(erfi(I)), Integer(-1))))"
)
# cos(-oo) is an accumulation interval, not a real point. The symbolic
# relation remains held; real-inequality solving cannot order its operands.
_BETA_OSCILLATION = 'beta(2,Symbol("o",odd=True)),cos(-oo)'
ACCUMULATION_RELATIONS = {}
ACCUMULATION_RELATIONS[f"simplify(Piecewise((0,Ne({_BETA_OSCILLATION})),(1,True)))"] = (
    "Piecewise(ExprCondPair(Integer(0), Unequality(beta(Integer(2), "
    "Symbol('o', odd=True)), AccumulationBounds(Integer(-1), Integer(1)))), "
    "ExprCondPair(Integer(1), true))"
)
for relation in ("Eq", "Ne"):
    ACCUMULATION_RELATIONS[
        f'solve_univariate_inequality({relation}({_BETA_OSCILLATION}),Symbol("o",odd=True),relational=False)'
    ] = "ERR NotImplementedError"

# The intersection of the two is not known, and so nor is its measure. SymPy
# fails to compare the ends, for a real x as well.
UNKNOWN_MEASURES = {
    "Union(Interval(-oo,x),Interval(-oo,0)).measure": "ERR NotImplementedError",
}


def test_the_argument_of_an_imaginary_error_function():
    x = sympy_bela.Symbol("x")
    base = sympy_bela.erfi(sympy_bela.I)
    assert sympy_bela.arg(base) == sympy_bela.pi / 2
    assert sympy_bela.arg(-base) == -sympy_bela.pi / 2
    answer = sympy_bela.integrate(base**x, x)
    slope = (answer.diff(x) - base**x).subs(x, sympy_bela.Rational(1, 3))
    assert abs(slope.evalf(20, chop=True)) < 1e-15


# SymPy raises `_CoeffExpValueError`. The first has an elementary answer whose
# terms cancel more digits than its Floats have, the next two have none. For
# the last three, SymPy raises an AttributeError where the Floats of a quotient
# don't cancel exactly.
ROUNDINGS_OF_A_LARGE_VALUE = {
    "str(ceiling(erfi(Integer(100))))": "'ceiling(erfi(100))'",
    "floor(erfi(Integer(100)))": "floor(erfi(Integer(100)))",
}
LEFT_UNEVALUATED = (
    'integrate(log(x+Float("2.0e+10"))/x**Float("-2.5",5),x)',
    'integrate(binomial(x,5)/(x+Float("0.1")),x)',
    "integrate(root(x,x-sqrt(2)),x)",
    "integrate(log(-1-(Symbol('p',positive=True)*Float('1e-20',30)*x),tan(x)),x)",
    "integrate((Float('3.14159')+10*rf(x,x))**(1/log(2)),x)",
    (
        "integrate(Piecewise((-(Rational(1,2)**Symbol('p',positive=True))*E*(Symbol('y')+x)"
        "*Abs(x)**(2**64+1),Lt(16,100)),(12+x**Symbol('y')+x*Float('3.14159'),True)),x)"
    ),
)


def assert_left_unevaluated(f, x, actual):
    """`actual` is the integral of `f`, perhaps split into terms with constants."""
    # Perhaps with the knowledge that no elementary function solves it.
    actual = actual.replace("NonElementaryIntegral", "Integral")
    if actual == sympy_bela.srepr(sympy_bela.Integral(f, x)):
        return
    answer = eval(actual, vars(sympy_bela).copy())
    integrals = answer.atoms(sympy_bela.Integral)
    assert integrals
    assert all(i.variables == [x] and not i.limits[0][1:] for i in integrals)
    # Nothing but integrals depends on x.
    rest = answer.xreplace({i: sympy_bela.Dummy() for i in integrals})
    assert not rest.has(x)
    ratio = answer.diff(x) / f
    values = {
        s: sympy_bela.Rational(5 + k, 4) for k, s in enumerate(ratio.free_symbols - {x})
    }
    for point in (0.7, 1.9, 3.4):
        value = sympy_bela.N(ratio.subs(values).subs(x, point))
        assert abs(value - 1) < 1e-12


# SymPy raises for these. Each has the values of a function of mpmath, for a
# series up to its order.
VALUES = {
    "series(lowergamma(x,1),x,0,3)": lambda x: mpmath.gammainc(x, 0, 1),
    "lowergamma(x,1).nseries(x,0,3)": lambda x: mpmath.gammainc(x, 0, 1),
    "expand((laguerre(Float('1.0',60),0)/x)**x)": lambda x: (1 / x) ** x,
    "expand((laguerre(Float('1.0'),0)*x)**Symbol('y'))": lambda x: x**1.25,
    "expand_power_base((laguerre(Float('1.0'),0)*x)**Symbol('y'))": lambda x: x**1.25,
    "hyperexpand(hyper([2.0],[3],x))": lambda x: mpmath.hyp1f1(2, 3, x),
    "hyperexpand(hyper([3],[2.0],x))": lambda x: mpmath.hyp1f1(3, 2, x),
    "hyperexpand(meijerg([[-1.0,S.Half],[]],[[0],[-2.0]],x))": lambda x: mpmath.meijerg(
        [[-1, 0.5], []], [[0], [-2]], x
    ),
}


def assert_has_values(src):
    answer = eval(src, names(sympy_bela))
    series = answer.has(sympy_bela.Order)
    answer = answer.removeO().subs(sympy_bela.Symbol("y"), 1.25)
    for point in (0.01, 0.001) if series else (0.4, 2.5):
        value = complex(answer.subs(sympy_bela.Symbol("x"), point).evalf())
        allowed = 2 * point**3 if series else 1e-12
        assert abs(value - complex(VALUES[src](point))) < allowed


def test_integral_with_a_tiny_shift():
    x = sympy_bela.Symbol("x")
    f = sympy_bela.exp(x * x) / (x + sympy_bela.Float("1e-20"))
    answer = sympy_bela.integrate(f, x)
    assert not answer.has(sympy_bela.Integral)
    for point in (0.7, -1.3):
        assert abs(sympy_bela.N((answer.diff(x) / f).subs(x, point)) - 1) < 1e-12


NUMERIC_FAILURES = {"ERR NoConvergence", "ERR TypeError", "ERR ValueError"}
WITHOUT_A_VALUE = {
    "Gt(x,besselj(airyai(2),sqrt(-oo)))",
    "Mod(1,besselj(-oo,1))",
    *(f'solve(bessel{f}(Symbol("r",real=True)/0,1),x)' for f in "ijky"),
}


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, stored_sympy_reference):
    expected = pinned_outcome(stored_sympy_reference, src)
    if src in EXPRESSION_EXPECTATIONS:
        # PR #30344 removes the intermediate NaN ordering exception.
        assert expected == "ERR TypeError"
        expected = EXPRESSION_EXPECTATIONS[src]
    expected = adopted_expected(EXCEPTION_ADOPTIONS, src, expected)
    if src in UNDECIDED_INVERSE_INEQUALITIES:
        assert expected == "ERR TypeError"
        expected = UNDECIDED_INVERSE_INEQUALITIES[src]
    if src in SINGULAR_TAYLOR_POINTS:
        assert expected == SINGULAR_TAYLOR_POINTS[src]
        expected = "ERR PoleError"
    if src in ACCUMULATION_RELATIONS:
        assert expected == "ERR RecursionError"
        assert run(sympy_bela, src) == ACCUMULATION_RELATIONS[src]
        return
    if src in RECURSIONS:
        assert expected == "ERR RecursionError"
        assert run(sympy_bela, src) == RECURSIONS[src]
        return
    if src in UNKNOWN_MEASURES:
        assert expected == "ERR TypeError"
        expected = UNKNOWN_MEASURES[src]
    if expected in NUMERIC_FAILURES and (
        re.search(r"polygamma\(Rational\(\d,\d\),-oo\)|bessel[ijky]\(2,nan\)", src)
        or src in WITHOUT_A_VALUE
    ):
        # docs/known-differences/special-functions-raise-at-nonfinite-arguments.md
        # The function has no value there. The operation doesn't need one.
        actual = run(sympy_bela, src)
        assert not actual.startswith("ERR") and "nan" != actual
        if src.startswith("solve("):
            assert actual == "[]"
        return
    if src == LARGE_ZETA:
        # Finite, so it's kept instead of expanded.
        assert expected == "ERR OverflowError"
        expected = "zeta(Integer(-18446744073709551617))"
    if src in ROUNDINGS_OF_A_LARGE_VALUE:
        # Whole, but with more digits than are computed.
        assert expected == "ERR ValueError"
        expected = ROUNDINGS_OF_A_LARGE_VALUE[src]
    actual = run(sympy_bela, src)
    if src in VALUES:
        assert expected.startswith("ERR")
        assert_has_values(src)
        return
    # Verified SymPy bugs bela fixes (docs/known-differences-index.md, bugs 9 and 27).
    integral = plain_integral(src, names(sympy_bela))
    expected = replaced(("test_fuzz_exceptions", src), expected, actual, integral)
    if src in LEFT_UNEVALUATED:
        assert expected.startswith("ERR")
        assert_left_unevaluated(*integral, actual)
    elif integral and actual != expected and not actual.startswith("ERR"):
        assert_same_or_as_good(*integral, actual, expected)
    else:
        assert actual == expected


@pytest.mark.parametrize("function", ["sin", "cos"])
@pytest.mark.parametrize("argument", ["x", "1"])
@pytest.mark.parametrize("sign", [-1, 1])
@pytest.mark.parametrize("magnitude", [2**63, 2**64 + 1, 10**100])
def test_tr8_index_overflow(
    function, argument, sign, magnitude, stored_sympy_reference
):
    from importlib import import_module

    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x")
        value = ns[function](eval(argument, ns)) ** (sign * magnitude)
        tr8 = import_module(module.__name__ + ".simplify.fu").TR8
        try:
            tr8(value)
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)
        raise AssertionError("expected OverflowError from list repetition")

    expected = stored_sympy_reference(
        "TR8 on a trigonometric power: exception class and text",
        {"base": f"{function}({argument})", "power": sign * magnitude},
        lambda: outcome(sympy),
    )
    assert outcome(sympy_bela) == tuple(expected)


@pytest.mark.parametrize(
    "expression,point",
    [
        ("log(fresnelc(x))", "oo"),
        ("log(fresnels(x))", "oo"),
        ("log(-fresnelc(x))", "-oo"),
        ("log(2+sin(x)/x)", "oo"),
        ("log(2+cos(x)/x)", "oo"),
        ("log(1+x*sin(1/x))", "0"),
        ("log(1+x*cos(1/x))", "0"),
    ],
)
@pytest.mark.parametrize("n", [2, 4, 6])
def test_log_interval_series_validation(expression, point, n, stored_sympy_reference):
    src = f"series({expression},x,{point},{n})"
    reference = pinned_outcome(stored_sympy_reference, src)
    assert reference.startswith("ERR ")
    assert run(sympy_bela, src) == reference


@pytest.mark.parametrize("function", ["sin", "cos"])
@pytest.mark.parametrize("infinity", ["I*oo", "-I*oo", "zoo"])
def test_function_series_infinite_argument_validation(
    function, infinity, stored_sympy_reference
):
    src = f"{function}(({infinity})/(1+x)).nseries(x,0,3)"
    reference = pinned_outcome(stored_sympy_reference, src)
    assert reference.startswith("ERR ")
    assert run(sympy_bela, src) == reference


@pytest.mark.parametrize(
    "branch",
    [
        "cos(oo)",
        "sin(-oo)",
        "AccumBounds(0,1)",
        "Min(y,1)",
        "Max(y,1)",
        "Sum(y,(y,1,z))",
        "Product(y,(y,1,z))",
        "Limit(sin(y),y,0)",
        "UnevaluatedExpr(y)",
        "Lambda(y,y+1)",
    ],
)
@pytest.mark.parametrize("method", ["nseries", "series"])
def test_piecewise_omitted_series_direction(branch, method, stored_sympy_reference):
    src = f"Piecewise((x,x),({branch},True)).{method}(x,0,3)"

    def outcome(module):
        ns = public(module)
        ns.update(zip("xyz", module.symbols("x y z")))
        try:
            return module.srepr(eval(src, ns))
        except Exception as error:  # noqa: BLE001 - compare the error
            return f"ERR {type(error).__name__}"

    reference = stored_sympy_reference(
        src, {"symbols": ["x", "y", "z"]}, lambda: outcome(sympy)
    )
    assert reference == "ERR TypeError"
    assert outcome(sympy_bela) == reference


@pytest.mark.parametrize("argument", ["(1-x)/x**2", "1/x", "(1-1/x)/x"])
@pytest.mark.parametrize(
    "form", ["sec({a})", "csc({a})", "1/cos({a})", "1/sin({a})", "cos({a})", "sin({a})"]
)
@pytest.mark.parametrize("positive", [False, True])
@pytest.mark.parametrize("order", [1, 3])
def test_oscillatory_reciprocal_series_validation(
    argument, form, positive, order, stored_sympy_reference
):
    def outcome(module):
        ns = public(module)
        ns["x"] = module.Symbol("x", positive=True) if positive else module.Symbol("x")
        try:
            expr = eval(form.format(a=argument), ns)
            result = expr.nseries(ns["x"], 0, order)
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error), repr(error.args)

    actual = outcome(sympy_bela)
    expected = stored_sympy_reference(
        "expr.nseries(x, 0, order): srepr or error class, text, and args",
        {"expr": form.format(a=argument), "positive": positive, "order": order},
        lambda: outcome(sympy),
    )
    assert actual == tuple(expected)


# Meijer G rebuilding must preserve its constructor sequence checks.
@pytest.mark.parametrize("slot", [0, 1])
@pytest.mark.parametrize(
    "replacement",
    [
        "u",
        'Dummy("u")',
        "Integer(0)",
        "pi",
        "u+1",
        "u**2",
        "exp(u)",
        "Tuple()",
        "Tuple(Tuple())",
        "Tuple(Tuple(),Tuple(),Tuple())",
        "Tuple(u,Tuple())",
        "Tuple(Tuple(),u)",
        "Tuple(Tuple(Rational(1,3)),Tuple())",
    ],
)
def test_meijerg_rebuild_sequences(slot, replacement, stored_sympy_reference):
    def outcome(module):
        ns = public(module)
        ns["u"] = module.Symbol("u")
        g = module.meijerg([module.Rational(1, 2)], [], [0], [], 2)
        try:
            result = g.xreplace({g.args[slot]: eval(replacement, ns)})
            return "ok", module.srepr(result)
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = stored_sympy_reference(
        "meijerg([Rational(1,2)], [], [0], [], 2).xreplace({g.args[slot]: replacement})",
        {"slot": slot, "replacement": replacement},
        lambda: outcome(sympy),
    )
    assert outcome(sympy_bela) == tuple(expected)


def test_noncommutative_lowergamma_constancy(stored_sympy_reference):
    def outcome(module):
        B = module.Symbol("B", commutative=False)
        r = module.Symbol("r", real=True)
        x = module.Symbol("x")
        try:
            return "ok", module.srepr(module.solve(module.lowergamma(B * r, 1), x))
        except Exception as error:  # noqa: BLE001 - compare the error
            return "err", type(error).__name__, str(error)

    expected = stored_sympy_reference(
        "solve(lowergamma(B*r, 1), x): srepr or exception class and text",
        {"B": {"commutative": False}, "r": {"real": True}},
        lambda: outcome(sympy),
    )
    assert outcome(sympy_bela) == tuple(expected)


@pytest.mark.parametrize(
    "greater", [False, True], ids=["tan-below-oo", "tan-above-minus-oo"]
)
def test_simplify_preserves_unbounded_tangent_conditions(greater):
    x = sympy_bela.Symbol("x")
    t = sympy_bela.tan(x)
    cond = -sympy_bela.oo < t if greater else t < sympy_bela.oo
    f = sympy_bela.Piecewise((0, cond), (1, True))
    result = sympy_bela.simplify(f)
    for k in (-2, 0, 2):
        for angle in (-sympy_bela.pi / 4, sympy_bela.pi / 4):
            assert result.subs(x, angle + k * sympy_bela.pi) == 0
