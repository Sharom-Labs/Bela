"""Rigorous numeric referee, part 1: certified evaluation with Arb balls.

Evaluates a SymPy (or bela, through its ``srepr``) expression at a point
with python-flint's ``acb`` midpoint-radius balls, raising ``Uncertified``
whenever it can't prove its answer: an operation it doesn't map, a
non-finite ball (a pole, ``oo``, ``nan``), a branch or Piecewise condition
the ball can't decide, or a ball still too wide at the precision cap.

Every function maps to the python-flint function with SymPy's definition and
principal branch (``acot(z) = atan(1/z)``, ``Heaviside(0) = 1/2``, ...);
anything without such a mapping is ``Uncertified``, never a guess. Arb's
enclosures hold for every point of an input ball, discontinuous functions
included, so a ball that excludes a value excludes it on the whole
neighbourhood the ball covers.

python-flint (MIT bindings; FLINT/Arb itself is LGPL-3.0-or-later) is a
test/dev dependency only: bela never imports it at run time.

Parts: ``_referee`` (this file: evaluation, points, zero tests),
``_referee_judge`` (judgements and verdicts per operation),
``_referee_hook`` (the fuzzer's optional, stdlib-only glue) and the
``referee.py`` command line.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import contextlib
import random
from dataclasses import dataclass
from fractions import Fraction

import flint
from flint import acb, arb, ctx, fmpq, fmpz

PRECS = (64, 128, 256, 512, 1024, 2048)  # escalation, bits; the last is the cap
DIGITS = 30  # agreement tolerance for exact expressions, decimal digits


class Uncertified(Exception):
    """The referee can't certify this evaluation (the reason is the message)."""


@contextlib.contextmanager
def precision(bits: int):
    old = ctx.prec
    ctx.prec = bits
    try:
        yield
    finally:
        ctx.prec = old


# ---------------------------------------------------------------- points


@dataclass(frozen=True)
class Value:
    """A point coordinate: an exact complex rational, or a ball around it
    (``rad`` > 0: a real interval when ``im`` is 0 and ``real``, else a
    complex disc)."""

    re: Fraction
    im: Fraction = Fraction(0)
    rad: Fraction = Fraction(0)
    real: bool = True

    def ball(self) -> acb:
        r = arb(fmpq(self.re.numerator, self.re.denominator))
        i = arb(fmpq(self.im.numerator, self.im.denominator))
        if self.rad:
            rad = arb(fmpq(self.rad.numerator, self.rad.denominator)).upper()
            r = arb(r.mid(), rad + r.rad())
            if not self.real:
                i = arb(i.mid(), rad + i.rad())
        return acb(r, i)

    def widen(self, rad: Fraction) -> Value:
        return Value(self.re, self.im, rad, self.real)

    def sympy(self, S):
        return S.Rational(self.re.numerator, self.re.denominator) + S.I * S.Rational(
            self.im.numerator, self.im.denominator
        )

    def __str__(self):
        s = str(self.re) if not self.im else f"{self.re}{self.im:+}*I"
        return s + (f" ± {float(self.rad):.1e}" if self.rad else "")


def domain(sym) -> str:
    """The sampling domain SymPy's assumptions give ``sym``."""
    a = sym.assumptions0
    if a.get("commutative") is False:
        return "noncommutative"
    if a.get("integer"):
        if a.get("even"):
            return "even"
        if a.get("odd"):
            return "odd"
        if a.get("positive"):
            return "posint"
        if a.get("negative"):
            return "negint"
        if a.get("nonnegative"):
            return "nonnegint"
        return "nonzeroint" if a.get("nonzero") else "integer"
    if a.get("rational"):
        return "rational"
    if a.get("positive") or a.get("extended_positive"):
        return "positive"
    if a.get("negative") or a.get("extended_negative"):
        return "negative"
    if a.get("nonnegative"):
        return "positive"
    if a.get("nonpositive"):
        return "negative"
    if a.get("real") or a.get("extended_real"):
        return "real"
    if a.get("imaginary"):
        return "imaginary"
    return "complex"


DISCRETE = {"even", "odd", "posint", "negint", "nonnegint", "nonzeroint", "integer"}


def _frac(rng, lo, hi, den=(3, 5, 7, 11, 13)) -> Fraction:
    d = rng.choice(den)
    return Fraction(rng.randint(int(lo * d), int(hi * d)), d) + Fraction(1, 97 * d)


