# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Mutation audit: the correct control must survive each rejected perturbation."""

import json
from collections import Counter

import sympy as S
from cases import Case, controls, generate
from cert import X, Y, check, wire


def main():
    seen = Counter()

    def mut(c, reference, mutant, kind):
        positive = check(c, reference, reference)
        negative = check(c, reference, mutant)
        assert positive["status"] == "exact", (c, positive)
        assert negative["status"] == "wrong", (c, kind, negative)
        seen[kind] += 1

    for c in generate(repeats=8):
        reference = wire(S, c.inputs(S)[2])
        for delta in (S.Rational(1, 2**44), S.I * S.Rational(1, 2**54)):
            mutant = S.Add(reference, delta, evaluate=False)
            mut(
                c,
                reference,
                mutant,
                "imaginary delta" if delta.has(S.I) else "real delta",
            )
    for n in range(2, 12):
        p = S.Rational(1, n)
        case = Case("powsimp", "audit", "", seed=n)
        mut(case, X**p * Y**p, (X * Y) ** p, "unsafe power merge")
        case = Case("expand_power_base", "audit", "", seed=n)
        mut(case, (X * Y) ** p, X**p * Y**p, "unsafe power split")
        case = Case("logcombine", "audit", "", seed=n)
        mut(case, n * (S.log(X) + S.log(Y)), S.log((X * Y) ** n), "unsafe log merge")
        case = Case("expand_log", "audit", "", seed=n)
        mut(case, S.log(X * Y), S.log(X) + S.log(Y), "unsafe log split")
    for c in controls():
        expected = wire(S, c.inputs(S)[2])
        _, wrong = c.produce(S)
        mut(
            c,
            expected,
            wire(S, wrong),
            "introduced pole" if c.op == "radsimp" else "lost signed infinity",
        )
    print(json.dumps(seen, sort_keys=True))


if __name__ == "__main__":
    main()
