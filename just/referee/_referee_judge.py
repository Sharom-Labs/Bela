"""Rigorous numeric referee, part 2: judgements and verdicts.

Each judgement checks one side's answer against a mathematical property of
the problem, at random points (``_referee.points``) with certified Arb
evaluation (``_referee.compare``):

- **value** ops (simplify, expand, factor, cancel, together, trigsimp,
  powsimp, radsimp, apart, collect, subs/xreplace of a symbol): the answer
  has the input's value;
- **integrate**: ``diff(F, x) - f`` vanishes (SymPy differentiates the
  answer; the evaluation is Arb's);
- **diff**: the input is an antiderivative of the answer, checked
  independently of any symbolic derivative: Arb's certified integral of the
  answer over a short segment equals the input's increment, where the input
  is certified analytic on the segment;
- **solve/solveset/roots**: each solution makes the equation vanish (roots:
  and the polynomial's lower derivatives, for its multiplicity);
- **nsolve**: interval Newton proves a root within 10^(1-n) of the value;
- **evalf/N**: the value is within 10^(1-n) (relative) of Arb's ball;
- **limit** (at a finite point): the value lies in Arb's enclosure of the
  function over a shrinking one-sided neighbourhood;
- **as_real_imag**, **assumptions** (counterexamples to True/False claims),
  matrix **det/inv/charpoly/eigenvals/transpose_mul/matrix_pow**,
  **poly_div/factor_list/sqf_list**, definite **integrals** and finite
  **sums** (``check_definite``).

A side is ``wrong`` only on a certified counterexample: a point where the
ball for the difference excludes zero, re-checked on a whole neighbourhood
of the point (so a branch cut through an exact rational point can't fake
it). It is ``right`` when every sampled point certifies agreement to
10^-30 relative (to the Floats' precision when the expressions hold Floats)
and none certifies a difference: strong evidence, not a proof of an
identity. Anything else is ``unknown``. Verdicts combine the two sides:

    bela-right   bela right, SymPy wrong or no answer (an exception)
    sympy-right   SymPy right, bela wrong or no answer
    both-wrong    both certifiably wrong
    equivalent    both right (forms differ, values agree)
    bela-wrong   bela wrong, SymPy unknown or no answer
    sympy-wrong   SymPy wrong, bela unknown or no answer
    uncertified   anything else
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from fractions import Fraction

from just.referee._referee import (
    Evaluator,
    Uncertified,
    _finite,
    acb,
    arb,
    compare,
    enclose,
    float_tolerance,
    neighbourhood,
    parse,
    points,
    precision,
)

NPOINTS = 5
LIMIT_DIGITS = 20  # a limit's enclosure shrinks only like the neighbourhood

from just.referee._referee_hook import CHECKABLE, VALUE_OPS

# Table operations (``@name``) that preserve the value of their first argument.
TABLE_VALUE_OPS = {
    "simplify", "expand", "factor", "cancel", "together", "trigsimp",
    "powsimp", "radsimp", "ratsimp", "nsimplify", "sqrtdenest", "signsimp",
    "expand_trig", "expand_mul", "expand_multinomial", "expand_power_exp",
    "expand_func", "combsimp", "gammasimp", "hyperexpand", "fu", "exptrigsimp",
    "trigsimp_groebner", "besselsimp", "powdenest", "collect", "rcollect",
    "horner", "terms_gcd", "factor_terms", "gcd_terms", "apart",
    "apart_undetermined_coeffs", "Expr.expand", "Expr.simplify",
    "Expr.factor", "Expr.cancel", "Expr.together", "Expr.trigsimp",
    "Expr.powsimp", "Expr.radsimp", "Expr.ratsimp", "Expr.nsimplify",
    "Expr.rewrite",
} | {f"TR{i}" for i in range(23)} | {"TR2i", "TR10i", "TR111", "TRmorrie",
    "TRpower", "L", "TR22"}  # fmt: skip

ASSUMPTION_CHECKS = (
    "is_zero", "is_nonzero", "is_positive", "is_negative", "is_nonnegative",
    "is_nonpositive", "is_extended_real", "is_real", "is_imaginary", "is_finite",
    "is_integer", "is_extended_positive", "is_extended_negative",
)  # fmt: skip


class Side:
    def __init__(self, status: str, note: str = "", witness=None):
        self.status, self.note, self.witness = status, note, witness

    def __repr__(self):
        return f"Side({self.status!r}, {self.note!r}, {self.witness!r})"

    def as_dict(self):
        d = {"status": self.status, "note": self.note}
        if self.witness is not None:
            d["witness"] = self.witness
        return d


RIGHT, WRONG, UNKNOWN, ABSENT = "right", "wrong", "unknown", "absent"


def _fmt(point) -> dict:
    return {str(s): str(v) for s, v in point.items()}


def _syms(*exprs):
    out = set()
    for e in exprs:
        if hasattr(e, "free_symbols"):
            out |= e.free_symbols
    return out


def agree_at_points(a, b, syms, *, rel=None, seed=0, n=NPOINTS) -> Side:
    """Compare ``a`` and ``b`` (expressions or ``f(evaluator)`` callables) at
    ``n`` random points of ``syms``; a difference must survive a
    neighbourhood re-check."""
    equal, notes = 0, []
    for p in points(syms, n, seed):
        try:
            res = compare(a, b, p, rel)
        except Uncertified as exc:
            notes.append(str(exc))
            continue
        if res == "equal":
            equal += 1
            continue
        try:
            again = compare(a, b, neighbourhood(p), rel)
        except Uncertified as exc:
            notes.append(f"difference at a point, undecided nearby: {exc}")
            continue
        if again == "different" and rel is not None:
            # Floats: roundoff amplified by cancellation can exceed any
            # tolerance relative to the result, so no wrongness claim.
            notes.append("differs beyond the Floats' tolerance (roundoff not excluded)")
            continue
        if again == "different":
            return Side(WRONG, "certified difference on a neighbourhood", _fmt(p))
        notes.append("difference at a point only")
    if equal >= min(2, n) and equal >= len(notes):
        return Side(RIGHT, f"agrees at {equal}/{n} points")
    return Side(UNKNOWN, "; ".join(dict.fromkeys(notes))[:300] or "no point decided")


def _rel(*exprs):
    return float_tolerance(*[e for e in exprs if hasattr(e, "atoms")])


# ------------------------------------------------------------ judgements


def check_value(answer, truth, *, bind=None, seed=0) -> Side:
    """``answer`` has the value of ``truth`` (``bind``: {symbol: expr}
    substituted into ``truth`` by value, for subs)."""
    if bind:
        ((old, new),) = bind.items()

        def t(ev):
            v = ev(new)
            return Evaluator({**ev.env, old: v})(truth)

        syms = _syms(answer, new) | (_syms(truth) - {old})
        return agree_at_points(answer, t, syms, rel=_rel(answer, truth, new), seed=seed)
    return agree_at_points(
        answer, truth, _syms(answer, truth), rel=_rel(answer, truth), seed=seed
    )


def check_antiderivative(F, f, x, *, seed=0, differentiate=None) -> Side:
    """``diff(F, x) == f`` at random points (SymPy by default).

    A tooling caller may supply an exact symbolic derivative reducer; all
    input guards, points, Arb evaluation and acceptance criteria stay here.
    """
    import sympy

    if _has_unevaluated(F, "Integral"):
        return Side(UNKNOWN, "answer holds an unevaluated Integral")
    if F.has(sympy.nan, sympy.zoo, sympy.oo, -sympy.oo):
        return Side(UNKNOWN, "non-finite answer")
    try:
        dF = (differentiate or sympy.diff)(F, x)
    except Exception as exc:  # noqa: BLE001
        return Side(UNKNOWN, f"can't differentiate: {type(exc).__name__}")
    return agree_at_points(dF, f, _syms(F, f) | {x}, rel=_rel(F, f), seed=seed)


def check_derivative(F, f, x, *, seed=0, h=Fraction(1, 64)) -> Side:
    """``f`` is the derivative of ``F``: Arb's integral of ``f`` along
    [p, p + h] equals F(p + h) - F(p), with F certified analytic on a disc
    covering the segment. Independent of symbolic differentiation."""
    import sympy

    syms = _syms(F, f) | {x}
    equal, notes = 0, []
    for p in points(syms, NPOINTS, seed):
        a = p[x]
        b = type(a)(a.re + h, a.im, real=a.real)
        mid = type(a)(a.re + h / 2, a.im, h / 2 + Fraction(1, 2**30), real=False)
        try:
            res = _segment(F, f, x, p, a, b, mid)
        except Uncertified as exc:
            notes.append(str(exc))
            continue
        if res == "different":
            return Side(
                WRONG,
                "integral of the answer over a segment differs "
                "from the input's increment",
                _fmt(p),
            )
        equal += 1
    if equal >= 2:
        return Side(RIGHT, f"agrees on {equal}/{NPOINTS} segments")
    del sympy
    return Side(UNKNOWN, "; ".join(dict.fromkeys(notes))[:300] or "no segment decided")


def _segment(F, f, x, p, a, b, mid):
    tol = _rel(F, f)
    last = None
    for bits in (64, 128, 256):
        with precision(bits):
            env = {s: v.ball() for s, v in p.items() if s != x}
            # F analytic on a disc around the segment: no branch cut crossed.
            disc = Evaluator({**env, x: mid.ball()}, analytic=True)
            try:
                _finite(disc(F))
            except Uncertified as exc:
                raise Uncertified(f"input not certified analytic on the segment: {exc}")

            def integrand(z, analytic, env=env):
                try:
                    return Evaluator({**env, x: z}, analytic)(f)
                except Uncertified:
                    return acb("nan")

            integral = acb.integral(integrand, a.ball(), b.ball())
            if not integral.is_finite():
                raise Uncertified("answer not integrable on the segment")
            inc = Evaluator({**env, x: b.ball()})(F) - Evaluator({**env, x: a.ball()})(
                F
            )
            d = integral - inc
            scale = arb(1).max(inc.abs_upper()).max(integral.abs_upper())
            t = tol if tol is not None else arb(10) ** -20
            if d.abs_upper() <= t * scale:
                return "equal"
            if not d.contains(0) and (tol is None or d.abs_lower() > tol * scale):
                return "different"
            last = Uncertified(f"segment undecided at {bits} bits")
    raise last


def check_solutions(eq, x, sols, *, seed=0) -> Side:
    """Each solution in ``sols`` makes ``eq`` vanish."""
    if not sols:
        return Side(UNKNOWN, "no solutions to check")
    statuses = []
    for s in sols:
        if isinstance(s, dict):
            if set(s) != {x}:
                return Side(UNKNOWN, "solution dict for other symbols")
            s = s[x]
        side = check_value(sympy_zero(), eq, bind={x: s}, seed=seed)
        if side.status == WRONG:
            side.note = f"solution {s} does not satisfy the equation"
            return side
        statuses.append(side)
    if all(s.status == RIGHT for s in statuses):
        return Side(RIGHT, f"all {len(sols)} solutions satisfy the equation")
    return Side(UNKNOWN, "; ".join(s.note for s in statuses if s.status != RIGHT)[:300])


def sympy_zero():
    import sympy

    return sympy.Integer(0)


def check_roots(poly, x, roots: dict, *, seed=0) -> Side:
    """Each root (with its multiplicity) of a polynomial."""
    import sympy

    if not roots:
        return Side(UNKNOWN, "no roots to check")
    statuses = []
    for r, m in roots.items():
        derivs = [poly]
        for _ in range(int(m) - 1):
            derivs.append(sympy.diff(derivs[-1], x))
        for k, d in enumerate(derivs):
            side = check_value(sympy_zero(), d, bind={x: r}, seed=seed)
            if side.status == WRONG:
                side.note = (
                    f"root {r} is not a root"
                    if k == 0
                    else f"root {r} has multiplicity < {m}"
                )
                return side
            statuses.append(side)
    if all(s.status == RIGHT for s in statuses):
        return Side(RIGHT, f"all {len(roots)} roots check")
    return Side(UNKNOWN, "; ".join(s.note for s in statuses if s.status != RIGHT)[:300])


def check_numeric(expr, value, digits: int) -> Side:
    """``value`` (an evalf result) is within 10^(1-digits) relative of
    ``expr``'s certified value; wrong past 10^(2-digits)."""
    if _syms(expr) or _syms(value):
        return Side(UNKNOWN, "symbolic evalf")
    floats_in = float_tolerance(expr) is not None
    try:
        t = enclose(expr, {}, rel_bits=int(digits * 3.33) + 20)
        v = enclose(value, {}, rel_bits=int(digits * 3.33) + 20)
    except Uncertified as exc:
        return Side(UNKNOWN, str(exc))
    with precision(max(64, int(digits * 3.4) + 40)):
        d = v - t
        if t.contains(0):
            if d.abs_upper() <= arb(10) ** (-digits):
                return Side(RIGHT, "both within 10^-n of zero")
            return Side(UNKNOWN, "can't certify the value is nonzero")
        tol_ok = arb(10) ** (1 - digits) * t.abs_lower()
        tol_bad = arb(10) ** (2 - digits) * t.abs_upper()
        if d.abs_upper() <= tol_ok:
            return Side(RIGHT, f"within 10^{1 - digits} of {t.str(digits + 2)}")
        if d.abs_lower() > tol_bad and floats_in:
            return Side(UNKNOWN, "differs, but the input's Floats allow roundoff")
        if d.abs_lower() > tol_bad:
            return Side(
                WRONG,
                f"value {v.str(digits)} is not {t.str(digits + 2)} to {digits} digits",
                {"truth": t.str(digits + 5)},
            )
        return Side(UNKNOWN, "error between 10^(1-n) and 10^(2-n)")


