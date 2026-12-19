# /// script
# requires-python = ">=3.12"
# dependencies = ["python-flint>=0.7"]
# ///
"""Black-box Arb check; run with `just ball-oracle` (needs python-flint).

No Arb/FLINT source is read. Exact dyadic input and output cross the Rust
bridge; containment/overlap is checked on exact Fraction endpoints, not on
re-imported rounded Arb radii. Rust rational properties provide a separate
containment proof for basic arithmetic and roots.
"""

import argparse
import os
import random
import subprocess
from fractions import Fraction
from pathlib import Path


def dyadic(coefficient, exponent):
    if exponent >= 0:
        return Fraction(coefficient << exponent)
    return Fraction(coefficient, 1 << -exponent)


def exact(arb_value):
    coefficient, exponent = arb_value.man_exp()
    return dyadic(int(coefficient), int(exponent))


def main():
    # Deliberately fail, rather than skip, if the explicit oracle is unavailable.
    from flint import arb, ctx

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--samples", type=int, default=1000)
    parser.add_argument("--seed", type=int, default=20261128)
    parser.add_argument(
        "--trees",
        action="store_true",
        help="check adaptive symbolic expression evaluation",
    )
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("--samples must be positive")
    if args.trees:
        from ball_tree_oracle import run

        run(args.samples, args.seed)
        return
    root = Path(__file__).resolve().parents[1]
    target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target"))
    if not target.is_absolute():
        target = root / target
    binary = (
        target
        / "debug"
        / "examples"
        / ("oracle_bridge.exe" if os.name == "nt" else "oracle_bridge")
    )
    rng = random.Random(args.seed)
    cases = []
    # Deterministic adversarial cases: zeros, near-zero denominators, low
    # precision, negative/odd exponents, exact roots, cancellation and ties.
    for bits in (1, 2, 3, 24, 53, 100, 256, 1024):
        for op in ("add", "sub", "mul", "div", "sqrt", "neg", "lt", "le", "eq"):
            for a, b in (
                ((0, 0, 0, 0), (1, 0, 0, 0)),
                ((9, -3, 0, -3), (-3, 1, 0, 1)),
                ((3, -10, 3, -10), (5, -1000, 4, -1000)),
                ((257, 1000, 1, 1000), (257, 1000, 1, 1000)),
            ):
                cases.append((op, bits, *a, *b))
    for _ in range(args.samples):
        op = rng.choice(("add", "sub", "mul", "div", "sqrt", "neg", "lt", "le", "eq"))
        bits = rng.choice((1, 2, 3, 24, 53, 100, 256, 1024))
        m, n = rng.randint(-1000, 1000), rng.randint(-1000, 1000)
        r, s = (
            (0, 0)
            if rng.randrange(3) == 0
            else (rng.randrange(200), rng.randrange(200))
        )
        e, f = rng.randint(-2000, 2000), rng.randint(-2000, 2000)
        if op == "sqrt":
            m = abs(m) + r
        if op == "div":
            n = (abs(n) + s + 1) * rng.choice((-1, 1))
        cases.append((op, bits, m, e, r, e, n, f, s, f))
    # Elementary functions: independent deterministic points, uncertain inputs,
    # cancellation near one, wide intervals, large phases and tiny arguments.
    elementary = ("exp", "log", "sin", "cos", "atan", "pi")
    for bits in (1, 3, 53, 128, 256):
        for op in elementary:
            for m, e, r, re in (
                (0, 0, 0, 0),
                (1, 0, 0, 0),
                (-1, 0, 0, 0),
                (1, -200, 0, 0),
                (257, -8, 0, 0),
                (255, -8, 0, 0),
                (3, -1, 1, -5),
                (3, -1, 1, -3),  # includes the interior sine maximum pi/2
                (3, 0, 1, -2),  # includes the interior cosine minimum pi
                (0, 0, 4, 0),
            ):
                cases.append((op, bits, m, e, r, re, 0, 0, 0, 0))
    for _ in range(max(100, args.samples // 3)):
        op = rng.choice(elementary)
        bits = rng.choice((3, 24, 53, 128))
        m, e = rng.randint(-100, 100), rng.randint(-20, -3)
        r = rng.choice((0, 0, 1, 3))
        if op == "log":
            m = abs(m) + r + 1
        cases.append((op, bits, m, e, r, e, 0, 0, 0, 0))
    for op in ("sin", "cos", "atan", "log"):
        for exponent in (-500, 500):
            cases.append((op, 128, 5, exponent, 0, 0, 0, 0, 0, 0))
    # Near-one cancellation requires substantially more working precision.
    for op in ("log", "sin", "cos", "atan"):
        for offset in (-1, 1):
            cases.append((op, 128, (1 << 300) + offset, -300, 0, 0, 0, 0, 0, 0))
    # Both sides of direct-Taylor / period-reduction and reciprocal boundaries.
    for op in elementary:
        for sign in (-1, 1):
            cases.append((op, 128, (4 << 40) + sign, -40, 0, 0, 0, 0, 0, 0))
    # Rejected-domain checks must agree with Arb's nonfinite real result.
    for op in ("div", "sqrt"):
        cases.append((op, 100, 0, 0, 1, 0, 0, 0, 1, 0))

    payload = "".join(" ".join(map(str, case)) + "\n" for case in cases)
    process = subprocess.run(
        [str(binary)],
        input=payload,
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    )
    lines = process.stdout.splitlines()
    assert len(lines) == len(cases), (len(lines), len(cases), process.stderr)
    contained = overlapped = comparisons = domains = points = uncertain = 0
    with ctx.workprec(4096):
        for index, (case, output) in enumerate(zip(cases, lines, strict=True)):
            op, bits, m, e, r, re, n, f, s, se = case
            a, b = arb((m, e), (r, re)), arb((n, f), (s, se))
            al, au = dyadic(m, e) - dyadic(r, re), dyadic(m, e) + dyadic(r, re)
            bl, bu = dyadic(n, f) - dyadic(s, se), dyadic(n, f) + dyadic(s, se)
            # Check that even the oracle input has not been widened on import.
            assert exact(a.lower()) == al and exact(a.upper()) == au
            assert exact(b.lower()) == bl and exact(b.upper()) == bu
            label = (index, case, output)
            if op in ("lt", "le", "eq"):
                if op == "lt":
                    expected = "True" if au < bl else "False" if al >= bu else "Unknown"
                elif op == "le":
                    expected = "True" if au <= bl else "False" if al > bu else "Unknown"
                else:
                    expected = (
                        "True"
                        if al == au == bl == bu
                        else "False"
                        if au < bl or bu < al
                        else "Unknown"
                    )
                assert output == expected, (label, expected)
                comparisons += 1
                continue
            match op:
                case "add":
                    result = a + b
                case "sub":
                    result = a - b
                case "mul":
                    result = a * b
                case "div":
                    result = a / b
                case "sqrt":
                    result = a.sqrt()
                case "neg":
                    result = -a
                case "exp":
                    result = a.exp()
                case "log":
                    result = a.log()
                case "sin":
                    result = a.sin()
                case "cos":
                    result = a.cos()
                case "atan":
                    result = a.atan()
                case "pi":
                    result = arb.pi()
                case _:
                    raise AssertionError(op)
            invalid = (
                op == "div"
                and bl <= 0 <= bu
                or op == "sqrt"
                and al < 0
                or op == "log"
                and al <= 0
            )
            if invalid:
                expected = (
                    "ERR:DivisionByZero"
                    if op == "div"
                    else "ERR:NonPositiveLogarithm"
                    if op == "log"
                    else "ERR:NegativeSquareRoot"
                )
                assert output == expected and not result.is_finite(), label
                domains += 1
                continue
            assert not output.startswith("ERR:") and result.is_finite(), label
            lc, le, uc, ue = map(int, output.split())
            lo, hi = dyadic(lc, le), dyadic(uc, ue)
            arb_lo, arb_hi = exact(result.lower()), exact(result.upper())
            assert lo <= hi, label
            if lo <= arb_lo and arb_hi <= hi:
                contained += 1
            else:
                # Arb uses 30-bit radii: its enclosure may be wider than ours
                # even with a high-precision midpoint. Overlap, not equality,
                # is the meaningful independent-oracle assertion in that case.
                assert lo <= arb_hi and arb_lo <= hi, (label, result)
                overlapped += 1
            if op in elementary:
                if r == 0:
                    scale = max(Fraction(1), abs(arb_lo), abs(arb_hi))
                    assert hi - lo <= dyadic(16, -bits) * scale, ("accuracy", label)
                if op != "pi":
                    # Check endpoints and interiors individually as well as the
                    # whole oracle enclosure. This catches lost input width.
                    for j in range(5):
                        value = al + (au - al) * Fraction(j, 4)
                        point = arb(
                            (value.numerator, -(value.denominator.bit_length() - 1))
                        )
                        sampled = getattr(point, op)()
                        assert (
                            lo <= exact(sampled.upper())
                            and exact(sampled.lower()) <= hi
                        ), ("sample", j, label)
            if r == s == 0:
                points += 1
            else:
                uncertain += 1
    print(
        f"Arb oracle: {len(cases)} cases; {contained} contained, {overlapped} overlap-only; "
        f"{comparisons} comparisons, {domains} domain errors; "
        f"{points} point and {uncertain} uncertain arithmetic inputs; seed={args.seed}"
    )


if __name__ == "__main__":
    main()
