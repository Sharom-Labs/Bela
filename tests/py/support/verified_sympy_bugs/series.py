"""Reviewed verified-bug data: series. Outcomes preserved from main."""

import json
from pathlib import Path

# Additional approved main-branch corrections, moved without outcome changes.
_piecewise_mod_series = json.loads(
    (
        Path(__file__).parents[2] / "fuzz/series/data/piecewise_mod_series.json"
    ).read_text()
)

ATAN_MASTER_CORRECTIONS = {
    ("atan.master-28361", "1794729785:233"): (
        (
            "ok",
            "\"Add(Mul(Integer(-1), Symbol('y')), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi)))\"",
        ),
        ("ok", "\"Add(Mul(Integer(-1), Symbol('y')), atan(zoo))\""),
    ),
    ("atan.master-28361", "1794738766:242"): (
        ("ok", "Mul(zoo, Symbol('z'))"),
        ("ok", "Mul(zoo, Symbol('z'), atan(zoo))"),
    ),
    ("atan.master-28361", "1794789046:94"): (
        (
            "ok",
            "Mul(Add(Mul(Integer(-1), Pow(Integer(10), Symbol('y')), sin(Integer(1))), Mul(Integer(2), Symbol('r', real=True), sin(Integer(1))), Mul(Integer(-1), Symbol('z'), sin(Integer(1))), Mul(Add(Symbol('m', integer=True, nonnegative=True), Integer(-10)), sin(Integer(1)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Float('11.858414', precision=20), sin(Integer(1))), Mul(Integer(-1), I)), Pow(sin(Integer(1)), Integer(-1)))",
        ),
        (
            "ok",
            "Mul(Add(Mul(Integer(-1), Pow(Integer(10), Symbol('y')), sin(Integer(1))), Mul(Integer(2), Symbol('r', real=True), sin(Integer(1))), Mul(Integer(-1), Symbol('z'), sin(Integer(1))), Mul(Add(Symbol('m', integer=True, nonnegative=True), Integer(-10)), sin(Integer(1)), atan(zoo)), Mul(Float('11.858414', precision=20), sin(Integer(1))), Mul(Integer(-1), I)), Pow(sin(Integer(1)), Integer(-1)))",
        ),
    ),
    ("atan.master-28361", "1794798852:123"): (
        (
            "ok",
            "MutableDenseMatrix([[Mul(Integer(2), Pow(Symbol('p', positive=True), Integer(2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1))), Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1))), Mul(Integer(-1), Integer(2), Pow(Symbol('z'), Rational(1, 2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)))], [Mul(Pow(Symbol('p', positive=True), Integer(2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(2), Pow(Symbol('p', positive=True), Integer(2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1))), Mul(Pow(Symbol('z'), Rational(1, 2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi)))], [Mul(Symbol('o', odd=True), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(-1), Integer(2), Symbol('o', odd=True), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1))), Mul(Integer(4), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)))]])",
        ),
        (
            "ok",
            "MutableDenseMatrix([[Mul(Integer(2), Pow(Symbol('p', positive=True), Integer(2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), atan(zoo)), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1))), Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), atan(zoo)), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1))), Mul(Integer(-1), Integer(2), Pow(Symbol('z'), Rational(1, 2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), atan(zoo)), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)))], [Mul(Integer(-1), Pow(Symbol('p', positive=True), Integer(2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), atan(zoo)), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)), atan(zoo)), Mul(Integer(2), Pow(Symbol('p', positive=True), Integer(2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), atan(zoo)), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1))), Mul(Pow(Symbol('z'), Rational(1, 2)), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), atan(zoo)), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)), atan(zoo))], [Mul(Symbol('o', odd=True), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), atan(zoo)), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)), atan(zoo)), Mul(Integer(-1), Integer(2), Symbol('o', odd=True), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), atan(zoo)), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1))), Mul(Integer(4), Pow(Add(Mul(Symbol('o', odd=True), Pow(Symbol('z'), Rational(1, 2)), atan(zoo)), Mul(Integer(4), Pow(Symbol('p', positive=True), Integer(2)))), Integer(-1)))]])",
        ),
    ),
    ("atan.master-28361", "1794805575:169"): (
        (
            "ok",
            "Mul(exp(Add(Mul(Integer(-1), Symbol('x')), Mul(Integer(-1), Pow(Symbol('y'), Integer(2))))), AccumulationBounds(exp(Mul(Integer(-1), Rational(1, 2), pi)), exp(Mul(Rational(1, 2), pi))))",
        ),
        (
            "ok",
            "exp(Add(Mul(Integer(-1), Symbol('x')), Mul(Integer(-1), Pow(Symbol('y'), Integer(2))), atan(zoo)))",
        ),
    ),
    ("atan.master-28361", "1794839357:112"): (
        (
            "ok",
            "[None, None, None, None, None, None, True, True, False, True, True, False, None, None, None, None, None, None, None, None, None, True, False, True, None, None]",
        ),
        (
            "ok",
            "[None, None, None, None, None, None, None, None, None, None, None, None, None, None, None, None, None, None, None, None, None, True, False, True, None, None]",
        ),
    ),
    ("atan.master-28361", "1794850148:170"): (
        (
            "ok",
            "AccumulationBounds(Add(Rational(1, 2), Mul(Integer(-1), Rational(1, 2), pi)), Add(Rational(1, 2), Mul(Rational(1, 2), pi)))",
        ),
        ("ok", "Add(atan(zoo), Rational(1, 2))"),
    ),
    ("atan.master-28361", "1794851598:157"): (
        ("ok", "[False, False, True]"),
        ("ok", "[True, True, False]"),
    ),
    ("atan.master-28361", "shrunk"): (
        (
            "ok",
            "'AccumulationBounds(Mul(Integer(-1), Rational(1, 2), pi), Mul(Rational(1, 2), pi))'",
        ),
        ("ok", "'atan(zoo)'"),
    ),
}