def check_nsolve(eq, x, value, digits: int) -> Side:
    """Interval Newton on a disc of radius 10^(1-digits)*max(1,|value|)
    around ``value``: N(X) inside X proves a root there (right); |eq| bounded
    away from zero on a 100x wider disc proves none nearby (wrong)."""
    import sympy

    deq = sympy.diff(eq, x)
    with precision(max(64, int(digits * 3.4) + 60)):
        try:
            c = Evaluator({})(value)
            rad = arb(10) ** (1 - digits) * arb(1).max(c.abs_upper())
            X = acb(arb(c.real.mid(), rad), arb(c.imag.mid(), rad))
            cm = acb(c.real.mid(), c.imag.mid())
            fc = Evaluator({x: cm})(eq)
            dX = Evaluator({x: X})(deq)
            if not dX.contains(0):
                N = cm - fc / dX
                if X.contains(N):
                    return Side(RIGHT, f"interval Newton: a root within {rad.str(3)}")
            wide = acb(arb(c.real.mid(), rad * 100), arb(c.imag.mid(), rad * 100))
            fw = Evaluator({x: wide})(eq)
            if not fw.contains(0):
                return Side(
                    WRONG,
                    "no root within 100x the claimed accuracy",
                    {"value": str(value)},
                )
        except Uncertified as exc:
            return Side(UNKNOWN, str(exc))
    return Side(UNKNOWN, "interval Newton undecided")


