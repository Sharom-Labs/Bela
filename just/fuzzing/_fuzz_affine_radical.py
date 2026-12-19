"""Exact derivative checks for primitives with one affine branch cut."""

from fractions import Fraction as Q
from math import isqrt

from just.fuzzing import _fuzz_algebra_checks as alg
from just.fuzzing._fuzz_extended_checks import bad, good, rational
from just.fuzzing._fuzz_interval_proofs import polynomial


def factors(m, term):
    if term.func == m.Mul:
        for arg in term.args:
            yield from factors(m, arg)
    else:
        yield term


def sqrt_rational(value):
    n, d = isqrt(value.numerator), isqrt(value.denominator)
    if n * n != value.numerator or d * d != value.denominator:
        raise ValueError("irrational residual coefficient")
    return Q(n, d)


def derivative_numerator(p, radicand):
    derivative = alg.trim([i * c for i, c in enumerate(p) if i] or [Q(0)])
    return alg.add(alg.mul(derivative, radicand), alg.scale(p, radicand[1] / 2))


def check(m, f, x, got):
    """Compare F' and f after multiplying by the same nonzero sqrt(D)."""
    if (
        type(x) is not m.Symbol
        or not isinstance(f, m.Expr)
        or not isinstance(got, m.Expr)
        or f.free_symbols != {x}
        or not got.free_symbols <= {x}
    ):
        return None
    if any(
        k not in ("real", "commutative") or v is not True
        for k, v in x._assumptions_orig.items()
    ):
        return None
    radical = [
        t
        for t in m.Mul.make_args(f)
        if t.func == m.Pow and t.exp == -m.S.Half and t.has(x)
    ]
    if len(radical) != 1:
        return None
    (radical,) = radical
    try:
        radicand = polynomial(m, radical.base, x)
        if len(radicand) != 2:
            return None
        expected = alg.ONE
        common_scale = Q(1)
        for t in m.Mul.make_args(f):
            if t == radical:
                continue
            if t.func == m.Pow and t.exp == m.S.Half and t.base.is_Rational:
                value = rational(t.base)
                if value <= 0:
                    return None
                common_scale *= value
            else:
                expected = alg.mul(expected, polynomial(m, t, x))
        expected = alg.scale(expected, sqrt_rational(common_scale))

        def numerator(expr, probe):
            real = imag = alg.ZERO
            for term in m.Add.make_args(expr):
                scale, phase, p, seen = Q(1), 0, alg.ONE, False
                for t in factors(m, term):
                    if t == m.I:
                        phase += 1
                    elif t.func == m.Pow and t.exp == m.S.Half:
                        if t.base.is_Rational and rational(t.base) > 0:
                            scale *= rational(t.base)
                            continue
                        base = polynomial(m, t.base, x)
                        if len(base) != 2 or seen:
                            raise ValueError("not a single affine radical")
                        seen = True
                        ratio = base[1] / radicand[1]
                        if base != alg.scale(radicand, ratio):
                            raise ValueError("unrelated affine branch cut")
                        if ratio < 0:
                            if probe is None:
                                raise ValueError("negative scaling has no global phase")
                            phase += 1 if alg.evaluate(radicand, probe) > 0 else 3
                        scale *= abs(ratio)
                    else:
                        p = alg.mul(p, polynomial(m, t, x))
                if not seen and len(p) != 1:
                    raise ValueError("nonconstant term without radical")
                if not seen:
                    continue
                factor = sqrt_rational(scale) * (-1 if phase % 4 >= 2 else 1)
                deriv = alg.scale(derivative_numerator(p, radicand), factor)
                if phase % 2:
                    imag = alg.add(imag, deriv)
                else:
                    real = alg.add(real, deriv)
            return real, imag

        if got.func != m.Piecewise:
            if numerator(got, None) == (expected, alg.ZERO):
                # Positive real rescaling of a principal square root works
                # on the whole complex domain. No inference from samples.
                return good()
            return None
        if len(got.args) != 2 or got.args[1].cond != m.true:
            return None
        branch, cond = got.args[0]
        if not isinstance(cond, m.StrictGreaterThan) or cond.lhs != m.Abs(x):
            return None
        threshold = rational(cond.rhs)
        if threshold < 0:
            return None
        cut = -radicand[0] / radicand[1]
        boundary = min(-threshold, cut)
        probe = boundary - 1
        re, im = numerator(branch, probe)
        delta = alg.add(re, alg.scale(expected, -1))
        # Stay in the first branch and on the same side of the cut. A
        # nonzero polynomial cannot vanish at degree + 1 distinct points.
        for i in range(1, max(len(delta), len(im)) + 1):
            at = boundary - i
            a, b = alg.evaluate(re, at), alg.evaluate(im, at)
            want = alg.evaluate(expected, at)
            if (a, b) != (want, 0):
                return bad(
                    "affine-radical-branch-derivative",
                    at=str(at),
                    expected_scaled=str(want),
                    returned_scaled=(str(a), str(b)),
                )
    except (ValueError, TypeError):
        return None
    return None