def sample(dom: str, rng: random.Random, real_only=False) -> Value:
    """A random point of domain ``dom``: small non-integer rationals for the
    continuous domains (away from the integers where many functions have
    poles), small integers for the discrete ones."""
    if dom in DISCRETE:
        lo, hi = {
            "posint": (1, 6),
            "negint": (-6, -1),
            "nonnegint": (0, 6),
        }.get(dom, (-6, 6))
        while True:
            v = rng.randint(lo, hi)
            if dom == "even" and v % 2:
                continue
            if dom == "odd" and not v % 2:
                continue
            if dom == "nonzeroint" and v == 0:
                continue
            return Value(Fraction(v))
    if dom == "positive":
        return Value(abs(_frac(rng, 0, 3)) + Fraction(1, 10))
    if dom == "negative":
        return Value(-abs(_frac(rng, 0, 3)) - Fraction(1, 10))
    if dom in ("real", "rational"):
        return Value(_frac(rng, -3, 3))
    if dom == "imaginary":
        return Value(Fraction(0), _frac(rng, -3, 3), real=False)
    if dom == "complex":
        if real_only:
            return Value(_frac(rng, -3, 3))
        return Value(_frac(rng, -3, 3), _frac(rng, -3, 3), real=False)
    raise Uncertified(f"can't sample a {dom} symbol")


def points(syms, n: int, seed=0, real_first=2) -> list[dict]:
    """``n`` random points for symbols ``syms``: the first ``real_first`` put
    unrestricted symbols on the real line, the rest in the complex plane."""
    rng = random.Random(f"referee:{seed}")
    syms = sorted(syms, key=lambda s: s.name)
    out = []
    for i in range(n):
        out.append({s: sample(domain(s), rng, real_only=i < real_first) for s in syms})
    return out


def neighbourhood(point: dict, rad=Fraction(1, 2**40)) -> dict:
    """Balls of radius ``rad`` around ``point``: exact for discrete symbols,
    real intervals for real ones, complex discs for unrestricted ones (so a
    branch cut through the point widens the ball instead of letting Arb's
    and SymPy's conventions on the cut decide)."""
    out = {}
    for s, v in point.items():
        dom = domain(s)
        if dom in DISCRETE or dom == "rational":
            out[s] = v
        elif dom in ("complex", "imaginary"):
            out[s] = Value(v.re, v.im, rad, real=False)
        else:
            out[s] = v.widen(rad)
    return out


# ---------------------------------------------------------------- evaluation


def as_sympy(e):
    """A SymPy object for ``e`` (a bela object goes through ``srepr``)."""
    import sympy

    mod = type(e).__module__ or ""
    if mod.partition(".")[0] == "sympy" or isinstance(e, (int, float, complex)):
        return sympy.sympify(e)
    import sympy_bela.sympy as sympy_bela

    return parse(sympy_bela.srepr(e))


def parse(text: str):
    """A SymPy object from an ``srepr`` text (also lists, tuples and dicts of
    them, and the fuzzer's ``set{...}`` rendering)."""
    import sympy
    from sympy.functions.elementary.piecewise import ExprCondPair

    ns = {k: getattr(sympy, k) for k in dir(sympy) if not k.startswith("_")}
    # These are actual srepr constructor names, not exported top-level names.
    # Keep their real classes/arguments rather than flattening Piecewise or
    # mistaking an interval-valued result for an ordinary scalar.
    ns.update(ExprCondPair=ExprCondPair, AccumulationBounds=sympy.AccumBounds)
    ns.update(true=True, false=False)
    return eval(_sets_to_lists(text), {"__builtins__": {}}, ns)


def _sets_to_lists(text: str) -> str:
    """The fuzzer renders Python sets as ``set{a, b}``: read them as lists."""
    out, stack, i = [], [], 0
    while i < len(text):
        if text.startswith("set{", i):
            out.append("[")
            stack.append("]")
            i += 4
            continue
        ch = text[i]
        if ch in "'\"":  # skip a string literal
            j = i + 1
            while j < len(text) and text[j] != ch:
                j += 2 if text[j] == "\\" else 1
            out.append(text[i : j + 1])
            i = j + 1
            continue
        if ch == "{":
            stack.append("}")
        elif ch == "}" and stack:
            ch = stack.pop()
        out.append(ch)
        i += 1
    return "".join(out)


def _q(r) -> arb:
    return arb(fmpq(int(r.p), int(r.q)))


def _float(f) -> arb:
    sign, man, exp, _ = f._mpf_
    if not man and exp:  # inf / nan encodings
        raise Uncertified("non-finite Float")
    v = arb(fmpz(int(man))) * arb(2) ** int(exp)
    return -v if sign else v


def _finite(v):
    if not v.is_finite():
        raise Uncertified("non-finite ball (pole, overflow or undefined)")
    return v


def _real(v: acb, what: str) -> arb:
    """The real part of ``v``, which must be exactly real (an exact zero
    imaginary part): comparisons and real-only functions need it."""
    if not v.imag.is_zero():
        if not v.imag.contains(0):
            raise Uncertified(f"{what} of a non-real value")
        raise Uncertified(f"can't certify that the argument of {what} is real")
    return v.real