def check_limit(f, x, point, direction, value) -> Side:
    """``value`` lies in Arb's enclosure of ``f`` over a one-sided (or
    two-sided) neighbourhood of a finite ``point``: every f(t) there is in
    the ball, so the limit, if it exists, is in its closure."""
    import sympy

    if point.free_symbols or not point.is_number or point.is_infinite:
        return Side(UNKNOWN, "limit at infinity or a symbolic point")
    syms = _syms(f, value) - {x}
    if syms:
        return Side(UNKNOWN, "limit with parameters")
    if (
        value.has(sympy.oo, -sympy.oo, sympy.zoo, sympy.nan)
        or isinstance(value, sympy.Basic)
        and value.has(sympy.AccumBounds)
    ):
        return Side(UNKNOWN, "infinite or undefined limit value")
    last = "undecided"
    for k in (16, 40, 80, 120):
        bits = 64 + 2 * k
        with precision(bits):
            try:
                a = Evaluator({})(point)
                h = arb(2) ** -k
                if direction == "+":
                    ball = acb(arb(a.real.mid(), 0) + arb(h / 2, h / 2))
                elif direction == "-":
                    ball = acb(arb(a.real.mid(), 0) - arb(h / 2, h / 2))
                else:
                    ball = acb(arb(a.real.mid(), h), arb(0, h))
                enc = Evaluator({x: ball})(f)
                v = Evaluator({})(value)
            except Uncertified as exc:
                last = str(exc)
                continue
            d = enc - v
            if not d.contains(0):
                return Side(
                    WRONG,
                    f"value outside the enclosure {enc.str(8)} of f near the point",
                    {"enclosure": enc.str(12), "h": f"2^-{k}"},
                )
            if enc.rad() < arb(10) ** -LIMIT_DIGITS * arb(1).max(v.abs_upper()):
                return Side(RIGHT, f"value inside a 10^-{LIMIT_DIGITS} enclosure")
    return Side(UNKNOWN, f"limit enclosure undecided: {last}")