PIECEWISE_PUNCTURED_CORRECTIONS = {
    # Ordered earlier conditions are not False merely because unresolved.
    # Domain-valid raw/minimum certificates: piecewise_ordered_limit_selfcheck.json.
    # The corrected tuple is a conservative refusal, NOT a computed limit.
    **{
        ("limit.piecewise-ordered", label): (
            ("ok", "Symbol('z')"),
            ("err", "NotImplementedError"),
        )
        for label in ("original", "minimum")
    },
    **{
        ("series.piecewise-ordered", label): (
            ("ok", "Order(Integer(0), Tuple(Symbol('x'), Integer(0)))"),
            ("err", "NotImplementedError"),
        )
        for label in ("original", "minimum")
    },
    ("limit.piecewise-punctured", "parameter-only-infinite"): (
        ("ok", "Integer(0)"),
        ("err", "NotImplementedError"),
    ),
    **{
        ("limit.piecewise-punctured-cos", parameter): (
            ("ok", "Integer(1)"),
            ("ok", "cos(Integer(1))"),
        )
        for parameter in ("positive", "negative", "general", "numeric")
    },
    ("series.piecewise-punctured", "parameter-only-mod-series"): (
        tuple(_piecewise_mod_series["sympy"]),
        tuple(_piecewise_mod_series["reviewed"]),
    ),
    ("series.piecewise-punctured", "zero-base-power"): (
        (
            "ok",
            "Add(cos(harmonic(E)), Order(Pow(Symbol('x'), Integer(6)), Tuple(Symbol('x'), Integer(0))))",
        ),
        ("err", "NotImplementedError"),
    ),
    ("limit.piecewise-punctured", "linear-hole"): (
        ("ok", "Integer(0)"),
        ("ok", "Integer(1)"),
    ),
    **{
        ("limit.piecewise-punctured", label): (
            ("ok", "tan(Pow(Integer(0), Symbol('o', odd=True)))"),
            ("err", "NotImplementedError"),
        )
        for label in ("original", "actual-shrink")
    },
}

FRAC_LIMIT_CORRECTIONS = {
    ("limit.frac-constant", "original"): (
        (
            "ok",
            "Mul(Integer(16), E, Pow(Symbol('k', integer=True), Integer(-1)), Pow(Symbol('r', real=True), Integer(-2)))",
        ),
        (
            "ok",
            "Mul(Integer(16), Pow(Symbol('k', integer=True), Integer(-1)), Pow(Symbol('r', real=True), Integer(-1)), frac(Mul(E, Pow(Symbol('r', real=True), Integer(-1)))))",
        ),
    ),
    ("limit.frac-constant", "shrunk"): (
        (
            "ok",
            "Mul(Symbol('k', integer=True), Pow(Symbol('r', real=True), Integer(-1)))",
        ),
        (
            "ok",
            "Mul(Symbol('k', integer=True), frac(Pow(Symbol('r', real=True), Integer(-1))))",
        ),
    ),
}