def _truth_real(a: arb, b: arb, op: str):
    d = a - b
    if op in ("<", "<="):
        d = -d
        op = ">" if op == "<" else ">="
    if d > 0:
        return True
    if op == ">=" and d.is_exact() and d.is_zero():
        return True
    if d < 0:
        return False
    if op == ">" and d.is_exact() and d.is_zero():
        return False
    raise Uncertified("can't decide a comparison")


def _no_zero(v, name):
    if v.contains(0):
        raise Uncertified(f"{name} at a possible zero")
    return v


def _rpow(b: acb, e, ev, analytic):
    if e.is_Integer:
        return b ** int(e)
    if e.is_Rational and e.q <= 64:
        if analytic and e.q != 2:
            root = acb.pow(b, acb(arb(fmpq(1, int(e.q)))), analytic=True)
        else:
            root = b.sqrt(analytic=analytic) if e.q == 2 else b.root(int(e.q))
        if int(e.p) < 0 and root.contains(0):
            raise Uncertified("negative power of a possible zero")
        return root ** int(e.p)
    ex = ev(e)
    if b.contains(0):
        if b.is_exact() and b.is_zero() and ex.real > 0:
            return acb(0)
        raise Uncertified("power of a possible zero")
    return acb.pow(b, ex, analytic=analytic)


def _sign(v: acb):
    if v.is_exact() and v.is_zero():
        return acb(0)
    _no_zero(v, "sign")
    return v.sgn()


def _heaviside(args, ev, S):
    x = _real(ev(args[0]), "Heaviside")
    if x > 0:
        return acb(1)
    if x < 0:
        return acb(0)
    if x.is_exact() and x.is_zero():
        h0 = args[1] if len(args) > 1 else S.Half
        return ev(h0)
    raise Uncertified("Heaviside at a possible zero")


def _floorlike(v: acb, fn) -> acb:
    re = fn(v.real)
    im = arb(0) if v.imag.is_zero() else fn(v.imag)
    return acb(re, im)


def _int_arg(v: acb, what) -> int:
    n = v.real.unique_fmpz() if v.imag.is_zero() and v.real.is_exact() else None
    if n is None:
        raise Uncertified(f"{what} needs a certified integer")
    return int(n)


def _legendre(n: acb, x: acb) -> acb:
    # This API denotes polynomials, not Arb's fractional-degree Legendre
    # function. Its integer negative-index extension is P_-m = P_(m-1).
    degree = _int_arg(n, "Legendre polynomial degree")
    return x.legendre_p(acb(-degree - 1 if degree < 0 else degree))


def _chebyshevt(n: acb, x: acb) -> acb:
    degree = _int_arg(n, "Chebyshev T polynomial degree")
    return x.chebyshev_t(acb(abs(degree)))


def _chebyshevu(n: acb, x: acb) -> acb:
    degree = _int_arg(n, "Chebyshev U polynomial degree")
    if degree == -1:
        return acb(0)
    if degree < -1:
        return -x.chebyshev_u(acb(-degree - 2))
    return x.chebyshev_u(acb(degree))


def _hermite(n: acb, x: acb) -> acb:
    # Arb's Hermite function continues to negative/noninteger degrees;
    # SymPy's Hermite polynomial does not make that domain claim.
    if _int_arg(n, "Hermite polynomial degree") < 0:
        raise Uncertified("Hermite polynomial degree must be nonnegative")
    return x.hermite_h(n)


def _laguerre(n: acb, x: acb) -> acb:
    # The polynomial API requires an integer degree. Arb also defines a
    # noninteger continuation, which cannot certify this input's domain.
    degree = _int_arg(n, "Laguerre polynomial degree")
    if degree >= 0:
        return x.laguerre_l(n)
    # SymPy explicitly defines L_-m(x)=exp(x)*L_(m-1)(-x). Arb's direct
    # negative-degree call can be indeterminate; use that exact identity.
    if degree < -1000:
        raise Uncertified("negative Laguerre degree exceeds continuation budget")
    return x.exp() * (-x).laguerre_l(acb(-degree - 1))


def _assoc_laguerre(n: acb, a: acb, x: acb) -> acb:
    # The zero-parameter identity includes ordinary Laguerre's explicitly
    # supported negative integer extension; otherwise certify polynomials.
    if a.is_zero():
        return _laguerre(n, x)
    if _int_arg(n, "associated Laguerre polynomial degree") < 0:
        raise Uncertified("associated Laguerre degree outside polynomial branch")
    return x.laguerre_l(n, a)


