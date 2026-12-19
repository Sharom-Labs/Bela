"""Check the adopted branch corrections with the isolated SymPy + Arb grader.

Pass JSON on stdin, with one record per engine profile/assumption choice:
{"real": false, "answers": ["...", ...]}.
Answers follow INTEGRAL_BRANCH_WITNESSES order. Use --produce in the native
environment, and no flag in the isolated grader.
"""

import importlib.util
import json
import sys
from fractions import Fraction

from just.reference.sympy_adoptions import INTEGRAL_BRANCH_WITNESSES


def verify(answers, real):
    import sympy as sp

    from just.referee._referee import Value, compare, neighbourhood

    assert sp.__version__ == "1.14.0"
    x = sp.Symbol("x", real=True) if real else sp.Symbol("x")

    def parse(text):
        return sp.sympify(text, locals={"x": x})

    def point(z):
        a, b = z.as_real_imag()
        return {
            x: Value(
                Fraction(int(a.p), int(a.q)), Fraction(int(b.p), int(b.q)), real=not b
            )
        }

    for (expr, old, witness), answer in zip(
        INTEGRAL_BRANCH_WITNESSES, answers, strict=True
    ):
        f, F = parse(expr), parse(answer)
        assert not F.has(sp.Integral), (expr, answer)
        pinned = parse(old)
        d = F.diff(x)
        if f.is_Pow:
            assert F.has(sp.Piecewise, sp.hyper)
            # Interior points in every real region, on both sides of each
            # chart switch, including the regular point x=0.
            probes = [
                -2,
                -sp.Rational(9, 10),
                -sp.S.Half,
                0,
                sp.S.Half,
                sp.Rational(9, 10),
                2,
            ]
            assert compare(pinned.diff(x), f, point(sp.Integer(2))) == "different", expr
            for root in (-1, 1) if f.base.has(x**2) else (1,):
                assert compare(d, f, point(sp.Integer(root))) == "equal", (expr, root)
        else:
            probes = [-2, -sp.S.Half, sp.S.Half, 2]
            if f == parse("log(-exp(x))"):
                probes.append(0)
            preserve = real and expr in {"log(-exp(x))", "log(x) + log(x*exp(x))"}
            if preserve:
                assert answer == old, (expr, answer)
            else:
                assert sp.simplify(d - f) == 0, (expr, d)
        for t in probes:
            pt = point(sp.sympify(t))
            assert compare(d, f, pt) == "equal", (expr, t)
            if f.subs(x, t) != 0:
                assert compare(2 * d, f, pt) == "different", (expr, t, "mutation")
        if not real:
            pt = point(parse(witness))
            assert compare(pinned.diff(x), f, pt) == "different", (expr, witness)
            assert compare(pinned.diff(x), f, neighbourhood(pt)) == "different", (
                expr,
                witness,
            )
            assert compare(d, f, pt) == "equal", (expr, witness)
            if f.is_Pow:
                # Exercise both complex inner charts and the negative-x
                # quadratic chart, not just the pinned exterior witness.
                for z in ("1/2-I/7", "1/2+I/7", "-1/2+I/7"):
                    assert compare(d, f, point(parse(z))) == "equal", (expr, z)
        print(f"{'real' if real else 'generic'}: {expr}: pass", flush=True)


def produce():
    import sympy_bela.sympy as s

    records = []
    for real in (False, True):
        x = s.Symbol("x", real=True) if real else s.Symbol("x")
        integrands = [
            s.sympify(text, locals={"x": x}) for text, _, _ in INTEGRAL_BRANCH_WITNESSES
        ]
        answers = [str(s.integrate(f, x)) for f in integrands]
        records.append({"real": real, "answers": answers})
    return records


def main():
    if sys.argv[1:] == ["--produce"]:
        json.dump(produce(), sys.stdout, indent=2)
        return
    if sys.argv[1:]:
        raise SystemExit("expected --produce or JSON on stdin")
    assert importlib.util.find_spec("sympy_bela") is None, "use the isolated grader"
    for item in json.load(sys.stdin):
        verify(item["answers"], item["real"])


if __name__ == "__main__":
    main()