def check_definite(integrand, x, a, b, value) -> Side:
    """``value`` equals the definite integral (Arb's certified ``acb.integral``)."""
    import sympy

    return check_value(value, sympy.Integral(integrand, (x, a, b)))


def check_sum(term, k, a, b, value) -> Side:
    """``value`` equals a finite sum (added up term by term in Arb)."""
    import sympy

    return check_value(value, sympy.Sum(term, (k, a, b)))


def check_assumptions(e, claims: list, names=None, *, seed=0) -> Side:
    """Counterexamples to assumption claims: True must hold, and False fail,
    for every value of the symbols."""
    from just.fuzzing._fuzz_ops import ASSUMPTIONS

    names = names or ASSUMPTIONS
    if not _syms(e) and not e.is_number:
        return Side(UNKNOWN, "not a number")
    checked = 0
    for p in points(_syms(e), NPOINTS, seed):
        try:
            v = enclose(e, p, rel_bits=60)
        except Uncertified:
            continue
        checked += 1
        for name, claim in zip(names, claims):
            if claim is None or name not in ASSUMPTION_CHECKS:
                continue
            truth = _assumption_at(name, v)
            if truth is not None and truth != claim:
                # Re-check on a neighbourhood: no isolated-point accident.
                try:
                    v2 = enclose(e, neighbourhood(p), rel_bits=20)
                except Uncertified:
                    continue
                if _assumption_at(name, v2) == truth:
                    return Side(
                        WRONG,
                        f"{name} is {claim}, but the value at a point is {v.str(10)}",
                        _fmt(p),
                    )
    if checked == 0:
        return Side(UNKNOWN, "no point evaluated")
    return Side(UNKNOWN, f"no counterexample at {checked} points")