def _gegenbauer(n: acb, a: acb, x: acb) -> acb:
    if _int_arg(n, "Gegenbauer polynomial degree") < 0:
        # Do not silently choose between negative-degree extensions. UNKNOWN
        # is not a domain error, a certified zero, or a SymPy bug candidate.
        raise Uncertified("Gegenbauer degree outside certified polynomial branch")
    return x.gegenbauer_c(n, a)


def _jacobi(n: acb, a: acb, b: acb, x: acb) -> acb:
    if _int_arg(n, "Jacobi polynomial degree") < 0:
        raise Uncertified("Jacobi polynomial degree must be nonnegative")
    return x.jacobi_p(n, a, b)


def _binomial(n: acb, k: acb) -> acb:
    kk = (
        _int_arg(k, "binomial")
        if k.imag.is_zero() and k.real.unique_fmpz() is not None
        else None
    )
    if kk is None:
        raise Uncertified("binomial with a non-integer k")
    if kk < 0:
        return acb(0) if n.real.unique_fmpz() is None else _raise("binomial(n, k<0)")
    out = acb(1)
    for j in range(kk):
        out = out * (n - j) / (j + 1)
    return out


def _raise(msg):
    raise Uncertified(msg)


def _minmax(vals, pick):
    xs = [_real(v, "Min/Max") for v in vals]
    best = xs[0]
    for x in xs[1:]:
        best = pick(best, x)
    return acb(best)


def _tribonacci():
    s33 = arb(33).sqrt()
    return (1 + (19 + 3 * s33).root(3) + (19 - 3 * s33).root(3)) / 3


def _golden():
    return (1 + arb(5).sqrt()) / 2


CONSTANTS = {
    "Pi": lambda: acb(arb.pi()),
    "Exp1": lambda: acb(arb.const_e()),
    "EulerGamma": lambda: acb(arb.const_euler()),
    "Catalan": lambda: acb(arb.const_catalan()),
    "GoldenRatio": lambda: acb(_golden()),
    "TribonacciConstant": lambda: acb(_tribonacci()),
    "ImaginaryUnit": lambda: acb(0, 1),
}

NONHOLOMORPHIC = {
    "Abs", "re", "im", "conjugate", "arg", "sign", "floor", "ceiling", "frac",
    "Heaviside", "Max", "Min", "Piecewise", "DiracDelta",
}  # fmt: skip


def _fn1(name):
    return lambda a: getattr(a, name)()


# One-argument functions: SymPy name -> acb function, with SymPy's definition.
F1 = {
    "exp": _fn1("exp"),
    "sin": _fn1("sin"),
    "cos": _fn1("cos"),
    "tan": _fn1("tan"),
    "cot": _fn1("cot"),
    "sec": _fn1("sec"),
    "csc": _fn1("csc"),
    "sinh": _fn1("sinh"),
    "cosh": _fn1("cosh"),
    "tanh": _fn1("tanh"),
    "coth": _fn1("coth"),
    "sech": _fn1("sech"),
    "csch": _fn1("csch"),
    "asin": _fn1("asin"),
    "acos": _fn1("acos"),
    "atan": _fn1("atan"),
    "asinh": _fn1("asinh"),
    "acosh": _fn1("acosh"),
    "atanh": _fn1("atanh"),
    # SymPy defines these reciprocals so (their _eval_rewrite_as_* forms).
    "acot": lambda a: (1 / _no_zero(a, "acot")).atan(),
    "asec": lambda a: (1 / _no_zero(a, "asec")).acos(),
    "acsc": lambda a: (1 / _no_zero(a, "acsc")).asin(),
    "acoth": lambda a: (1 / _no_zero(a, "acoth")).atanh(),
    "asech": lambda a: (1 / _no_zero(a, "asech")).acosh(),
    "acsch": lambda a: (1 / _no_zero(a, "acsch")).asinh(),
    "sinc": _fn1("sinc"),
    "gamma": _fn1("gamma"),
    "loggamma": _fn1("lgamma"),
    "digamma": _fn1("digamma"),
    "factorial": lambda a: (a + 1).gamma(),
    "erf": _fn1("erf"),
    "erfc": _fn1("erfc"),
    "erfi": _fn1("erfi"),
    "Ei": _fn1("ei"),
    "Si": _fn1("si"),
    "Ci": _fn1("ci"),
    "Shi": _fn1("shi"),
    "Chi": _fn1("chi"),
    "li": _fn1("li"),
    "Li": lambda a: a.li(offset=True),
    "fresnels": _fn1("fresnel_s"),
    "fresnelc": _fn1("fresnel_c"),
    "airyai": _fn1("airy_ai"),
    "airybi": _fn1("airy_bi"),
    "airyaiprime": lambda a: a.airy_ai(derivative=1),
    "airybiprime": lambda a: a.airy_bi(derivative=1),
    "dirichlet_eta": _fn1("dirichlet_eta"),
    "elliptic_k": _fn1("elliptic_k"),
    "re": lambda a: acb(a.real),
    "im": lambda a: acb(a.imag),
    "conjugate": _fn1("conjugate"),
    "Abs": lambda a: acb(abs(a)),
    "sign": _sign,
    "arg": lambda a: acb(_no_zero(a, "arg").arg()),
    "floor": lambda a: _floorlike(a, lambda r: r.floor()),
    "ceiling": lambda a: _floorlike(a, lambda r: r.ceil()),
    "frac": lambda a: _floorlike(a, lambda r: r - r.floor()),
    "harmonic": lambda a: (a + 1).digamma() + arb.const_euler(),
    "cbrt": None,  # Pow in SymPy; never reached
}

