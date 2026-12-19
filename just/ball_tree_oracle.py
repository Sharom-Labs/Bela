# /// script
# requires-python = ">=3.12"
# dependencies = ["python-flint>=0.7"]
# ///
"""Expression-tree black-box Arb checks, called by ball_oracle.py --trees."""

import decimal
import os
import random
import subprocess
from fractions import Fraction
from pathlib import Path


def run(samples, seed):
    from flint import arb, ctx

    rng = random.Random(seed)
    root = Path(__file__).resolve().parents[1]
    target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target"))
    if not target.is_absolute():
        target = root / target
    binary = (
        target
        / "debug"
        / "examples"
        / ("oracle_trees.exe" if os.name == "nt" else "oracle_trees")
    )

    def generate(depth):
        if depth == 0 or rng.randrange(4) == 0:
            return [
                rng.choice(("pi", "E", "q:1:3", "q:2:7", str(rng.randrange(-3, 5))))
            ]
        choice = rng.randrange(9)
        child = generate(depth - 1)
        if choice < 2:
            return child + generate(depth - 1) + ["add" if choice == 0 else "mul"]
        if choice < 5:
            return child + [("sin", "cos", "atan")[choice - 2]]
        if choice == 5:
            return child + ["sin", "exp"]
        if choice == 6:
            return child + ["2", "pow", "1", "add", "log"]
        if choice == 7:
            return child + ["2", "pow", "1", "add", "sqrt"]
        return ["2"] + child + ["sin", "pow"]

    cases = []
    for digits in (1, 2, 10, 30):
        for tokens in (
            ["pi"],
            ["E"],
            ["q:1:3"],
            ["q:5:4"],
            ["q:53:20"],
            ["2", "sqrt"],
            ["2", "pi", "pow"],
            ["-3", "-5", "pow"],
            ["1", "exp", "log"],
            ["pi", "sin"],
            ["pi", "sin", "q:5:4", "add"],
            ["pi", "163", "sqrt", "mul", "exp", "262537412640768744", "sub"],
        ):
            cases.append((digits, 1024, tokens))
    cases += [
        (15, 64, ["pi", "163", "sqrt", "mul", "exp", "262537412640768744", "sub"])
    ]
    for _ in range(samples):
        cases.append((rng.choice((5, 15, 30)), 1024, generate(rng.randrange(1, 4))))

    payload = "".join(
        f"{digits} {cap} {' '.join(tokens)}\n" for digits, cap, tokens in cases
    )
    process = subprocess.run(
        [str(binary)],
        input=payload,
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    )
    lines = process.stdout.splitlines()
    assert len(lines) == len(cases), process.stderr

    def reference(tokens):
        stack = []
        for token in tokens:
            if token == "pi":
                stack.append(arb.pi())
            elif token == "E":
                stack.append(arb(1).exp())
            elif token.startswith("q:"):
                _, n, d = token.split(":")
                stack.append(arb(int(n)) / arb(int(d)))
            elif token in ("add", "sub", "mul", "div", "pow"):
                b, a = stack.pop(), stack.pop()
                if token == "add":
                    stack.append(a + b)
                elif token == "sub":
                    stack.append(a - b)
                elif token == "mul":
                    stack.append(a * b)
                elif token == "div":
                    stack.append(a / b)
                else:
                    stack.append(a**b)
            elif token in ("exp", "log", "sin", "cos", "atan", "sqrt"):
                stack.append(getattr(stack.pop(), token)())
            else:
                stack.append(arb(int(token)))
        assert len(stack) == 1
        return stack[0]

    def fraction(coefficient, exponent):
        return (
            Fraction(coefficient << exponent)
            if exponent >= 0
            else Fraction(coefficient, 1 << -exponent)
        )

    def endpoint(value):
        c, e = value.man_exp()
        return fraction(int(c), int(e))

    def rounded(value, digits):
        # Exact for these finite dyadic endpoints (under 10,000 decimal places).
        x = decimal.Decimal(value.numerator) / decimal.Decimal(value.denominator)
        unit = decimal.Decimal(1).scaleb(x.adjusted() - digits + 1)
        return x.quantize(unit, rounding=decimal.ROUND_HALF_EVEN)

    certified = uncertain = contained = overlapped = adaptive = 0
    with ctx.workprec(4096), decimal.localcontext() as context:
        context.prec = 30000
        for case, line in zip(cases, lines, strict=True):
            digits, cap, tokens = case
            (
                status,
                bits,
                attempts,
                sign,
                significand,
                exponent,
                lc,
                le,
                uc,
                ue,
                reason,
            ) = line.split("|")
            label = (case, line)
            assert int(bits) <= cap, label
            adaptive += int(attempts) > 1
            ref = reference(tokens)
            assert ref.is_finite(), label
            ref_lo, ref_hi = endpoint(ref.lower()), endpoint(ref.upper())
            if lc != "-":
                lo, hi = fraction(int(lc), int(le)), fraction(int(uc), int(ue))
                assert lo <= hi, label
                if lo <= ref_lo and ref_hi <= hi:
                    contained += 1
                else:
                    assert lo <= ref_hi and ref_lo <= hi, label
                    overlapped += 1
            if status == "certified":
                assert lc != "-" and significand != "-" and reason == "none", label
                wanted = decimal.Decimal(significand).scaleb(int(exponent))
                assert rounded(lo, digits) == wanted == rounded(hi, digits), label
                assert rounded(ref_lo, digits) == wanted == rounded(ref_hi, digits), (
                    label
                )
                assert (sign == "positive" and lo > 0) or (
                    sign == "negative" and hi < 0
                ), label
                certified += 1
            else:
                assert (
                    status == "cannot_certify"
                    and significand == "-"
                    and reason != "none"
                ), label
                uncertain += 1
    assert certified and uncertain and adaptive
    print(
        f"Arb expression trees: {len(cases)}; {certified} certified, {uncertain} cannot certify; "
        f"{contained} contained, {overlapped} overlap-only; {adaptive} adaptive; seed={seed}"
    )
