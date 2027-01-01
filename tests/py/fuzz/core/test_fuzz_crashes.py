"""The crashes the differential fuzzer found (Rust panics, stack overflows),
and their neighbours: bela must give SymPy's result or raise its exception.

A crash fails its own test instead of the test run: the bela cases run in
one child process, and any case the batch can't vouch for (it crashed, hung,
printed something else, or the child didn't exit cleanly) runs again in a
fresh subprocess of its own, as does a case whose batch answer is not the
expected one. So every assertion is decided as by a fresh process. SymPy's
answers, including the exception names this test compares, come from the
checked-in SymPy 1.14 observations (``stored_sympy_reference``). A crash or
hang during explicit reference refresh is never stored.
"""

import json
import queue
import re
import subprocess
import sys
import threading

import pytest
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from integral_answers import assert_rounds_exact, plain_integral
from module_namespace import public

FINITE_DOMAIN_ADOPTIONS = load_adoptions("finite_solver_domain_adoptions.json")
POWER_EXP_EXTENSIONS = load_adoptions("power_exp_extensions.json")

HUGE = "Integer(18446744073709551617)"  # 2**64 + 1

CASES = [
    # ratsimp's reduced(f, [g]) rejects noncommutative expressions: the
    # limit heuristics give up instead of retrying the ratsimp form forever.
    "limit(hermite(assoc_legendre(Symbol('A',commutative=False),1,Float('3.14159')+Symbol('B',commutative=False)),x)+sqrt(x*Symbol('B',commutative=False)),x,oo)",
    "limit(100+hermite(assoc_legendre(Symbol('A',commutative=False)+Integer(18446744073709551615),1,Float('3.14159')+y+Symbol('B',commutative=False)),y*y*Symbol('q',rational=True)+1+2*x+Symbol('q',rational=True))+sqrt(cos(E)*(y+x)*Symbol('B',commutative=False)),x,oo)",
    "ratsimp(sqrt(Symbol('B',commutative=False)/x))",
    "ratsimp(Symbol('A',commutative=False)*Symbol('B',commutative=False)+1/x)",
    "ratsimp(sin(Symbol('A',commutative=False)/2+1/x))",
    # Forced denesting must make progress before another rationalization step.
    "radsimp((z**Rational(-1,2))**(acos(4)**Rational(1,3)))",
    "radsimp(k/tan(n)**(x/2))",
    # GCD's numerical-to-exact coefficient conversion must be fallible.
    "integrate(erfc(Float('2.0e10',5))/x,x)",
    "integrate(Ei(Float('1.0')+Integer(18446744073709551617)+x)*(x+y*x),x)",
    "apart(x*exp_polar(Integer(18446744073709551617)/Float('0.5')),x)",
    "cancel(2**(Float('2.0e10')**2)*(1/(x+1)+1))",
    # A parameter power is a coefficient of the integration variable, not
    # a polynomial degree in that variable. Failure used to leak a pending
    # error into an unbounded infinite-equality split.
    "integrate(Piecewise((0,Ne(x-1,Symbol('m',integer=True,nonnegative=True)**(2**64+1))),(1,True)),x)",
    # A finite Float need not fit in a materialized Python integer.
    *[
        f"{fn}({sign}Float('2e10')**Integer(18446744073709551617))"
        for fn in ("floor", "ceiling", "frac")
        for sign in ("", "-")
    ],
    "frac(Integer(2)**(1/Float('1e-20',60)))",
    "frac(Integer(2)**(Float('1.0',5)+Integer(18446744073709551617)))",
    "1+sin(Ei(Integer(18446744073709551617)))",
    # Numeric result exponents are unbounded, including coefficients of
    # symbolic powers and complex half-integer powers.
    "(((x*Float('3.14159'))**(Rational(3,4)*Integer(18446744073709551617))).func.__name__, ((x*Float('3.14159'))**(Rational(3,4)*Integer(18446744073709551617))).args)",
    "powsimp(Float('-2.5')**(Integer(18446744073709551617)*Rational(1,2)))",
    "simplify(sqrt(Float('3.14159',30)**Integer(18446744073709551617)))",
    "diff(sqrt(Float('-2.5',30)**Integer(18446744073709551617)),x)",
    "series(0*sqrt(Float('3.14159',60)**Integer(18446744073709551617)),x,0,3)",
    "solve(Float('-2.5',60)**(Integer(18446744073709551617)+Rational(1,2)-Symbol('A',commutative=False)),x)",
    "limit((x**cos(x))**(E*x),x,-oo,'+')",
    "simplify(y**(x+1)*Symbol('C',commutative=False))",
    "solve(besselk(Float('2.0e+10'),1)/x-1,x)",
    *[
        f"besselsimp({fn}(Integer(10000),x))"
        for fn in ("besselj", "bessely", "besseli", "besselk")
    ],
    "integrate(tan(ff(x,5))+I,x)",
    # Noncommutative factor alternatives can recur even outside coefficient
    # extraction; every nc_simplify recursion path must be bounded.
    "solve(besselk(Symbol('B',commutative=False),Float('3.14159')+Symbol('k',integer=True))*Float('3.14159'),x)",
    "nc_simplify(besselk(Symbol('B',commutative=False),Float('3.14159')+Symbol('k',integer=True))*Float('3.14159'))",
    # Adaptive hypercomb precision must propagate the oracle's MemoryError.
    *[
        f"collect(expand(exp(uppergamma(airyai(Float('2.0e+10',{prec})),1))),x)"
        for prec in (15, 30)
    ],
    # Exact rational conversion of exponentially tiny Airy coefficients must
    # raise MemoryError instead of aborting in the native integer allocator.
    *[
        f"simplify(airyai(Float('{value}',60))-cos(1))"
        for value in ("2.0e+10", "3.0e+10")
    ],
    # Matrix column assignment in a degenerate polynomial system is checked.
    "solve(im(y+arg(x)**x),x)",
    # Polynomial root formulas require an exact coefficient count.
    "solve(Abs(exp(x**-2)),x)",
    # Order construction can return NaN, which has no .expr attribute.
    *[
        f"{fn}(Piecewise((0,x),(-1,True)),x).nseries(x,0,3)"
        for fn in ("besselj", "besseli", "bessely", "besselk")
    ],
    # Transcendental inversion can revisit equivalent equations endlessly.
    "solve(beta(1/(log(x,2)*(x-1)),x),x)",
    "solve(binomial(0,log(x,x+x)),x)",
    "solve(uppergamma(log(x,Rational(3,4)),x),x)",
    "solve(beta(y,2),x)",
    "solve(exp(x)-2,x)",
    # Solve must sample constants before attempting symbolic derivatives.
    *[f"solve(Mod(y,Float('0.1',{prec})**2),x)" for prec in (15, 30, 60)],
    "solve(Abs(sqrt(Symbol('A',commutative=False))),x)",
    # Derivative/Mods can keep generating Subs while doing an unevaluated
    # derivative. Bound native recursion and let Subs control its children.
    *[f"diff(Mod(y,Float('0.1',{prec})**2),y).doit()" for prec in (30, 60)],
    "Subs(Derivative(Function('f')(y),y),y,Function('g')(x)).doit()",
    "Subs(Derivative(Function('f')(y),x,y),y,Function('g')(x)).doit()",
    # Cylindrical Bessel order reduction must stop at the recursion limit.
    "simplify(besseli(100**4,y))",
    "solve(besseli(100**4,y),x)",
    *[
        f"expand_func({fn}({order},x))"
        for fn in ("besselj", "bessely", "besseli", "besselk")
        for order in ("10000", "-10000", "10000+Rational(1,3)")
    ],
    # Mutually recursive symbolic set reductions must reach RecursionError,
    # not exhaust the native stack.
    "str(SymmetricDifference(SymmetricDifference(Interval(x,2),FiniteSet(100,2)),Union(Interval(-1,0),FiniteSet(x,100))))",
    "Complement(Union(SymmetricDifference(FiniteSet(x),Interval(0,x,True,False)),FiniteSet(2,0)),SymmetricDifference(FiniteSet(x,-1),Interval(-oo,0,True,False)))",
    "Complement(Complement(S.Naturals,Union(Interval(-1,0),FiniteSet(0,1))),SymmetricDifference(Interval(-oo,0),FiniteSet(1)))",
    "SymmetricDifference(Interval(-1,2),FiniteSet(0,1))",
    "Complement(Interval(-oo,0),FiniteSet(-1))",
    # Characteristic factors over CC: SymPy compares complex numbers.
    "Matrix(3,3,[-1,0,0,1,Float('0.5'),I,0,0,0]).charpoly(Symbol('lamda')).as_expr()",
    "diag(Float('0.5'),I).charpoly().as_expr()",
    # Risch's non-elementary remainder can evaluate to NaN. Accessing its
    # function must raise AttributeError, not index an empty Rust args slice.
    "integrate(0**x,x)",
    "integrate(root(0,x),x)",
    "integrate(0**(x+1),x)",
    "integrate(0**(1/x),x)",
    "integrate(0**p,p)",
    "integrate(0**Symbol('n',negative=True),x)",
    # logcombine's numerator and denominator pops address the same key when
    # its coefficient equals its negative. Only SymPy raises KeyError(zoo).
    "logcombine(log(p)*zoo)",
    "simplify(log(p)*zoo)",
    "simplify(log(p)/0)",
    "expand(polylog(2,log(p)*factorial(-1)))",
    "solve(sin(log(p)/x),x)",
    "solve(log(Symbol('w',nonzero=True)**2)/0,x)",
    "solve(Symbol('k',integer=True)+(-1)**x,x)",
    # Heurisch's recursive splitter can make no progress with infinite
    # coefficients. Bound the native recursion like SymPy's Python stack.
    *[
        f"integrate({fn}({inf}/x),x)"
        for fn in ("sin", "cos", "exp", "exp_polar")
        for inf in ("oo", "-oo")
    ],
    "integrate(besseli(0,oo/x),x)",
    "integrate(binomial(zeta(1)/x,x),x)",
    "integrate(chebyshevt(zoo,1/x),x)",
    "integrate(x**(zoo/x),x)",
    "integrate(sinh(log(0,x)),x)",
    "integrate(log(x**Rational(1,3),x*zoo),x)",
    "integrate(log(x**Rational(1,3),x*zoo),x,risch=False)",
    "integrate(log(x**Rational(1,3),x*zoo),x,heurisch=True)",
    "integrate(sin(1/x),x)",
    "integrate(cos(1/x),x)",
    # Re-flattening an unevaluated bounds*zoo coefficient used to recurse
    # forever. Preserve SymPy's construction order and subsequent evaluation.
    "cancel(zoo*x*cos(oo))",
    "expand(zoo*x*cos(atanh(-1)))",
    "diff(sin(-oo)*x/0,p)",
    "(x*sin(-oo)/0).as_real_imag()",
    "integrate(zoo*cos(oo),x)",
    "x*sin(oo)*(-1/Integer(0))",
    *[f"expand(x*{fn}({inf})*zoo)" for fn in ("sin", "cos") for inf in ("oo", "-oo")],
    # Numeric-field inference accepts imaginary infinity as a coefficient;
    # conversion must raise SymPy's TypeError, never a Rust expect panic.
    *[
        call.format(e=e)
        for e in (
            "oo*I",
            "-oo*I",
            "atan(I)",
            "atan(-I)",
            "acot(I)",
            "acot(-I)",
            "asin(oo)",
            "asin(-oo)",
            "sqrt(-oo)",
            "oo",
            "-oo",
            "zoo",
            "nan",
            "I",
            "2+3*I",
        )
        for call in ("apart({e}, x)", "cancel({e})", "integrate(({e})*x, x)")
    ],
    # Exponents that don't fit a machine word panicked ("exponent fits").
    f"Matrix(3, 3, [Integer(2), Integer(0), Integer(0), Integer(-1), Integer(1), exp({HUGE}), Integer(0), Integer(1), x]).rref()",
    f"simplify(exp({HUGE}))",
    f"simplify(x**{HUGE})",
    f"cancel(exp({HUGE}))",
    f"cancel(x**{HUGE}/x)",
    f"factor(x**{HUGE}*x)",
    f"acsc(x**({HUGE}*x)).nseries(x, 0, 3)",
    f"integrate(x**({HUGE}**Rational(3, 2))*(y*x + (p + Float('-2.5')) + z*pi), x)",
    # Too large for a dense poly: allocating it overflowed the capacity.
    "simplify(x**(2**62))",
    "sqf(x**(2**63))",
    "cancel(exp(2**64 + 1) + exp(2))",
    # Comparing exp(2**62).evalf() with a rational converted the Float to
    # an exact rational of 2**62 bits (an allocation abort).
    "simplify(exp(2**62) + exp(2))",
    "exp(2**62).evalf() > 10**100",
    # Printing order of terms whose float overflows (inf) or underflows.
    "exp(2) + exp(2**63 - 1)",
    "exp(2) + exp(-(2**64))",
    "exp(2) + exp(2**64)*sin(1)",
    # exp + bc of the Float overflowed an i64 while printing it (an
    # allocation abort), and the power's exponent wrapped around.
    "str(Float(2)**(2**63 - 1))",
    "str(Float(2)**(-(2**63 - 1)))",
    # The order of nan is nan, and `o in nan` raises TypeError (a slice
    # index panicked).
    "limit(li(tan(x)), x, oo, '+')",
    # Invalid G-function parameters of a derivative (a panic).
    "diff(lowergamma(x/Integer(0), Integer(1)), x)",
    # Piecewise re-evaluated its changing canonical conditions until the
    # stack overflowed (SymPy: RecursionError).
    "cancel(Piecewise((Integer(0), Ge(x + 1/x, -x + z)), (Integer(-7), True)))",
    # Subs.doit alternated between two spellings of one Subs until the
    # stack overflowed.
    "solve(rf(1 + x, asec(x)), x)",
    "solve(Mod(1 + x, x**x), x)",
    "Subs(Derivative(rf(y, asec(x)), (y, 1), x), y, x + 1).doit()",
    "solve(Mod(x + y - 1, x + sin(z)), x)",
    # Powers above 2**24 kept whole as their own generator where that is
    # exactly SymPy's answer: cancel with the base in no other generator,
    # and cancel of a polynomial.
    "cancel((x**(2**40) - 1)/(x**(2**40) + 1))",
    "cancel((x**(2**40) + 1)/(y - x**(2**40)))",
    "cancel(exp(2**64 + 1)/(exp(2**64 + 1) + y))",
    "simplify(x**(2**40) + x)",
    "factor(x**(2**64 + 1), x)",
    "factor_list(x**(2**64 + 1))",
    # _solveset recursed without end (a stack overflow; SymPy:
    # RecursionError).
    "solveset(x**Symbol('n', negative=True) + 1, x)",
    # Characteristic factors over CC[x] compare their sort keys, which
    # reach complex coefficients, for which SymPy has no order.
    "Matrix(2,2,[1,0,x*Float('1.0',60)*I,-1]).charpoly(Symbol('lamda')).as_expr()",
    "Matrix(3,3,[-1,0,0,1,Float('0.5'),I,0,0,x]).charpoly(Symbol('lamda')).as_expr()",
    "Matrix(2,2,[1,0,x*Float('1.0')*I,2]).charpoly(Symbol('lamda')).as_expr()",
    "Matrix(2,2,[x,0,Float('1.0'),-1]).charpoly(Symbol('lamda')).as_expr()",
    # mpf_pow_int of zero to an exponent beyond a machine word is zero
    # (its exact small-mantissa branch); the Hurwitz zeta term 0**-n
    # then divides by zero.
    "Ge(zeta(Integer(18446744073709551617),Float('-0.0')),0)",
    "zeta(Integer(18446744073709551617),Float('-0.0')).is_positive",
    "zeta(Integer(18446744073709551617),Float('0.0')).evalf()",
    # Mod.eval's gcd catches only PolynomialError: converting a Float too
    # small for an exact rational raises OverflowError.
    "diff(Mod(x,Float('0.5')**Integer(18446744073709551617)),x)",
    "Mod(x,Float('0.5')**Integer(18446744073709551617))",
    "Mod(2*x,Float('0.25')**Integer(18446744073709551617))",
    "Mod(x,Float('0.5')**10)",
    # Division over a fraction field cancels each product of a term,
    # which can fail (an exact rational of an extreme Float).
    "apart(1/((1-y)*exp_polar(Integer(18446744073709551617)/Float('0.5'))),x)",
    "apart(x/((1-y)*exp_polar(Integer(18446744073709551617)/Float('0.5'))),x)",
    # _construct_composite's is_algebraic query on a number generator
    # raises (laguerre's mpmath evaluation takes another argument); a
    # swallowed error left apart's cancel recursing without end.
    "apart(-Piecewise((0,Symbol('r',real=True)),(Symbol('c',complex=True,finite=True),True))*exp(Symbol('r',real=True))+1296*laguerre(catalan(Rational(2,3)),exp(2))/625,x)",
    "apart(-Piecewise((0,x>0),(y,True))*exp(z)+laguerre(catalan(Rational(2,3)),exp(2)),x)",
    "apart(x+laguerre(catalan(Rational(2,3)),exp(2)),x)",
    "factor(x+laguerre(catalan(Rational(2,3)),exp(2)))",
    "Poly(x+laguerre(catalan(Rational(2,3)),exp(2)),x)",
    # Risch's _exp_part reads `.exp` of every exponential atom; one that
    # evaluated to a number (1.0**exp(x) is 1) has none (AttributeError).
    "integrate(Float('1.0')**exp(x),x)",
    "integrate(Float('1.0')**((-1)**Rational(3,2))**x+y,x)",
    "integrate(Float('2.0')**exp(x),x)",
    "integrate(Integer(1)**exp(x),x)",
    # deltaintegrate's expanded DiracDelta(-oo*x) is nan: `.args[0]`
    # (IndexError).
    "integrate(DiracDelta(x*-oo)*(x*Float('1e-20'))**-2,x)",
    "integrate(DiracDelta(x*oo)*x,x)",
    "integrate(DiracDelta(2*x)*(x+1)**-2,x)",
]