# Several-argument functions: SymPy name -> f(*acb args).
FN = {
    "polygamma": lambda n, z: z.polygamma(n),
    "zeta": lambda s, a=None: s.zeta() if a is None else s.zeta(a),
    "besselj": lambda nu, z: z.bessel_j(nu),
    "bessely": lambda nu, z: z.bessel_y(nu),
    "besseli": lambda nu, z: z.bessel_i(nu),
    "besselk": lambda nu, z: z.bessel_k(nu),
    "LambertW": lambda z, k=None: z.lambertw(
        0 if k is None else _int_arg(k, "LambertW")
    ),
    "expint": lambda nu, z: z.expint(nu),
    "uppergamma": lambda s, z: z.gamma_upper(s),
    "lowergamma": lambda s, z: z.gamma_lower(s),
    "beta": lambda a, b=None: (
        a.gamma()
        * (b if b is not None else a).gamma()
        / (a + (b if b is not None else a)).gamma()
    ),
    "polylog": lambda s, z: z.polylog(s),
    "lerchphi": lambda z, s, a: acb.lerch_phi(z, s, a),
    "elliptic_e": lambda a, m=None: (
        a.elliptic_e() if m is None else acb.elliptic_e_inc(a, m)
    ),
    "elliptic_f": lambda phi, m: acb.elliptic_f(phi, m),
    "elliptic_pi": lambda n, a, m=None: (
        acb.elliptic_pi(n, a) if m is None else acb.elliptic_pi_inc(n, a, m)
    ),
    "legendre": _legendre,
    "assoc_legendre": None,  # sign conventions differ; uncertified
    "chebyshevt": _chebyshevt,
    "chebyshevu": _chebyshevu,
    "hermite": _hermite,
    "laguerre": _laguerre,
    "assoc_laguerre": _assoc_laguerre,
    "jacobi": _jacobi,
    "gegenbauer": _gegenbauer,
    "RisingFactorial": lambda x, k: (x + k).gamma() / _no_zero(x.gamma(), "1/gamma"),
    "FallingFactorial": lambda x, k: (
        (x + 1).gamma() / _no_zero((x - k + 1).gamma(), "1/gamma")
    ),
    "binomial": _binomial,
    "atan2": None,  # handled below (real arguments)
}


