"""Conservative branch proofs and reproducible, non-proving numerical filters.

The backend is injected: integration and verification use bela, not SymPy.
No downloaded strings are evaluated by Python.
"""

import hashlib
import random

import mpmath as mp

DIGITS = 30
POINTS_PER_KIND = 3
ATTEMPTS = 90
TOLERANCE = "1e-20"
MISMATCH = "1e-12"


def kind(expr):
    return getattr(getattr(expr, "func", None), "__name__", "")


def truth(expr):
    return str(expr) == "True"


def equalities(condition):
    if kind(condition) == "Equality":
        return [condition]
    if kind(condition) == "And":
        return [eq for arg in condition.args for eq in equalities(arg)]
    return []


def unique_polynomial_root(delta, symbol, s):
    """Certify a unique root by an exact power factorization, not solve alone."""
    try:
        derivative = delta
        for degree in range(1, 5):
            derivative = s.diff(derivative, symbol)
            if symbol in derivative.free_symbols:
                continue
            if derivative == 0 or derivative.free_symbols:
                return None
            coefficient = derivative / s.factorial(degree)
            roots = s.solve(delta, symbol)
            if len(roots) != 1 or symbol in roots[0].free_symbols:
                return None
            root = roots[0]
            if (
                s.simplify(delta - coefficient * (symbol - root) ** degree) == 0
            ) is True:
                return root
            return None
    except Exception:  # noqa: BLE001 -- unsupported solving is not a proof
        return None
    return None


def substitutions(condition, x, s):
    """Only entailed substitutions; never select one root of a multi-root equation.

    A symbolic leading coefficient is not assumed nonzero (a*n=0 is NOT n=0).
    Never specialize the differentiation variable to prove a branch identity.
    """
    mapping = {}
    equations = equalities(condition)
    for _ in range(len(equations) + 1):
        changed = False
        for eq in equations:
            lhs, rhs = (v.subs(mapping) for v in eq.args)
            symbols = sorted((lhs - rhs).free_symbols - {x}, key=str)
            for symbol in symbols:
                value = None
                if lhs == symbol and symbol not in rhs.free_symbols:
                    value = rhs
                elif rhs == symbol and symbol not in lhs.free_symbols:
                    value = lhs
                else:
                    delta = lhs - rhs
                    coefficient = s.simplify(s.diff(delta, symbol))
                    if not coefficient.free_symbols and coefficient != 0:
                        constant = s.simplify(delta - coefficient * symbol)
                        if symbol not in constant.free_symbols:
                            value = -constant / coefficient
                if value is None:
                    value = unique_polynomial_root(lhs - rhs, symbol, s)
                if value is not None and not ({symbol, x} & value.free_symbols):
                    mapping[symbol] = value
                    mapping = {k: v.subs(mapping) for k, v in mapping.items()}
                    changed = True
                    break
        if not changed:
            break
    return mapping


def branches(result, s):
    folded = result
    if kind(result) != "Piecewise" and result.has(s.Piecewise):
        folded = s.piecewise_fold(result)
    if kind(folded) != "Piecewise":
        return [(folded, s.true)]
    previous = []
    output = []
    for expression, condition in folded.args:
        # Piecewise is FIRST-match. In particular, the default after Ne(n,-1)
        # is Eq(n,-1), not an unconditional generic branch.
        effective = s.And(condition, *(s.Not(c) for c in previous))
        output.append((expression, effective))
        previous.append(condition)
    # Missing defaults mean the function is not defined on the uncovered set.
    if not truth(folded.args[-1][1]):
        output.append((s.nan, s.And(*(s.Not(c) for c in previous))))
    return output


def number(expr, values, s, digits=DIGITS):
    value = expr.evalf(digits, subs=values)
    # Do not convert via Python complex/float: retain the requested precision.
    re, im = value.as_real_imag()
    z = mp.mpc(mp.mpf(str(re.evalf(digits))), mp.mpf(str(im.evalf(digits))))
    if not mp.isfinite(z) or abs(z) > mp.mpf("1e20"):
        raise ValueError("nonfinite or excessively large value")
    return z


def boundary_safe(condition, values, s):
    if kind(condition) in {
        "StrictLessThan",
        "StrictGreaterThan",
        "LessThan",
        "GreaterThan",
        "Unequality",
    }:
        lhs, rhs = condition.args
        try:
            return abs(number(lhs - rhs, values, s)) > mp.mpf("1e-8")
        except (ValueError, TypeError, AttributeError):
            return False
    return (
        all(boundary_safe(arg, values, s) for arg in condition.args)
        if kind(condition) in {"And", "Or", "Not"}
        else True
    )