def _assumption_at(name, v: acb):
    """The truth of an assumption for one value, when the ball decides it."""
    real = v.imag.is_zero()
    nonreal = not v.imag.contains(0)
    r = v.real
    zero = v.is_exact() and v.is_zero()
    nonzero = not v.contains(0)
    if name == "is_zero":
        return True if zero else (False if nonzero else None)
    if name == "is_nonzero":  # SymPy: a real number other than zero
        if zero or nonreal:
            return False
        return True if real and nonzero else None
    pos = {"is_positive", "is_extended_positive"}
    neg = {"is_negative", "is_extended_negative"}
    if name in pos | neg | {"is_nonnegative", "is_nonpositive"}:
        if nonreal:
            return False
        if not real:
            return None
        if name in pos:
            return True if r > 0 else (False if r <= 0 else None)
        if name in neg:
            return True if r < 0 else (False if r >= 0 else None)
        if name == "is_nonnegative":
            return True if r >= 0 else (False if r < 0 else None)
        return True if r <= 0 else (False if r > 0 else None)
    if name in ("is_real", "is_extended_real"):
        return True if real else (False if nonreal else None)
    if name == "is_finite":
        return True
    if name == "is_integer":
        if nonreal:
            return False
        if real and r.unique_fmpz() is None and not r.contains_integer():
            return False
        return None
    if name == "is_imaginary":
        return False if not v.real.contains(0) else None
    return None