class Evaluator:
    """Evaluate SymPy expressions as ``acb`` balls at the current precision."""

    def __init__(self, env: dict, analytic: bool = False):
        import sympy

        self.S = sympy
        self.env = env  # Symbol -> acb
        self.analytic = analytic
        self.memo: dict = {}

    def __call__(self, e) -> acb:
        try:
            return self.memo[e]
        except (KeyError, TypeError):
            pass
        v = self._ev(e)
        if not isinstance(v, acb):
            v = acb(v)
        _finite(v)
        with contextlib.suppress(TypeError):
            self.memo[e] = v
        return v

    def _ev(self, e):
        S = self.S
        name = type(e).__name__
        if isinstance(e, bool) or name in ("BooleanTrue", "BooleanFalse"):
            raise Uncertified("Boolean value")
        if isinstance(e, int):
            return acb(e)
        if e.is_Symbol or name == "Dummy":
            if e in self.env:
                return self.env[e]
            raise Uncertified(f"no value for symbol {e}")
        if e.is_Integer:
            return acb(int(e))
        if e.is_Rational:
            return acb(_q(e))
        if e.is_Float:
            return acb(_float(e))
        if name in CONSTANTS:
            return CONSTANTS[name]()
        if name in ("Infinity", "NegativeInfinity", "ComplexInfinity", "NaN"):
            raise Uncertified(f"{name} in the expression")
        if self.analytic and name in NONHOLOMORPHIC:
            return acb("nan")
        if e.is_Add:
            out = acb(0)
            for a in e.args:
                out += self(a)
            return out
        if e.is_Mul:
            if not e.is_commutative:
                raise Uncertified("noncommutative product")
            out = acb(1)
            for a in e.args:
                out *= self(a)
            return out
        if e.is_Pow:
            b, x = e.args
            if b is S.E:
                return self(x).exp()
            return _rpow(self(b), x, self, self.analytic)
        if name == "appellf1":
            return self._appellf1(e)
        if name == "hyper":
            ap, bq, z = e.args
            if len(ap) == 2 and len(bq) == 1:
                a, b, c = ap[0], ap[1], bq[0]
                # Certified symbolic integer relations must survive conversion
                # to inexact balls; otherwise continuation across z=1 may fail.
                return self(z).hypgeom_2f1(
                    self(a),
                    self(b),
                    self(c),
                    ab=(a - b).expand().is_integer is True,
                    ac=(a - c).expand().is_integer is True,
                    bc=(b - c).expand().is_integer is True,
                    abc=(a + b - c).expand().is_integer is True,
                )
            raise Uncertified("unsupported hypergeometric parameter counts")
        if name == "exp":
            return self(e.args[0]).exp()
        if name == "log":
            v = self(e.args[0])
            if v.contains(0):
                raise Uncertified("log at a possible zero")
            out = v.log(analytic=self.analytic)
            if len(e.args) == 2:
                out = out / _no_zero(
                    self(e.args[1]).log(analytic=self.analytic), "log base"
                )
            return out
        if name == "Piecewise":
            for expr, cond in e.args:
                if self.truth(cond):
                    return self(expr)
            raise Uncertified("Piecewise undefined here")
        if name == "Heaviside":
            return _heaviside(e.args, self, S)
        if name == "DiracDelta":
            v = self(e.args[0])
            if not v.contains(0):
                return acb(0)
            raise Uncertified("DiracDelta at a possible zero")
        if name in ("Max", "Min"):
            vals = [self(a) for a in e.args]
            return _minmax(vals, arb.max if name == "Max" else arb.min)
        if name == "atan2":
            y, x = (_real(self(a), "atan2") for a in e.args)
            if x.contains(0) and y.contains(0):
                raise Uncertified("atan2 at a possible origin")
            return acb(arb.atan2(y, x))
        if name == "sqrt":  # not a SymPy class, but cheap insurance
            return self(e.args[0]).sqrt(analytic=self.analytic)
        if name in ("Integral",):
            return self._integral(e)
        if name in ("Sum", "Product"):
            return self._sum(e, name == "Product")
        if name in ("KroneckerDelta",):
            a, b = (self(t) for t in e.args)
            if a.is_exact() and b.is_exact():
                return acb(1 if a == b else 0)
            raise Uncertified("KroneckerDelta of inexact values")
        if name in F1 and F1[name] is not None and len(e.args) == 1:
            return F1[name](self(e.args[0]))
        if name in FN and FN[name] is not None:
            return FN[name](*[self(a) for a in e.args])
        raise Uncertified(f"unsupported: {name}")

    def truth(self, c) -> bool:
        """The certified truth value of condition ``c``."""
        name = type(c).__name__
        if c is True or name == "BooleanTrue":
            return True
        if c is False or name == "BooleanFalse":
            return False
        ops = {
            "StrictLessThan": "<",
            "LessThan": "<=",
            "StrictGreaterThan": ">",
            "GreaterThan": ">=",
        }
        if name in ops:
            a, b = (_real(self(t), "a comparison") for t in c.args)
            return _truth_real(a, b, ops[name])
        if name in ("Equality", "Unequality"):
            d = self(c.args[0]) - self(c.args[1])
            if not d.contains(0):
                eq = False
            elif d.is_exact() and d.is_zero():
                eq = True
            else:
                raise Uncertified("can't decide an equality")
            return eq if name == "Equality" else not eq
        if name == "And":
            return all(self.truth(a) for a in c.args)
        if name == "Or":
            vals = []
            for a in c.args:
                try:
                    if self.truth(a):
                        return True
                    vals.append(False)
                except Uncertified:
                    vals.append(None)
            if None in vals:
                raise Uncertified("can't decide an Or")
            return False
        if name == "Not":
            return not self.truth(c.args[0])
        if name == "Xor":
            return sum(self.truth(a) for a in c.args) % 2 == 1
        raise Uncertified(f"unsupported condition: {name}")

    def _bounds(self, lim):
        if len(lim) != 3:
            raise Uncertified("indefinite Integral/Sum")
        return lim[0], self(lim[1]), self(lim[2])

    def _sum(self, e, product):
        if len(e.limits) != 1:
            raise Uncertified("multiple Sum/Product limits")
        k, lo, hi = self._bounds(e.limits[0])
        a, b = _int_arg(lo, "Sum bound"), _int_arg(hi, "Sum bound")
        if b - a > 5000:
            raise Uncertified("Sum/Product too long to add up")
        out = acb(1 if product else 0)
        for j in range(a, b + 1):
            sub = Evaluator({**self.env, k: acb(j)}, self.analytic)
            v = sub(e.function)
            out = out * v if product else out + v
        if b < a and not product:
            raise Uncertified("empty or reversed Sum (SymPy's Karr convention)")
        return out

    def _appellf1(self, e):
        """Certified Euler integral for c=a+1 and positive a with integer 2*a.

        DLMF 16.15.1, with t=s**2, removes the endpoint singularity:
        F1 = 2*a * integral(s**(2*a-1) / ((1-x*s*s)**b1 *
                                             (1-y*s*s)**b2), s=0..1).
        No continuation across parameter cuts is guessed. This supports
        incompatible Appell series charts using a genuinely independent
        enclosure, not a floating-point series or a residual-based choice.
        """
        a, b1, b2, c, x, y = e.args
        if (c - a).expand() != 1:
            raise Uncertified("unsupported appellf1 Euler parameters")
        if not (a.is_Rational and a > 0 and (2 * a).is_Integer):
            return self._appellf1_split(a, b1, b2, x, y)
        degree = int(2 * a) - 1
        if degree > 64:
            raise Uncertified("unsupported appellf1 Euler degree budget")
        xx, yy = self(x), self(y)
        for z in (xx, yy):
            if z.imag.contains(0) and not z.real < 1:
                raise Uncertified("appellf1 Euler parameter may meet [1,infinity)")

        power_x, power_y = -b1, -b2

        def integrand(s, analytic):
            try:
                return (
                    s**degree
                    * _rpow(1 - xx * s * s, power_x, self, analytic)
                    * _rpow(1 - yy * s * s, power_y, self, analytic)
                )
            except Uncertified:
                return acb("nan")

        value = acb.integral(integrand, 0, 1, eval_limit=6000, depth_limit=20)
        return _finite(self(2 * a) * value)

    def _appellf1_split(self, a, b1, b2, x, y):
        """Continue the Euler primitive from a certified small-disk anchor.

        r**a*F1(a;b1,b2;a+1;r*x,r*y) +
        a*integral(t**(a-1)*(1-x*t)**(-b1)*(1-y*t)**(-b2), t=r..1).
        The nonzero dyadic endpoint also permits complex/negative a. The
        identity extends meromorphically from Re(a)>0; parameter poles and
        parameter cuts remain uncertified. Selection uses geometry only.
        """
        aa, bb1, bb2, xx, yy = (self(v) for v in (a, b1, b2, x, y))
        for z in (xx, yy):
            if z.imag.contains(0) and not z.real < 1:
                raise Uncertified("appellf1 Euler parameter may meet [1,infinity)")
        if all(z.abs_upper() < arb(1) / 8 for z in (xx, yy)):
            return self._appellf1_disk(aa, bb1, bb2, xx, yy)
        r = arb(1)
        for _ in range(16):
            r /= 2
            if all((r * z).abs_upper() < arb(1) / 8 for z in (xx, yy)):
                break
        else:
            raise Uncertified("unsupported appellf1 anchor budget")
        anchor = self._appellf1_disk(aa, bb1, bb2, r * xx, r * yy)
        # These symbolic exponents are fixed for the entire quadrature.
        power_t, power_x, power_y = a - 1, -b1, -b2

        def integrand(t, analytic):
            try:
                return (
                    _rpow(t, power_t, self, analytic)
                    * _rpow(1 - xx * t, power_x, self, analytic)
                    * _rpow(1 - yy * t, power_y, self, analytic)
                )
            except Uncertified:
                return acb("nan")

        integral = acb.integral(integrand, r, 1, eval_limit=6000, depth_limit=20)
        return _finite(_rpow(acb(r), a, self, self.analytic) * anchor + aa * integral)

    @staticmethod
    def _appellf1_disk(a, b1, b2, x, y):
        """Cauchy-bounded series, not a floating-point truncation.

        For f(t)=(1-x*t)**(-b1)*(1-y*t)**(-b2)=sum(C_n*t**n),
        |C_n| <= M/2**n on |t|=2. The omitted tail of
        sum(a*C_n/(a+n)) is <= M*|a|/(N-|a|)*2**(1-N).
        The first-order differential equation for f gives an O(N) coefficient
        recurrence. All bounds and recurrence arithmetic use Arb balls.
        """
        ax, ay, aa = x.abs_upper(), y.abs_upper(), a.abs_upper()
        ab1, ab2 = b1.abs_upper(), b2.abs_upper()
        if not (
            ax < arb(1) / 8 and ay < arb(1) / 8 and aa < 64 and ab1 < 64 and ab2 < 64
        ):
            raise Uncertified("unsupported appellf1 disk budget")
        nterms = max(ctx.prec + 32, 96)
        bound = (1 - 2 * ax) ** (-ab1) * (1 - 2 * ay) ** (-ab2)
        tail = bound * aa / (nterms - aa) * arb(2) ** (1 - nterms)
        previous, current, total = acb(0), acb(1), acb(1)
        for n in range(1, nterms):
            coefficient = (
                ((n - 1) * (x + y) + b1 * x + b2 * y) * current
                - x * y * (n - 2 + b1 + b2) * previous
            ) / n
            if (a + n).contains(0):
                raise Uncertified("appellf1 parameter ball meets a pole")
            total += a * coefficient / (a + n)
            previous, current = current, coefficient
        error = arb(0, tail.upper())
        return _finite(total + acb(error, error))

    def _integral(self, e):
        if len(e.limits) != 1:
            raise Uncertified("multiple Integral limits")
        x, a, b = self._bounds(e.limits[0])
        f = e.function
        env = self.env

        def integrand(z, analytic):
            try:
                return Evaluator({**env, x: z}, analytic)(f)
            except Uncertified:
                return acb("nan")

        v = acb.integral(integrand, a, b)
        return _finite(v)


