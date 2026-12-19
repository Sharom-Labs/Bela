"""Reviewed verified-bug data: solvers. Pure-moved from the shared ledger."""

import json
from pathlib import Path

# Polynomial-in-x factors can still have nonfinite coefficients. Their formal
# product roots are outside the expression's domain (docs/known-differences-index.md, bug 17).
SOLVE_NONFINITE_CORRECTIONS = {
    ("solve.nonfinite-polynomial", kind): (("ok", wrong), ("ok", "[]"))
    for kind, wrong in (
        ("polynomial", "[Integer(0), zoo]"),
        ("trig", "[Integer(0), zoo]"),
        ("floating-backlog", "[Float('0.0', precision=53), zoo]"),
        # Recorded #30344 master outcome, not a claim of 1.14 equality.
        ("nan-sort-master-square", "[nan, Integer(0)]"),
    )
}

# Neither reciprocal trig function has a zero at a valid finite complex point.
# These literal baselines include the original composed backlog inputs.
RECIPROCAL_TRIG_ZERO_CORRECTIONS = {
    ("solveset.reciprocal-trig-zero", kind): (
        ("ok", "FiniteSet(nan)"),
        ("ok", "EmptySet"),
    )
    for kind in ("csc", "sec", "csc-positive-product", "sec-log-quotient")
}

# Additional approved main-branch corrections, moved without outcome changes.
_minmax_solve_backlog = json.loads(
    (
        Path(__file__).parents[2] / "fuzz/solvers/data/minmax_backlog_adoptions.json"
    ).read_text()
)

_float_secant_solve = json.loads(
    (
        Path(__file__).parents[2] / "fuzz/solvers/data/float_secant_solve.json"
    ).read_text()
)

MINMAX_SOLVE_MASTER_CORRECTIONS = {
    ("solve.minmax-master", row["id"]): (
        tuple(row["sympy"]),
        tuple(row["adopted"]),
    )
    for row in _minmax_solve_backlog["cases"]
}

FLOAT_SECANT_SOLVE_CORRECTIONS = {
    ("solve.float-secant-cancellation", row["id"]): (
        tuple(row["sympy"]),
        tuple(row["reviewed"]),
    )
    for row in _float_secant_solve["cases"]
}

SOLVESET_DOMAIN_CORRECTIONS = {
    ("solveset.nonfinite-domain", "1794715384:174"): (
        (
            "ok",
            "FiniteSet(Add(Mul(Rational(1, 10), zoo, Symbol('y')), Mul(Integer(-1), Rational(1, 10), loggamma(Symbol('y')))))",
        ),
        ("ok", "EmptySet"),
    ),
    ("solveset.nonfinite-domain", "1794716542:15"): (
        ("ok", "FiniteSet(Add(Mul(Integer(-1), Symbol('y')), zoo))"),
        ("ok", "EmptySet"),
    ),
    ("solveset.nonfinite-domain", "1794744816:263"): (
        (
            "ok",
            "FiniteSet(Add(Mul(Symbol('k', integer=True), Pow(Add(Symbol('y'), Mul(Integer(-1), Symbol('z'))), Rational(-1, 2))), Mul(Rational(1, 6), Symbol('p', positive=True), Symbol('z'), Add(Mul(Integer(6), Symbol('y')), Integer(5))), zoo))",
        ),
        ("ok", "EmptySet"),
    ),
    ("solveset.nonfinite-domain", "1794747407:151"): (
        (
            "ok",
            "FiniteSet(Mul(Integer(-1), Float('1.0', precision=53), Pow(Mul(Pow(Symbol('k', integer=True), Integer(-1)), Add(Mul(Float('1.0e-10', precision=53), Symbol('k', integer=True), Symbol('y')), Mul(Float('1.0e-10', precision=53), EulerGamma, Symbol('k', integer=True), asin(Symbol('c', complex=True, finite=True))), zoo)), Rational(1, 2))), Mul(Float('1.0', precision=53), Pow(Mul(Pow(Symbol('k', integer=True), Integer(-1)), Add(Mul(Float('1.0e-10', precision=53), Symbol('k', integer=True), Symbol('y')), Mul(Float('1.0e-10', precision=53), EulerGamma, Symbol('k', integer=True), asin(Symbol('c', complex=True, finite=True))), zoo)), Rational(1, 2))))",
        ),
        ("ok", "EmptySet"),
    ),
    ("solveset.nonfinite-domain", "1794851817:198"): (
        (
            "ok",
            "FiniteSet(Add(Mul(Integer(-1), Pow(Symbol('y'), Symbol('r', real=True))), Mul(Integer(-1), Symbol('z')), Mul(Integer(-1), tan(Symbol('p', positive=True))), zoo))",
        ),
        ("ok", "EmptySet"),
    ),
    ("solveset.nonfinite-domain", "1794882460:208"): (
        ("ok", "FiniteSet(nan)"),
        ("ok", "EmptySet"),
    ),
    ("solveset.nonfinite-domain", "1794884486:280"): (
        (
            "ok",
            "FiniteSet(Mul(Integer(-1), Pow(Add(Symbol('k', integer=True), Integer(-1)), Integer(-1)), Add(Symbol('y'), oo)))",
        ),
        ("ok", "EmptySet"),
    ),
    ("solveset.nonfinite-domain", "shrunk"): (
        ("ok", "FiniteSet(Add(Mul(Integer(-1), Symbol('y')), zoo))"),
        ("ok", "EmptySet"),
    ),
    ("solveset.nonfinite-domain", "minimal"): (
        ("ok", "FiniteSet(Add(Mul(Integer(-1), Symbol('y')), zoo))"),
        ("ok", "EmptySet"),
    ),
}

_checksol_domain = json.loads(
    (
        Path(__file__).parents[2] / "fuzz/solvers/data/parametric_checksol_domain.json"
    ).read_text()
)
CORRECTIONS = {
    ("checksol.parameter-domain", row["id"]): (
        tuple(row["sympy"]),
        tuple(row["reviewed"]),
    )
    for row in _checksol_domain["cases"]
}

_nonfinite_addends = json.loads(
    (
        Path(__file__).parents[2] / "fuzz/solvers/data/solveset_nonfinite_addends.json"
    ).read_text()
)
CORRECTIONS.update(
    {
        ("solveset.nonfinite-addend", row["id"]): (
            tuple(row["sympy"]),
            tuple(row["reviewed"]),
        )
        for row in _nonfinite_addends["cases"]
    }
)
CORRECTIONS.update(
    {
        (
            "solveset.nonfinite-product",
            row["coefficient"],
            row["source"],
            row["operation"],
        ): (tuple(row["old"]), tuple(row["expected"]))
        for row in _nonfinite_addends["compositions"]
    }
)
CORRECTIONS.update(
    {
        ("solveset.nonfinite-inverse", row["source"]): (
            tuple(row["old"]),
            tuple(row["expected"]),
        )
        for row in _nonfinite_addends["inverses"]
    }
)