def check_matrix(op, M, answer, arg=None, *, seed=0) -> Side:
    """Matrix answers checked through flint's ``acb_mat`` at random points."""
    from flint import acb_mat

    n = M.rows

    def mat(ev, A):
        return acb_mat([[ev(A[i, j]) for j in range(A.cols)] for i in range(A.rows)])

    syms = _syms(M, answer) if hasattr(answer, "free_symbols") else _syms(M)
    if op == "det":
        return agree_at_points(
            answer, lambda ev: mat(ev, M).det(), syms, rel=_rel(M, answer), seed=seed
        )
    if op == "charpoly":
        import sympy

        lam = sympy.Symbol("lamda")

        def truth(ev):
            m = mat(ev, M)
            lv = ev.env[lam]
            eye = acb_mat([[lv if i == j else 0 for j in range(n)] for i in range(n)])
            return (eye - m).det()

        return agree_at_points(
            answer, truth, syms | {lam}, rel=_rel(M, answer), seed=seed
        )
    if op in ("inv", "transpose_mul", "matrix_pow"):
        if not hasattr(answer, "rows") or answer.shape != (
            (M.cols, M.cols) if op == "transpose_mul" else M.shape
        ):
            return Side(UNKNOWN, "answer is not a matrix of the right shape")
        sides = []
        for i in range(answer.rows):
            for j in range(answer.cols):

                def truth(ev, i=i, j=j):
                    m = mat(ev, M)
                    if op == "inv":
                        return m.inv()[i, j]
                    if op == "transpose_mul":
                        return (m.transpose() * m)[i, j]
                    return (
                        (m ** int(arg))[i, j]
                        if int(arg) >= 0
                        else (m.inv() ** -int(arg))[i, j]
                    )

                s = agree_at_points(
                    answer[i, j], truth, syms, rel=_rel(M, answer), seed=seed, n=3
                )
                if s.status == WRONG:
                    s.note = f"entry ({i}, {j}): {s.note}"
                    return s
                sides.append(s)
        if all(s.status == RIGHT for s in sides):
            return Side(RIGHT, "every entry agrees")
        return Side(UNKNOWN, "some entries undecided")
    if op == "eigenvals":
        if not isinstance(answer, dict):
            return Side(UNKNOWN, "eigenvals answer not a dict")
        sides = []
        for lamv in answer:

            def truth(ev, lamv=lamv):
                m = mat(ev, M)
                lv = ev(lamv)
                eye = acb_mat(
                    [[lv if i == j else 0 for j in range(n)] for i in range(n)]
                )
                return (m - eye).det()

            s = agree_at_points(
                sympy_zero(),
                truth,
                syms | _syms(lamv),
                rel=_rel(M, lamv),
                seed=seed,
                n=3,
            )
            if s.status == WRONG:
                s.note = f"{lamv} is not an eigenvalue"
                return s
            sides.append(s)
        if sum(int(m) for m in answer.values()) != n:
            return Side(UNKNOWN, "multiplicities don't add up to the size")
        if all(s.status == RIGHT for s in sides):
            return Side(RIGHT, "every eigenvalue checks")
        return Side(UNKNOWN, "some eigenvalues undecided")
    return Side(UNKNOWN, f"no matrix check for {op}")


def _has_unevaluated(e, name):
    return (
        any(type(a).__name__ == name for a in e.atoms(*_basic()))
        if hasattr(e, "atoms")
        else False
    )


def _basic():
    import sympy

    return (sympy.Integral, sympy.Derivative, sympy.Limit)


# ------------------------------------------------------------ fuzzer cases


class Problem:
    """The checkable property of one fuzz case, built with SymPy."""

    def __init__(self, op, check, syms=()):
        self.op, self.check = op, check

    def judge(self, answer) -> Side:
        try:
            return self.check(answer)
        except Uncertified as exc:
            return Side(UNKNOWN, str(exc))
        except (RecursionError, MemoryError) as exc:
            return Side(UNKNOWN, type(exc).__name__)


