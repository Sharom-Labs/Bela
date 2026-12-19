# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Exercise the complete checker, including Float serialization and branch errors."""

from collections import Counter

import sympy as s
from cases import Case
from cert import bounds, check, nominal_bits
from flint import ctx


def float_of(x, digits):
    man, exp = map(int, x.mid().man_exp())
    return s.Float(
        (int(man < 0), abs(man), exp, abs(man).bit_length()),
        precision=nominal_bits(digits),
    )


def main():
    counts = Counter()
    for i in range(288):
        digits = (15, 30, 50, 80)[i % 4]
        c = Case("LambertW", "regular", digits, "evalf", i)
        with ctx.workprec(4 * digits + 320):
            w = c.oracle()
            re, im = w.real, w.imag
            xr, xi = float_of(re, digits), float_of(im, digits)
            assert check(c, xr + s.I * xi)[0] == "pass", c
            mutants = {
                "real digit": float_of(re + 5 * bounds(re, digits)[1], digits)
                + s.I * xi,
                "imaginary digit": xr
                + s.I * float_of(im - 5 * bounds(im, digits)[1], digits),
                "missing component": xr,
                "conjugate branch": xr - s.I * xi,
            }
            for name, mutant in mutants.items():
                assert check(c, mutant)[0] == "wrong", (c, name, mutant)
                counts[name] += 1
    print(dict(counts))


if __name__ == "__main__":
    main()
