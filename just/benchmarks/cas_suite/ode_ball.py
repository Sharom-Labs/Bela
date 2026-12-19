"""Independent Arb/Acb residual enclosures for a closed expression subset."""


def enclosure(terms, s):
    """Return None for unsupported inputs, never approximate them as exact.

    Terms must be substituted but unrounded. A ball missing zero refutes
    equality at the sampled point; a small ball containing zero is evidence
    at that point only, not an identity or a certified root of an implicit curve.
    """
    from flint import acb, arb, ctx

    def evaluate(e):
        if e.is_Rational:
            return acb(int(e.p)) / int(e.q)
        if e == s.I:
            return acb(0, 1)
        if e == s.pi:
            return acb(arb.pi())
        if e == s.E:
            return acb(1).exp()
        if e.is_Add:
            return sum((evaluate(a) for a in e.args), acb(0))
        if e.is_Mul:
            product = acb(1)
            for a in e.args:
                product *= evaluate(a)
            return product
        if e.is_Pow and e.exp.is_Integer:
            return evaluate(e.base) ** int(e.exp)
        if e.is_Pow and e.exp.is_Rational and e.base.is_positive:
            return (evaluate(e.base).log() * evaluate(e.exp)).exp()
        one_arg = {
            s.exp: "exp",
            s.sin: "sin",
            s.cos: "cos",
            s.sinh: "sinh",
            s.cosh: "cosh",
            s.erf: "erf",
        }
        if e.func in one_arg:
            return getattr(evaluate(e.args[0]), one_arg[e.func])()
        if e.func == s.log and e.args[0].is_positive:
            return evaluate(e.args[0]).log()
        if e.func == s.hyper and len(e.ap) == 1 and not e.bq:
            z = evaluate(e.argument)
            if not abs(z).upper() < 1:
                raise ValueError("hypergeometric argument outside unit disk")
            # The disk maps into Re(1-z)>0, so this is the Taylor branch.
            return (-(1 - z).log() * evaluate(e.ap[0])).exp()
        if e.func == s.hyper and len(e.ap) == 2 and len(e.bq) == 1:
            (c,) = e.bq
            if c.is_integer is not False and c.is_positive is not True:
                raise ValueError("unproved hypergeometric denominator parameter")
            z = evaluate(e.argument)
            if not abs(z).upper() < 1:
                raise ValueError("hypergeometric argument outside unit disk")
            a, b = map(evaluate, e.ap)
            return z.hypgeom_2f1(a, b, evaluate(c))
        raise ValueError("unsupported ball expression")

    try:
        with ctx.workprec(192):
            values = [evaluate(e) for e in terms]
            total = sum(values, acb(0))
            if not total.is_finite() or not all(v.is_finite() for v in values):
                return None
            # An upper bound on relative residual using a lower bound on the
            # normalization. No float conversions, and no branch-cut guessing.
            scale = max(arb(1), *(abs(v).lower() for v in values))
            return {
                "ball": str(total),
                "excludes_zero": not total.contains(0),
                "small": bool(abs(total).upper() / scale < arb("1e-25")),
            }
    except (ValueError, TypeError, OverflowError, AttributeError):
        return None
