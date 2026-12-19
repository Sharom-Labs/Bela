"""Check decimal significant-digit claims on exact returned dyadics."""

from flint import arb, ctx, fmpq


def component(part):
    if part.is_Float:
        sign, man, exp, _ = map(int, part._mpf_)
        return arb((-man if sign else man, exp)), int(part._prec)
    if part.is_Rational:
        return arb(fmpq(int(part.p), int(part.q))), None
    raise ValueError("not a numeric component")


def bounds(truth, digits):
    # If the ball crosses a decade, use the tight side for acceptance and
    # the loose side for rejection, so either conclusion remains rigorous.
    l = abs(truth).log() / arb(10).log()
    lo = l.lower().floor().unique_fmpz()
    hi = l.upper().floor().unique_fmpz()
    if lo is None or hi is None:
        return None
    return tuple((arb(10) ** arb(int(d) - digits + 1)) / 2 for d in (lo, hi))


def nominal_bits(digits):
    return max(2, round((digits + 1) * 3.321928094887362) - 1)


def judge(truth, got, bits, digits):
    if truth.is_zero():
        return "pass" if got.is_zero() else "wrong"
    if truth.contains(0):
        return "unresolved"
    if got.is_zero():
        return "wrong"
    tol = bounds(truth, digits)
    if tol is None:
        return "unresolved"
    lo, hi = tol
    if bits is not None:
        bits = max(bits, nominal_bits(digits))
        # One half binary ulp accounts for representing the decimal claim
        # as a binary float. Use the candidate's binade and declared precision.
        man, exp = map(int, got.man_exp())
        ulp = arb((1, exp + abs(man).bit_length() - bits - 1))
        lo, hi = lo + ulp, hi + ulp
    err = abs(truth - got)
    if err > hi:
        return "wrong"
    if err <= lo:
        return "pass"
    return "unresolved"


def check(c, answer):
    if answer.is_number is False or answer.free_symbols:
        return "declined", "symbolic result"
    for extra in (320, 640):
        with ctx.workprec(4 * c.digits + extra):
            truth = c.oracle()
            if not truth.is_finite():
                continue
            try:
                parts = tuple(component(p) for p in answer.as_real_imag())
            except ValueError:
                if answer.is_finite is False and truth.is_finite():
                    return "wrong", "nonfinite answer for a finite ball"
                return "declined", "not a numeric scalar"
            verdict = [
                judge(t, v, bits, c.digits)
                for t, (v, bits) in zip((truth.real, truth.imag), parts)
            ]
            if "wrong" in verdict:
                return "wrong", f"{verdict}: Arb {truth.str(16)}"
            if verdict == ["pass", "pass"]:
                if any(
                    bits is not None and bits < nominal_bits(c.digits)
                    for _, bits in parts
                ):
                    return (
                        "short",
                        f"certified against requested digits but output advertises lower precision: {parts}",
                    )
                return "pass", f"Arb {truth.str(16)}"
    return "unresolved", "no separating or sufficiently narrow enclosure"