PERMANENT = (
    "no value for symbol", "unsupported", "in the expression", "noncommutative",
    "Boolean value", "of a non-real value", "non-finite Float", "symbolic",
)  # fmt: skip


def _permanent(exc) -> bool:
    """Whether more precision can't help (a structural reason)."""
    return any(m in str(exc) for m in PERMANENT)


def evaluate(expr, point: dict, bits: int, analytic=False) -> acb:
    """``expr`` at ``point`` ({Symbol: Value}) with ``bits`` working precision."""
    with precision(bits):
        env = {s: v.ball() for s, v in point.items()}
        return Evaluator(env, analytic)(expr)


def enclose(expr, point: dict, rel_bits: int = 100, precs=PRECS) -> acb:
    """A ball for ``expr`` at ``point``, escalating the precision until its
    relative accuracy reaches ``rel_bits`` (or its radius 2^-rel_bits for a
    value near zero); ``Uncertified`` past the cap."""
    last = None
    for bits in precs:
        try:
            v = evaluate(expr, point, bits)
        except Uncertified as exc:
            last = exc
            if _permanent(exc):
                break
            continue
        if v.rel_accuracy_bits() >= rel_bits or v.rad() < arb(2) ** -rel_bits:
            return v
        last = Uncertified(f"ball too wide at {bits} bits: {v.str(5)}")
    raise last or Uncertified("no evaluation")