def numeric_branch(derivative, integrand, condition, mapping, x, s, seed):
    rng = random.Random(int.from_bytes(hashlib.sha256(seed.encode()).digest(), "big"))
    symbols = sorted(
        (
            derivative.free_symbols
            | integrand.free_symbols
            | condition.free_symbols
            | {x}
        )
        - set(mapping),
        key=str,
    )
    checks, rejected = [], 0
    with mp.workdps(DIGITS + 25):
        for mode in ("real", "complex"):
            accepted = 0
            for _ in range(ATTEMPTS):
                if accepted == POINTS_PER_KIND:
                    break
                values = {}
                for symbol in symbols:
                    real = s.Rational(rng.choice([i for i in range(-35, 36) if i]), 11)
                    imag = s.Rational(rng.choice([i for i in range(-25, 26) if i]), 13)
                    values[symbol] = real + s.I * imag if mode == "complex" else real
                # Derived parameters can be complex even in the real-x group.
                for symbol, value in mapping.items():
                    values[symbol] = value.subs(values)
                try:
                    if not truth(
                        s.simplify(condition.subs(values))
                    ) or not boundary_safe(condition, values, s):
                        rejected += 1
                        continue
                    for expr in (derivative, integrand):
                        denominator = expr.as_numer_denom()[1]
                        if abs(number(denominator, values, s)) < mp.mpf("1e-10"):
                            raise ValueError("near a detected denominator zero")
                    lhs, rhs = (
                        number(derivative, values, s),
                        number(integrand, values, s),
                    )
                    error = abs(lhs - rhs) / max(mp.mpf(1), abs(lhs), abs(rhs))
                    # Confirm a mismatch at higher precision before flagging it.
                    check = {
                        "kind": mode,
                        "values": {str(k): str(v) for k, v in values.items()},
                        "derivative": str(lhs),
                        "integrand": str(rhs),
                        "relative_error": str(error),
                    }
                    if error > mp.mpf(MISMATCH):
                        high_lhs = number(derivative, values, s, DIGITS + 15)
                        high_rhs = number(integrand, values, s, DIGITS + 15)
                        high_error = abs(high_lhs - high_rhs) / max(
                            mp.mpf(1), abs(high_lhs), abs(high_rhs)
                        )
                        if high_error > mp.mpf(MISMATCH):
                            check["confirmed_relative_error"] = str(high_error)
                            return {
                                "status": "inconsistent",
                                "checks": checks + [check],
                                "rejected": rejected,
                            }
                    if error > mp.mpf(TOLERANCE):
                        rejected += 1
                        continue
                    checks.append(check)
                    accepted += 1
                except Exception:  # noqa: BLE001 -- unavailable numeric evaluations are NOT passes
                    rejected += 1
            if accepted < POINTS_PER_KIND:
                return {"status": "unavailable", "checks": checks, "rejected": rejected}
    return {"status": "consistent", "checks": checks, "rejected": rejected}


def verify(result, integrand, x, s, seed="1729", progress=lambda records: None):
    records, pending = [], []
    policy = {
        "seed": seed,
        "digits": DIGITS,
        "points_per_kind": POINTS_PER_KIND,
        "relative_tolerance": TOLERANCE,
        "mismatch_threshold": MISMATCH,
    }
    for index, (expression, condition) in enumerate(branches(result, s)):
        branch = {"index": index, "condition": str(condition)}
        records.append(branch)
        if expression == s.nan:
            # The default branches() appends to a Piecewise without a True
            # branch: the result is undefined there, which is not a claim to
            # check (nan.diff(x) is 0, so every uncovered point would
            # otherwise count as a mismatch).
            branch["symbolic"] = "undefined"
            continue
        if str(s.simplify(condition)) == "False":
            branch["symbolic"] = "unreachable"
            continue
        derivative, f, mapping = None, None, {}
        try:
            mapping = substitutions(condition, x, s)
            branch["substitutions"] = {str(k): str(v) for k, v in mapping.items()}
            # Parameter equalities are applied to BOTH sides before differentiation.
            derivative = s.diff(expression.subs(mapping), x)
            f = integrand.subs(mapping)
            residual = s.simplify(derivative - f)
            # An equality involving x can describe only an isolated point, not a
            # differentiable open branch. Do not claim an antiderivative there.
            point_condition = any(x in eq.free_symbols for eq in equalities(condition))
            proven = (residual == 0) is True and not point_condition
            branch.update(
                symbolic="zero" if proven else "unknown", residual=str(residual)[:2000]
            )
        except Exception as exc:  # noqa: BLE001
            branch.update(symbolic="error", error=f"{type(exc).__name__}: {exc}"[:500])
        # A simplifier failure must not suppress a still-usable numeric test.
        if derivative is not None and f is not None:
            pending.append((branch, derivative, f, condition, mapping))
        progress(records)
    if (
        records
        and all(b["symbolic"] in {"zero", "unreachable", "undefined"} for b in records)
        and any(b["symbolic"] == "zero" for b in records)
    ):
        return {
            "status": "solved",
            "verification": "zero",
            "verification_branches": records,
        }
    # Each feasible branch must either have a proof or a complete check set.
    for branch, derivative, f, condition, mapping in pending:
        if branch["symbolic"] == "zero":
            continue
        branch["numeric"] = numeric_branch(
            derivative, f, condition, mapping, x, s, f"{seed}:{branch['index']}"
        )
        progress(records)
        if branch["numeric"]["status"] == "inconsistent":
            return {
                "status": "numerically_inconsistent",
                "verification": "numeric_mismatch",
                "verification_branches": records,
                "numeric_policy": policy,
            }
    consistent = all(
        b["symbolic"] in {"zero", "unreachable", "undefined"}
        or b.get("numeric", {}).get("status") == "consistent"
        for b in records
    )
    return {
        "status": "numerically_consistent" if consistent else "unverifiable",
        "verification": "numeric_only" if consistent else "unknown",
        "verification_branches": records,
        "numeric_policy": policy,
    }