def problem(case: dict) -> Problem | None:
    """The property a fuzz case's answers must have, or None."""
    import sympy as S

    kind, op, arg = case["kind"], case["op"], case.get("arg")
    if kind in ("table", "table-c"):
        return _table_problem(case) if kind == "table" else None
    if op not in CHECKABLE:
        return None
    from just.fuzzing._fuzz_gen import SYMBOLS, build

    e = build(case["desc"], S)
    x = S.Symbol("x")

    def sym(name):
        return S.Symbol(name, **SYMBOLS[name])

    if isinstance(e, S.Poly):
        if op == "roots":
            gen = e.gens[0]
            pe = e.as_expr()
            return Problem(op, lambda a: check_roots(pe, gen, a))
        pe = e.as_expr()
        if op == "factor_list":
            return Problem(op, lambda a: check_value(_product(a), pe))
        if op == "sqf_list":
            return Problem(op, lambda a: check_value(_product(a), pe))
        if op == "poly_div":
            g = build(arg, S)
            g = g.as_expr() if isinstance(g, S.Poly) else g
            return Problem(
                op, lambda a: check_value(_as_expr(a[0]) * g + _as_expr(a[1]), pe)
            )
        return None
    if isinstance(e, S.MatrixBase):
        if op in ("det", "inv", "charpoly", "eigenvals", "transpose_mul", "matrix_pow"):
            return Problem(op, lambda a: check_matrix(op, e, a, arg))
        return None
    if not isinstance(e, S.Expr):
        return None
    if op in VALUE_OPS:
        if op in ("subs", "xreplace"):
            old, new = build(arg[0], S), build(arg[1], S)
            if not old.is_Symbol:
                return None
            return Problem(op, lambda a: check_value(a, e, bind={old: new}))
        return Problem(op, lambda a: check_value(a, e))
    if op == "integrate":
        return Problem(op, lambda a: check_antiderivative(a, e, x))
    if op == "diff":
        v = sym(arg)
        return Problem(op, lambda a: _derivative_either(e, a, v))
    if op == "solve":
        return Problem(op, lambda a: check_solutions(e, x, list(a)))
    if op == "solveset":

        def ss(a):
            if type(a).__name__ != "FiniteSet":
                return Side(UNKNOWN, f"solveset answer is a {type(a).__name__}")
            return check_solutions(e, x, list(a.args))

        return Problem(op, ss)
    if op in ("evalf", "N"):
        return Problem(op, lambda a: check_numeric(e, a, int(arg)))
    if op == "limit":
        point = {"0": S.Integer(0), "1": S.Integer(1), "oo": S.oo, "-oo": -S.oo}[arg[0]]
        d = arg[1] if arg[0] in "01" else "+"
        return Problem(op, lambda a: check_limit(e, x, point, d, a))
    if op == "as_real_imag":
        return Problem(op, lambda a: _re_im(e, a))
    if op in ("series", "nseries"):
        return Problem(
            op, lambda a: Side(UNKNOWN, "series: compared between sides only")
        )
    if op == "assumptions":
        return Problem(op, lambda a: check_assumptions(e, list(a)))
    return None


def _derivative_either(F, f, x):
    side = check_derivative(F, f, x)
    if side.status == UNKNOWN and "analytic" in side.note:
        # Non-holomorphic input: fall back to SymPy's derivative of F.
        s2 = check_antiderivative(F, f, x)
        s2.note = f"via SymPy's diff of the input: {s2.note}"
        return s2
    return side


def _re_im(e, a):
    if not isinstance(a, (tuple, list)) or len(a) != 2:
        return Side(UNKNOWN, "not a pair")
    re_t = lambda ev: acb(ev(e).real)
    im_t = lambda ev: acb(ev(e).imag)
    syms = _syms(e, *a)
    s1 = agree_at_points(a[0], re_t, syms, rel=_rel(e, *a))
    if s1.status == WRONG:
        s1.note = "real part: " + s1.note
        return s1
    s2 = agree_at_points(a[1], im_t, syms, rel=_rel(e, *a))
    if s2.status == WRONG:
        s2.note = "imaginary part: " + s2.note
        return s2
    if s1.status == RIGHT and s2.status == RIGHT:
        return Side(RIGHT, "both parts agree")
    return Side(UNKNOWN, f"{s1.note}; {s2.note}")


def _as_expr(p):
    return p.as_expr() if hasattr(p, "as_expr") else p


def _product(fl):
    coeff, factors = fl
    out = _as_expr(coeff)
    for f, k in factors:
        out = out * _as_expr(f) ** int(k)
    return out