def compare(a, b, point: dict, rel: arb | None = None, precs=PRECS) -> str:
    """``"equal"`` when |a - b| <= tol * max(1, |a|, |b|) is certified at
    ``point``, ``"different"`` when a - b certifiably exceeds it (just
    nonzero, for exact expressions: ``rel`` None), else ``Uncertified``.
    The default tolerance is 10^-DIGITS. ``a`` and ``b`` are expressions or
    functions ``f(evaluator) -> acb`` (for matrices and bound variables)."""
    tol = rel if rel is not None else arb(10) ** -DIGITS
    last = None
    for bits in precs:
        try:
            with precision(bits):
                env = {s: v.ball() for s, v in point.items()}
                ev = Evaluator(env)
                A = a(ev) if callable(a) else ev(a)
                B = b(ev) if callable(b) else ev(b)
                A, B = _finite(acb(A)), _finite(acb(B))
                d = A - B
                lower = arb(1).max(A.abs_lower()).max(B.abs_lower())
                upper = arb(1).max(A.abs_upper()).max(B.abs_upper())
                if d.abs_upper() <= tol * lower:
                    return "equal"
                if rel is None and not d.contains(0):
                    return "different"
                if rel is not None and d.abs_lower() > tol * upper:
                    return "different"
                last = Uncertified(f"undecided at {bits} bits: {d.str(5)}")
        except Uncertified as exc:
            last = exc
            if _permanent(exc):
                break
    raise last or Uncertified("no evaluation")


def float_tolerance(*exprs) -> arb | None:
    """The relative tolerance the Floats in ``exprs`` allow (10 ulps of the
    lowest-precision Float, plus a margin for the arithmetic around it), or
    None when there are no Floats (exact comparison)."""
    bits = None
    for e in exprs:
        for f in e.atoms(*_float_types()):
            p = f._prec
            bits = p if bits is None else min(bits, p)
    if bits is None:
        return None
    return arb(2) ** (12 - bits)


def _float_types():
    import sympy

    return (sympy.Float,)


__all__ = [
    "DIGITS", "PRECS", "Uncertified", "Value", "as_sympy", "compare",
    "domain", "enclose", "evaluate", "flint", "float_tolerance",
    "neighbourhood", "parse", "points", "precision", "sample",
]  # fmt: skip