PROGRAM = """
import sys
from importlib import import_module
M = import_module("sympy_bela.sympy" if sys.argv[1] == "sympy_bela" else sys.argv[1])
ns = {k: getattr(M, k) for k in dir(M) if not k.startswith("_")}
ns.update(x=M.Symbol("x"), y=M.Symbol("y"), z=M.Symbol("z"), p=M.Symbol("p", positive=True))
try:
    v = eval(sys.argv[2], ns)
    r = M.srepr(v) if not isinstance(v, tuple) else repr(tuple(M.srepr(a) for a in v))
except Exception as e:
    print("ERR", type(e).__name__)
else:
    print(r)
"""


def outcome(module: str, case: str, timeout: float = 300, *, runner=None) -> str:
    if runner is not None:
        r = runner.run(PROGRAM, [module, case], timeout=timeout)
    else:
        r = subprocess.run(
            [sys.executable, "-c", PROGRAM, module, case],
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
    assert r.returncode == 0, f"{module} crashed ({r.returncode}): {r.stderr[-2000:]}"
    return r.stdout.strip()


# The selected bela cases, one after another in one child.
BATCH_PROGRAM = """
import json, sys
import sympy_bela.sympy as M
ns = {k: getattr(M, k) for k in dir(M) if not k.startswith("_")}
ns.update(x=M.Symbol("x"), y=M.Symbol("y"), z=M.Symbol("z"), p=M.Symbol("p", positive=True))
for i, case in enumerate(json.loads(sys.argv[1])):
    print("\\0START", i, flush=True)
    try:
        v = eval(case, ns)
        r = M.srepr(v) if not isinstance(v, tuple) else repr(tuple(M.srepr(a) for a in v))
    except Exception as e:
        r = "ERR " + type(e).__name__
    print("\\0DONE", json.dumps(r), flush=True)
"""
START, DONE = "\0START ", "\0DONE "

# After this many batch children fail, the remaining cases run fresh.
BATCH_ATTEMPTS = 3


def run_batch(cases: list[tuple[str, float]]):
    """Run ``cases`` [(case, timeout)] in one bela child. Returns
    ({case: output}, index of the case running when it failed or None,
    whether it exited cleanly). A case that printed anything else, which
    a fresh child's output would show, gets no output here."""
    child = subprocess.Popen(
        [sys.executable, "-c", BATCH_PROGRAM, json.dumps([c for c, _ in cases])],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
    )
    lines: queue.Queue = queue.Queue()

    def read():
        for line in child.stdout:
            lines.put(line)
        lines.put(None)

    threading.Thread(target=read, daemon=True).start()
    results, running, other = {}, None, False
    try:
        while True:
            timeout = cases[running][1] if running is not None else 300
            try:
                line = lines.get(timeout=timeout)
            except queue.Empty:
                return results, running, False
            if line is None:
                break
            if line.startswith(START):
                running, other = int(line[len(START) :]), False
            elif line.startswith(DONE) and running is not None:
                if not other:
                    output = json.loads(line[len(DONE) :]).strip()
                    results[cases[running][0]] = output
                running = None
            elif running is None:
                # Output at startup or exit, which every fresh child shows.
                return {}, None, False
            else:
                other = True
        return results, running, child.wait() == 0 and running is None
    finally:
        child.kill()
        child.wait()


class belaBatch:
    """bela outcomes of this module's selected cases, from batch children."""

    def __init__(self, cases: list[tuple[str, float]]):
        self.cases = cases
        self.results: dict[str, str] | None = None

    def get(self, case: str) -> str | None:
        if self.results is None:
            self.results = {}
            pending = self.cases
            for _ in range(BATCH_ATTEMPTS):
                results, running, clean = run_batch(pending)
                if clean:
                    self.results = results
                    break
                if running is None:
                    break
                # The failing case runs alone; the others again in a new
                # batch, since their child didn't exit cleanly.
                pending = pending[:running] + pending[running + 1 :]
                if not pending:
                    break
        return self.results.get(case)


TIMEOUTS = {"test_fuzz_crash": 300, "test_huge_exponent_raises_not_implemented": 60}


@pytest.fixture(scope="module")
def bela_batch(request):
    return belaBatch(
        [
            (item.callspec.params["case"], TIMEOUTS[item.originalname])
            for item in request.session.items
            if item.module is request.module and item.originalname in TIMEOUTS
        ]
    )


def bela_outcome(batch: belaBatch, case: str, accept, timeout: float = 300) -> str:
    """The batch's output when ``accept`` takes it, else a fresh child's."""
    got = batch.get(case)
    if got is not None and accept(got):
        return got
    return outcome("sympy_bela", case, timeout)


def normalize(s: str) -> str:
    # Dummies are numbered per process.
    return re.sub(r"dummy_index=-?\d+", "dummy_index=_", s)


@pytest.fixture(scope="module")
def sympy_process():
    from pristine_python import PristinePython

    runner = PristinePython()
    yield runner
    runner.close()


# Do not reproduce the pinned AttributeError: without an exponent domain,
# a zero-base power need not have an unconditional primitive.
ZERO_BASE_INTEGRALS = {
    "integrate(0**x,x)",
    "integrate(root(0,x),x)",
    "integrate(0**(x+1),x)",
    "integrate(0**(1/x),x)",
}


# Reviewed answers, as (SymPy's, ours). With w = acos(4)**(1/3) SymPy gives
# sqrt(z**w)/z**w, which has the opposite sign at z = -3
# (docs/known-differences/radsimp-rewrites-half-integer-powers-as-square-roots.md).
# Algebraic expectations for the three callers: neither apart expression
# has an x-dependent denominator, and the Poly has the coefficient list [1, constant].
_LAGUERRE_CONSTANT = "laguerre(catalan(Rational(2,3)),exp(2))"
_LAGUERRE_PIECEWISE = (
    "-Piecewise((0,Symbol('r',real=True)),(Symbol('c',complex=True,finite=True),True))"
    "*exp(Symbol('r',real=True))+1296*" + _LAGUERRE_CONSTANT + "/625"
)
LAGUERRE_EXACT_ORIGINALS = {
    f"apart({_LAGUERRE_PIECEWISE},x)": _LAGUERRE_PIECEWISE,
    f"apart(x+{_LAGUERRE_CONSTANT},x)": f"x+{_LAGUERRE_CONSTANT}",
    f"Poly(x+{_LAGUERRE_CONSTANT},x)": f"Poly.from_list([1,{_LAGUERRE_CONSTANT}],x)",
}

REVIEWED = {
    "cancel(Piecewise((Integer(0), Ge(x + 1/x, -x + z)), (Integer(-7), True)))": (
        "ERR RecursionError",
        (
            "Piecewise(ExprCondPair(Integer(0), GreaterThan(Add(Symbol('x'), "
            "Mul(Integer(-1), Symbol('z'))), Mul(Integer(-1), Pow(Symbol('x'), "
            "Integer(-1)), Add(Pow(Symbol('x'), Integer(2)), Integer(1))))), "
            "ExprCondPair(Integer(-7), true))"
        ),
    ),
    "radsimp((z**Rational(-1,2))**(acos(4)**Rational(1,3)))": (
        (
            "Mul(Pow(Symbol('z'), Mul(Integer(-1), Pow(acos(Integer(4)), Rational(1, 3)))), "
            "Pow(Pow(Symbol('z'), Pow(acos(Integer(4)), Rational(1, 3))), Rational(1, 2)))"
        ),
        (
            "Pow(Symbol('z'), Mul(Integer(-1), Rational(1, 2), "
            "Pow(acos(Integer(4)), Rational(1, 3))))"
        ),
    ),
    # Construction of Ei at a finite positive integer needs no floating
    # approximation; the enormous real value can remain symbolic.
    "1+sin(Ei(Integer(18446744073709551617)))": (
        "ERR OverflowError",
        "Add(sin(Ei(Integer(18446744073709551617))), Integer(1))",
    ),
    # 1.0**w is 1.0 for every finite w.
    "integrate(Float('1.0')**exp(x),x)": (
        "ERR AttributeError",
        "Mul(Pow(Float('1.0', precision=53), exp(Symbol('x'))), Symbol('x'))",
    ),
    # A constant below every hardware number, with its own wide exponent.
    "integrate(erfc(Float('2.0e10',5))/x,x)": (
        "ERR OverflowError",
        "Mul(Float('1.667888e-173718041803217690263', precision=20), log(Symbol('x')))",
    ),
    "integrate(Float('1.0')**((-1)**Rational(3,2))**x+y,x)": (
        "ERR AttributeError",
        "Mul(Symbol('x'), Add(Symbol('y'), Integer(1)))",
    ),
}

# Integrals with Floats of which `integrate` makes exact fractions first. The
# answer is compared by the numbers of the exact integral.
EXACT_FIRST = {
    "integrate(Ei(Float('1.0')+Integer(18446744073709551617)+x)*(x+y*x),x)",
    (
        "integrate(x**(Integer(18446744073709551617)**Rational(3, 2))"
        "*(y*x + (p + Float('-2.5')) + z*pi), x)"
    ),
}


# A factor that is its own negative (zoo), and complex floats put in order.
ENDED_ERRORS = {
    "logcombine(log(p)*zoo)": (
        "ERR KeyError",
        "Mul(zoo, log(Symbol('p', positive=True)))",
    ),
    "simplify(log(p)*zoo)": (
        "ERR KeyError",
        "Mul(zoo, log(Symbol('p', positive=True)))",
    ),
    "simplify(log(p)/0)": ("ERR KeyError", "Mul(zoo, log(Symbol('p', positive=True)))"),
    "expand(polylog(2,log(p)*factorial(-1)))": (
        "ERR KeyError",
        "polylog(Integer(2), Mul(zoo, log(Symbol('p', positive=True))))",
    ),
    "solve(sin(log(p)/x),x)": (
        "ERR KeyError",
        "[Mul(Pow(pi, Integer(-1)), log(Symbol('p', positive=True)))]",
    ),
    "solve(log(Symbol('w',nonzero=True)**2)/0,x)": ("ERR KeyError", "[]"),
    "solve(Symbol('k',integer=True)+(-1)**x,x)": (
        "ERR KeyError",
        "[Mul(Integer(-1), I, Pow(pi, Integer(-1)), log(Mul(Integer(-1), Symbol('k', integer=True))))]",
    ),
    "Matrix(3,3,[-1,0,0,1,Float('0.5'),I,0,0,0]).charpoly(Symbol('lamda')).as_expr()": (
        "ERR TypeError",
        "Add(Mul(Float('1.0', precision=53), Pow(Symbol('lamda'), Integer(3))), Mul(Float('0.5', precision=53), Pow(Symbol('lamda'), Integer(2))), Mul(Integer(-1), Float('0.5', precision=53), Symbol('lamda')))",
    ),
    "diag(Float('0.5'),I).charpoly().as_expr()": (
        "ERR TypeError",
        "Add(Mul(Float('1.0', precision=53), Pow(Symbol('lambda'), Integer(2))), Mul(Symbol('lambda'), Add(Float('-0.5', precision=53), Mul(Integer(-1), Float('1.0', precision=53), I))), Mul(Float('0.5', precision=53), I))",
    ),
    "Matrix(2,2,[1,0,x*Float('1.0',60)*I,-1]).charpoly(Symbol('lamda')).as_expr()": (
        "ERR TypeError",
        "Add(Mul(Float('1.0', precision=203), Pow(Symbol('lamda'), Integer(2))), Float('-1.0', precision=203))",
    ),
    "Matrix(3,3,[-1,0,0,1,Float('0.5'),I,0,0,x]).charpoly(Symbol('lamda')).as_expr()": (
        "ERR TypeError",
        "Add(Mul(Float('1.0', precision=53), Pow(Symbol('lamda'), Integer(3))), Mul(Pow(Symbol('lamda'), Integer(2)), Add(Float('0.5', precision=53), Mul(Integer(-1), Float('1.0', precision=53), Symbol('x')))), Mul(Symbol('lamda'), Add(Mul(Integer(-1), Float('0.5', precision=53), Symbol('x')), Float('-0.5', precision=53))), Mul(Float('0.5', precision=53), Symbol('x')))",
    ),
    "Matrix(2,2,[1,0,x*Float('1.0')*I,2]).charpoly(Symbol('lamda')).as_expr()": (
        "ERR TypeError",
        "Add(Mul(Float('1.0', precision=53), Pow(Symbol('lamda'), Integer(2))), Mul(Integer(-1), Float('3.0', precision=53), Symbol('lamda')), Float('2.0', precision=53))",
    ),
}
REVIEWED |= ENDED_ERRORS


def pinned_reference_inputs():
    return {
        "observation": "srepr or exception type from isolated crash replay",
        "symbols": {"x": {}, "y": {}, "z": {}, "p": {"positive": True}},
        "recursion_limit": sys.getrecursionlimit(),
    }


def assert_exact_first(case):
    names = {**vars(sympy_bela), "p": sympy_bela.Symbol("p", positive=True)}
    names.update({s: sympy_bela.Symbol(s) for s in "xyz"})
    f, x = plain_integral(case, names)
    assert_rounds_exact(f, x, sympy_bela.integrate(f, x))


@pytest.mark.parametrize("case", CASES)
def test_fuzz_crash(case, bela_batch, stored_sympy_reference, sympy_process):
    if case in ZERO_BASE_INTEGRALS:
        expected = "ERR NotImplementedError"
        assert bela_outcome(bela_batch, case, lambda r: r == expected) == expected
        return
    expected = stored_sympy_reference(
        case,
        pinned_reference_inputs(),
        lambda: normalize(outcome("sympy", case, runner=sympy_process)),
    )
    if case == "limit((x**cos(x))**(E*x),x,-oo,'+')":
        # The same case is in series/gruntz/data/gruntz_adoptions.json. An
        # error inside the computation says nothing about the limit, which
        # doesn't exist: the magnitude is near 0 and large again and again.
        assert expected == "ERR TypeError"
        got = bela_outcome(bela_batch, case, lambda r: r.startswith("Limit("))
        assert got.startswith("Limit(")
        return
    if expected == "ERR TypeError" and case in LAGUERRE_EXACT_ORIGINALS:
        # The upstream fallback calls mpmath.laguerre with too few arguments.
        # These apart cases have no x-denominator and the Poly is linear.
        expression = LAGUERRE_EXACT_ORIGINALS[case]
        ns = public(sympy_bela)
        ns["x"] = sympy_bela.Symbol("x")
        reviewed = normalize(sympy_bela.srepr(eval(expression, ns)))
        assert (
            normalize(
                bela_outcome(bela_batch, case, lambda r: normalize(r) == reviewed)
            )
            == reviewed
        )
        return
    if case in EXACT_FIRST:
        assert_exact_first(case)
        return
    if case in REVIEWED:
        sympy_answer, reviewed = REVIEWED[case]
        assert expected == sympy_answer
        expected = reviewed
    expected = adopted_expected(FINITE_DOMAIN_ADOPTIONS, case, expected)
    expected = adopted_expected(POWER_EXP_EXTENSIONS, case, expected)
    got = bela_outcome(bela_batch, case, lambda r: normalize(r) == expected)
    assert normalize(got) == expected


TOO_LARGE = [
    # The answer with x**(2**40) as an independent generator would be
    # incomplete or wrong (gcd 1, roots [1]); SymPy's dense algorithms
    # don't finish these, so bela raises at once.
    "gcd(x**(2**40) - 1, x**2 - 1)",
    "lcm(x**(2**40) - 1, x**2 - 1)",
    "gcd(x**(2**40) - 1, y)",
    "solve(x**(2**40) - 1, x)",
    "factor(x**(2**40) - 1)",
    "roots(x**(2**40) - 1)",
    "resultant(x**(2**40) - 1, x - 2)",
    "Poly(x**(2**64 + 1), x)",
    "degree(x**(2**30), x)",
    "integrate(x**(2**40), x)",
]


@pytest.mark.parametrize("case", TOO_LARGE)
def test_huge_exponent_raises_not_implemented(case, bela_batch):
    want = "ERR NotImplementedError"
    got = bela_outcome(bela_batch, case, lambda r: r == want, timeout=60)
    assert got == want


def test_exp_past_the_float_range_is_not_infinite():
    """Huge exponentials stay finite, with the oracle's exact numeric value;
    treating them as infinity previously made exp(2**63) + exp(2) zero."""
    import sympy as S
    import sympy_bela.sympy as M

    big = M.exp(2**64 + 1)
    assert M.srepr(big.evalf()) == S.srepr(S.exp(2**64 + 1).evalf())
    assert (M.exp(2**63) + M.exp(2)).is_zero is not True
    assert (M.exp(2**63) + M.exp(2)).is_positive is not False
    assert M.simplify(M.exp(2**64 + 1) + M.exp(2)) != 0


def test_engine_usable_after_panic():
    """A caught panic leaves no pending error behind (the fuzzer saw
    `apart(x, x)` and `srepr(Integer(100))` fail after one)."""
    code = """
from sympy_bela.sympy import Integer, Symbol, apart, cos, pi, srepr, sin
from sympy_bela._sympy_bela import _panic_for_testing
x = Symbol("x")
for _ in range(60):
    try:
        _panic_for_testing()
    except RuntimeError as e:
        assert str(e) == "Bela internal error (Rust panic): panic_for_testing", e
    else:
        raise AssertionError("no panic")
assert apart(x, x) == x
assert srepr(Integer(100)) == "Integer(100)"
assert sin(pi) == 0 and cos(pi) == -1
assert str(sin(x).diff(x)) == "cos(x)"
print("ok")
"""
    r = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        timeout=300,
        check=False,
    )
    assert r.returncode == 0 and r.stdout.strip() == "ok", r.stderr[-2000:]