def _table_problem(case) -> Problem | None:
    import sympy as S

    import just.capi.gen_capi_native_tests as g
    from just.fuzzing import _fuzz_table as t

    op, args, kwargs = t.decode_case(case["desc"])
    name = op.rsplit(".", 1)[-1] if op.startswith("Expr.") else op
    try:
        sargs = [g.sympy_arg(S, a) for a in args]
    except Exception:  # noqa: BLE001 - a fixture that doesn't build
        return None
    if not sargs or not isinstance(sargs[0], S.Expr):
        return None
    if op in TABLE_VALUE_OPS and not kwargs:
        e = sargs[0]
        if op == "Expr.rewrite":
            return Problem(op, lambda a: check_value(a, e))
        return Problem(op, lambda a: check_value(a, e))
    if name == "integrate" and len(sargs) == 2:
        f, v = sargs
        if isinstance(v, S.Symbol):
            return Problem(op, lambda a: check_antiderivative(a, f, v))
        if isinstance(v, tuple) and len(v) == 3:
            return Problem(op, lambda a: check_definite(f, *v, a))
    if name == "diff" and len(sargs) == 2 and isinstance(sargs[1], S.Symbol):
        F, v = sargs
        return Problem(op, lambda a: _derivative_either(F, a, v))
    if name == "solve" and len(sargs) == 2 and isinstance(sargs[1], S.Symbol):
        e, v = sargs
        return Problem(op, lambda a: check_solutions(e, v, list(a)))
    return None


def same_value(a, b, *, seed=0) -> Side:
    """Two answers (closed forms) with the same value: RIGHT means equal at
    the points, WRONG certifiably different."""
    return check_value(a, b, seed=seed)


VERDICTS = (
    "bela-right", "sympy-right", "both-wrong", "equivalent", "bela-wrong",
    "sympy-wrong", "uncertified",
)  # fmt: skip


def combine(sympy_side: Side, bela_side: Side) -> str:
    s, r = sympy_side.status, bela_side.status
    if s == RIGHT and r == RIGHT:
        return "equivalent"
    if r == RIGHT and s in (WRONG, ABSENT):
        return "bela-right"
    if s == RIGHT and r in (WRONG, ABSENT):
        return "sympy-right"
    if s == WRONG and r == WRONG:
        return "both-wrong"
    if r == WRONG:
        return "bela-wrong"
    if s == WRONG:
        return "sympy-wrong"
    return "uncertified"


def _answer(out):
    if not isinstance(out, list) or not out or out[0] != "ok":
        return None
    return parse(out[1])


def judge(case: dict, sympy_out, bela_out) -> dict:
    """The referee's verdict on one fuzz case's two outcomes."""
    try:
        prob = problem(case)
    except Exception as exc:  # noqa: BLE001 - an input SymPy can't build
        return {"verdict": "uncertified", "reason": f"input: {type(exc).__name__}"}
    if prob is None:
        return {"verdict": "uncertified", "reason": "no checkable property"}
    sides = {}
    answers = {}
    for side, out in (("sympy", sympy_out), ("sympy_bela", bela_out)):
        try:
            answers[side] = _answer(out)
        except Exception as exc:  # noqa: BLE001
            sides[side] = Side(UNKNOWN, f"can't parse the answer: {type(exc).__name__}")
            continue
        if answers[side] is None:
            # An exception is no answer; a timeout or crash says nothing.
            status = ABSENT if out and out[0] == "err" else UNKNOWN
            sides[side] = Side(status, " ".join(map(str, out))[:80])
    same = sympy_out == bela_out
    for side in ("sympy", "sympy_bela"):
        if side in sides:
            continue
        if same and side == "sympy_bela" and "sympy" in sides:
            sides["sympy_bela"] = sides["sympy"]
            continue
        sides[side] = prob.judge(answers[side])
    if (
        case.get("op") in ("series", "nseries")
        and "sympy" in answers
        and "sympy_bela" in answers
        and answers["sympy"] is not None
        and answers["sympy_bela"] is not None
    ):
        eq = same_value(answers["sympy"].removeO(), answers["sympy_bela"].removeO())
        if eq.status == RIGHT:
            sides = {k: Side(RIGHT, "series parts agree") for k in sides}
    verdict = combine(sides["sympy"], sides["sympy_bela"])
    return {
        "verdict": verdict,
        "sympy": sides["sympy"].as_dict(),
        "sympy_bela": sides["sympy_bela"].as_dict(),
    }
