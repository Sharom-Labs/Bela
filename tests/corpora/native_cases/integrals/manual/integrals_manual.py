"""Reviewed immutable manual-rule snapshots and method shapes."""

from _native_case_types import MIR, E

CASES = [
    ("ConstantRule.eval", [MIR("ConstantRule", E("2"), E("x"))], {}),
    ("ConstantRule.eval", [MIR("ConstantRule", E("2"), E("y"))], {}),
    ("ConstantRule.eval", [MIR("ConstantRule", E("2"), E("x"))], {"unexpected": 1}),
    (
        "ConstantTimesRule.eval",
        [
            MIR(
                "ConstantTimesRule",
                E("6"),
                E("x"),
                E("3"),
                E("2"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "ConstantTimesRule.eval",
        [
            MIR(
                "ConstantTimesRule",
                E("6"),
                E("y"),
                E("3"),
                E("2"),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "ConstantTimesRule.eval",
        [
            MIR(
                "ConstantTimesRule",
                E("6"),
                E("x"),
                E("3"),
                E("2"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "ConstantTimesRule.contains_dont_know",
        [
            MIR(
                "ConstantTimesRule",
                E("6"),
                E("x"),
                E("3"),
                E("2"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "ConstantTimesRule.contains_dont_know",
        [
            MIR(
                "ConstantTimesRule",
                E("6"),
                E("y"),
                E("3"),
                E("2"),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "ConstantTimesRule.contains_dont_know",
        [
            MIR(
                "ConstantTimesRule",
                E("6"),
                E("x"),
                E("3"),
                E("2"),
                MIR("DontKnowRule", E("f(x)"), E("x")),
            )
        ],
        {},
    ),
    (
        "ConstantTimesRule.contains_dont_know",
        [
            MIR(
                "ConstantTimesRule",
                E("6"),
                E("x"),
                E("3"),
                E("2"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    ("PowerRule.eval", [MIR("PowerRule", E("x**2"), E("x"), E("x"), E("2"))], {}),
    ("PowerRule.eval", [MIR("PowerRule", E("y**2"), E("y"), E("y"), E("2"))], {}),
    (
        "PowerRule.eval",
        [MIR("PowerRule", E("x**2"), E("x"), E("x"), E("2"))],
        {"unexpected": 1},
    ),
    ("NestedPowRule.eval", [MIR("NestedPowRule", E("x"), E("x"), E("x"), E("2"))], {}),
    ("NestedPowRule.eval", [MIR("NestedPowRule", E("y"), E("y"), E("y"), E("2"))], {}),
    (
        "NestedPowRule.eval",
        [MIR("NestedPowRule", E("x"), E("x"), E("x"), E("2"))],
        {"unexpected": 1},
    ),
    (
        "AddRule.eval",
        [
            MIR(
                "AddRule",
                E("x+2"),
                E("x"),
                [
                    MIR("ConstantRule", E("2"), E("x")),
                    MIR("PowerRule", E("x**2"), E("x"), E("x"), E("2")),
                ],
            )
        ],
        {},
    ),
    (
        "AddRule.eval",
        [
            MIR(
                "AddRule",
                E("y+2"),
                E("y"),
                [
                    MIR("ConstantRule", E("2"), E("y")),
                    MIR("PowerRule", E("y**2"), E("y"), E("y"), E("2")),
                ],
            )
        ],
        {},
    ),
    (
        "AddRule.eval",
        [
            MIR(
                "AddRule",
                E("x+2"),
                E("x"),
                [
                    MIR("ConstantRule", E("2"), E("x")),
                    MIR("PowerRule", E("x**2"), E("x"), E("x"), E("2")),
                ],
            )
        ],
        {"unexpected": 1},
    ),
    (
        "AddRule.contains_dont_know",
        [
            MIR(
                "AddRule",
                E("x+2"),
                E("x"),
                [
                    MIR("ConstantRule", E("2"), E("x")),
                    MIR("PowerRule", E("x**2"), E("x"), E("x"), E("2")),
                ],
            )
        ],
        {},
    ),
    (
        "AddRule.contains_dont_know",
        [
            MIR(
                "AddRule",
                E("y+2"),
                E("y"),
                [
                    MIR("ConstantRule", E("2"), E("y")),
                    MIR("PowerRule", E("y**2"), E("y"), E("y"), E("2")),
                ],
            )
        ],
        {},
    ),
    (
        "AddRule.contains_dont_know",
        [
            MIR(
                "AddRule",
                E("x+2"),
                E("x"),
                [
                    MIR("DontKnowRule", E("f(x)"), E("x")),
                    MIR("DontKnowRule", E("f(x)"), E("x")),
                ],
            )
        ],
        {},
    ),
    (
        "AddRule.contains_dont_know",
        [
            MIR(
                "AddRule",
                E("x+2"),
                E("x"),
                [
                    MIR("ConstantRule", E("2"), E("x")),
                    MIR("PowerRule", E("x**2"), E("x"), E("x"), E("2")),
                ],
            )
        ],
        {"unexpected": 1},
    ),
    (
        "URule.eval",
        [
            MIR(
                "URule",
                E("x"),
                E("x"),
                E("u"),
                E("x**2"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "URule.eval",
        [
            MIR(
                "URule",
                E("y"),
                E("y"),
                E("u"),
                E("y**2"),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "URule.eval",
        [
            MIR(
                "URule",
                E("x"),
                E("x"),
                E("u"),
                E("x**2"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "URule.contains_dont_know",
        [
            MIR(
                "URule",
                E("x"),
                E("x"),
                E("u"),
                E("x**2"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "URule.contains_dont_know",
        [
            MIR(
                "URule",
                E("y"),
                E("y"),
                E("u"),
                E("y**2"),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "URule.contains_dont_know",
        [
            MIR(
                "URule",
                E("x"),
                E("x"),
                E("u"),
                E("x**2"),
                MIR("DontKnowRule", E("f(x)"), E("x")),
            )
        ],
        {},
    ),
    (
        "URule.contains_dont_know",
        [
            MIR(
                "URule",
                E("x"),
                E("x"),
                E("u"),
                E("x**2"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "PartsRule.eval",
        [
            MIR(
                "PartsRule",
                E("2*x"),
                E("x"),
                E("x"),
                E("2"),
                MIR("ConstantRule", E("2"), E("x")),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "PartsRule.eval",
        [
            MIR(
                "PartsRule",
                E("2*y"),
                E("y"),
                E("y"),
                E("2"),
                MIR("ConstantRule", E("2"), E("y")),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "PartsRule.eval",
        [
            MIR(
                "PartsRule",
                E("2*x"),
                E("x"),
                E("x"),
                E("2"),
                MIR("ConstantRule", E("2"), E("x")),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "PartsRule.contains_dont_know",
        [
            MIR(
                "PartsRule",
                E("2*x"),
                E("x"),
                E("x"),
                E("2"),
                MIR("ConstantRule", E("2"), E("x")),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "PartsRule.contains_dont_know",
        [
            MIR(
                "PartsRule",
                E("2*y"),
                E("y"),
                E("y"),
                E("2"),
                MIR("ConstantRule", E("2"), E("y")),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "PartsRule.contains_dont_know",
        [
            MIR(
                "PartsRule",
                E("2*x"),
                E("x"),
                E("x"),
                E("2"),
                MIR("DontKnowRule", E("f(x)"), E("x")),
                MIR("DontKnowRule", E("f(x)"), E("x")),
            )
        ],
        {},
    ),
    (
        "PartsRule.contains_dont_know",
        [
            MIR(
                "PartsRule",
                E("2*x"),
                E("x"),
                E("x"),
                E("2"),
                MIR("ConstantRule", E("2"), E("x")),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "CyclicPartsRule.eval",
        [
            MIR(
                "CyclicPartsRule",
                E("x"),
                E("x"),
                [
                    MIR(
                        "PartsRule",
                        E("x"),
                        E("x"),
                        E("x"),
                        E("x"),
                        MIR("ConstantRule", E("2"), E("x")),
                        None,
                    )
                ],
                E("-1"),
            )
        ],
        {},
    ),
    (
        "CyclicPartsRule.eval",
        [
            MIR(
                "CyclicPartsRule",
                E("y"),
                E("y"),
                [
                    MIR(
                        "PartsRule",
                        E("y"),
                        E("y"),
                        E("y"),
                        E("y"),
                        MIR("ConstantRule", E("2"), E("y")),
                        None,
                    )
                ],
                E("-1"),
            )
        ],
        {},
    ),
    (
        "CyclicPartsRule.eval",
        [
            MIR(
                "CyclicPartsRule",
                E("x"),
                E("x"),
                [
                    MIR(
                        "PartsRule",
                        E("x"),
                        E("x"),
                        E("x"),
                        E("x"),
                        MIR("ConstantRule", E("2"), E("x")),
                        None,
                    )
                ],
                E("-1"),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "CyclicPartsRule.contains_dont_know",
        [
            MIR(
                "CyclicPartsRule",
                E("x"),
                E("x"),
                [
                    MIR(
                        "PartsRule",
                        E("x"),
                        E("x"),
                        E("x"),
                        E("x"),
                        MIR("ConstantRule", E("2"), E("x")),
                        None,
                    )
                ],
                E("-1"),
            )
        ],
        {},
    ),
    (
        "CyclicPartsRule.contains_dont_know",
        [
            MIR(
                "CyclicPartsRule",
                E("y"),
                E("y"),
                [
                    MIR(
                        "PartsRule",
                        E("y"),
                        E("y"),
                        E("y"),
                        E("y"),
                        MIR("ConstantRule", E("2"), E("y")),
                        None,
                    )
                ],
                E("-1"),
            )
        ],
        {},
    ),
    (
        "CyclicPartsRule.contains_dont_know",
        [
            MIR(
                "CyclicPartsRule",
                E("x"),
                E("x"),
                [
                    MIR(
                        "PartsRule",
                        E("x"),
                        E("x"),
                        E("x"),
                        E("x"),
                        MIR("DontKnowRule", E("f(x)"), E("x")),
                        None,
                    )
                ],
                E("-1"),
            )
        ],
        {},
    ),
    (
        "CyclicPartsRule.contains_dont_know",
        [
            MIR(
                "CyclicPartsRule",
                E("x"),
                E("x"),
                [
                    MIR(
                        "PartsRule",
                        E("x"),
                        E("x"),
                        E("x"),
                        E("x"),
                        MIR("ConstantRule", E("2"), E("x")),
                        None,
                    )
                ],
                E("-1"),
            )
        ],
        {"unexpected": 1},
    ),
    ("SinRule.eval", [MIR("SinRule", E("x"), E("x"))], {}),
    ("SinRule.eval", [MIR("SinRule", E("y"), E("y"))], {}),
    ("SinRule.eval", [MIR("SinRule", E("x"), E("x"))], {"unexpected": 1}),
    ("CosRule.eval", [MIR("CosRule", E("x"), E("x"))], {}),
    ("CosRule.eval", [MIR("CosRule", E("y"), E("y"))], {}),
    ("CosRule.eval", [MIR("CosRule", E("x"), E("x"))], {"unexpected": 1}),
    ("SecTanRule.eval", [MIR("SecTanRule", E("x"), E("x"))], {}),
    ("SecTanRule.eval", [MIR("SecTanRule", E("y"), E("y"))], {}),
    ("SecTanRule.eval", [MIR("SecTanRule", E("x"), E("x"))], {"unexpected": 1}),
    ("CscCotRule.eval", [MIR("CscCotRule", E("x"), E("x"))], {}),
    ("CscCotRule.eval", [MIR("CscCotRule", E("y"), E("y"))], {}),
    ("CscCotRule.eval", [MIR("CscCotRule", E("x"), E("x"))], {"unexpected": 1}),
    ("Sec2Rule.eval", [MIR("Sec2Rule", E("x"), E("x"))], {}),
    ("Sec2Rule.eval", [MIR("Sec2Rule", E("y"), E("y"))], {}),
    ("Sec2Rule.eval", [MIR("Sec2Rule", E("x"), E("x"))], {"unexpected": 1}),
    ("Csc2Rule.eval", [MIR("Csc2Rule", E("x"), E("x"))], {}),
    ("Csc2Rule.eval", [MIR("Csc2Rule", E("y"), E("y"))], {}),
    ("Csc2Rule.eval", [MIR("Csc2Rule", E("x"), E("x"))], {"unexpected": 1}),
    ("SinhRule.eval", [MIR("SinhRule", E("x"), E("x"))], {}),
    ("SinhRule.eval", [MIR("SinhRule", E("y"), E("y"))], {}),
    ("SinhRule.eval", [MIR("SinhRule", E("x"), E("x"))], {"unexpected": 1}),
    ("CoshRule.eval", [MIR("CoshRule", E("x"), E("x"))], {}),
    ("CoshRule.eval", [MIR("CoshRule", E("y"), E("y"))], {}),
    ("CoshRule.eval", [MIR("CoshRule", E("x"), E("x"))], {"unexpected": 1}),
    ("ExpRule.eval", [MIR("ExpRule", E("2**x"), E("x"), E("2"), E("x"))], {}),
    ("ExpRule.eval", [MIR("ExpRule", E("2**y"), E("y"), E("2"), E("y"))], {}),
    (
        "ExpRule.eval",
        [MIR("ExpRule", E("2**x"), E("x"), E("2"), E("x"))],
        {"unexpected": 1},
    ),
    ("ReciprocalRule.eval", [MIR("ReciprocalRule", E("x"), E("x"), E("x"))], {}),
    ("ReciprocalRule.eval", [MIR("ReciprocalRule", E("y"), E("y"), E("y"))], {}),
    (
        "ReciprocalRule.eval",
        [MIR("ReciprocalRule", E("x"), E("x"), E("x"))],
        {"unexpected": 1},
    ),
    ("ArcsinRule.eval", [MIR("ArcsinRule", E("x"), E("x"))], {}),
    ("ArcsinRule.eval", [MIR("ArcsinRule", E("y"), E("y"))], {}),
    ("ArcsinRule.eval", [MIR("ArcsinRule", E("x"), E("x"))], {"unexpected": 1}),
    ("ArcsinhRule.eval", [MIR("ArcsinhRule", E("x"), E("x"))], {}),
    ("ArcsinhRule.eval", [MIR("ArcsinhRule", E("y"), E("y"))], {}),
    ("ArcsinhRule.eval", [MIR("ArcsinhRule", E("x"), E("x"))], {"unexpected": 1}),
    (
        "ReciprocalSqrtQuadraticRule.eval",
        [MIR("ReciprocalSqrtQuadraticRule", E("x"), E("x"), E("2"), E("3"), E("5"))],
        {},
    ),
    (
        "ReciprocalSqrtQuadraticRule.eval",
        [MIR("ReciprocalSqrtQuadraticRule", E("y"), E("y"), E("2"), E("3"), E("5"))],
        {},
    ),
    (
        "ReciprocalSqrtQuadraticRule.eval",
        [MIR("ReciprocalSqrtQuadraticRule", E("x"), E("x"), E("2"), E("3"), E("5"))],
        {"unexpected": 1},
    ),
    (
        "SqrtQuadraticDenomRule.eval",
        [
            MIR(
                "SqrtQuadraticDenomRule",
                E("x"),
                E("x"),
                E("2"),
                E("3"),
                E("5"),
                [E("1"), E("2"), E("3")],
            )
        ],
        {},
    ),
    (
        "SqrtQuadraticDenomRule.eval",
        [
            MIR(
                "SqrtQuadraticDenomRule",
                E("y"),
                E("y"),
                E("2"),
                E("3"),
                E("5"),
                [E("1"), E("2"), E("3")],
            )
        ],
        {},
    ),
    (
        "SqrtQuadraticDenomRule.eval",
        [
            MIR(
                "SqrtQuadraticDenomRule",
                E("x"),
                E("x"),
                E("2"),
                E("3"),
                E("5"),
                [E("1"), E("2"), E("3")],
            )
        ],
        {"unexpected": 1},
    ),
    (
        "SqrtQuadraticRule.eval",
        [
            MIR(
                "SqrtQuadraticRule",
                E("sqrt(2+3*x+5*x**2)"),
                E("x"),
                E("2"),
                E("3"),
                E("5"),
            )
        ],
        {},
    ),
    (
        "SqrtQuadraticRule.eval",
        [
            MIR(
                "SqrtQuadraticRule",
                E("sqrt(2+3*y+5*y**2)"),
                E("y"),
                E("2"),
                E("3"),
                E("5"),
            )
        ],
        {},
    ),
    (
        "SqrtQuadraticRule.eval",
        [
            MIR(
                "SqrtQuadraticRule",
                E("sqrt(2+3*x+5*x**2)"),
                E("x"),
                E("2"),
                E("3"),
                E("5"),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "AlternativeRule.eval",
        [MIR("AlternativeRule", E("x"), E("x"), [MIR("ConstantRule", E("2"), E("x"))])],
        {},
    ),
    (
        "AlternativeRule.eval",
        [MIR("AlternativeRule", E("y"), E("y"), [MIR("ConstantRule", E("2"), E("y"))])],
        {},
    ),
    (
        "AlternativeRule.eval",
        [MIR("AlternativeRule", E("x"), E("x"), [MIR("ConstantRule", E("2"), E("x"))])],
        {"unexpected": 1},
    ),
    (
        "AlternativeRule.contains_dont_know",
        [MIR("AlternativeRule", E("x"), E("x"), [MIR("ConstantRule", E("2"), E("x"))])],
        {},
    ),
    (
        "AlternativeRule.contains_dont_know",
        [MIR("AlternativeRule", E("y"), E("y"), [MIR("ConstantRule", E("2"), E("y"))])],
        {},
    ),
    (
        "AlternativeRule.contains_dont_know",
        [
            MIR(
                "AlternativeRule",
                E("x"),
                E("x"),
                [MIR("DontKnowRule", E("f(x)"), E("x"))],
            )
        ],
        {},
    ),
    (
        "AlternativeRule.contains_dont_know",
        [MIR("AlternativeRule", E("x"), E("x"), [MIR("ConstantRule", E("2"), E("x"))])],
        {"unexpected": 1},
    ),
    ("DontKnowRule.eval", [MIR("DontKnowRule", E("x"), E("x"))], {}),
    ("DontKnowRule.eval", [MIR("DontKnowRule", E("y"), E("y"))], {}),
    ("DontKnowRule.eval", [MIR("DontKnowRule", E("x"), E("x"))], {"unexpected": 1}),
    ("DontKnowRule.contains_dont_know", [MIR("DontKnowRule", E("x"), E("x"))], {}),
    ("DontKnowRule.contains_dont_know", [MIR("DontKnowRule", E("y"), E("y"))], {}),
    (
        "DontKnowRule.contains_dont_know",
        [MIR("DontKnowRule", E("x"), E("x"))],
        {"unexpected": 1},
    ),
    (
        "DerivativeRule.eval",
        [MIR("DerivativeRule", E("Derivative(f(x), x)"), E("x"))],
        {},
    ),
    (
        "DerivativeRule.eval",
        [MIR("DerivativeRule", E("Derivative(f(y), y)"), E("y"))],
        {},
    ),
    (
        "DerivativeRule.eval",
        [MIR("DerivativeRule", E("Derivative(f(x), x)"), E("x"))],
        {"unexpected": 1},
    ),
    (
        "RewriteRule.eval",
        [
            MIR(
                "RewriteRule",
                E("x"),
                E("x"),
                E("x"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "RewriteRule.eval",
        [
            MIR(
                "RewriteRule",
                E("y"),
                E("y"),
                E("y"),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "RewriteRule.eval",
        [
            MIR(
                "RewriteRule",
                E("x"),
                E("x"),
                E("x"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "RewriteRule.contains_dont_know",
        [
            MIR(
                "RewriteRule",
                E("x"),
                E("x"),
                E("x"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "RewriteRule.contains_dont_know",
        [
            MIR(
                "RewriteRule",
                E("y"),
                E("y"),
                E("y"),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "RewriteRule.contains_dont_know",
        [
            MIR(
                "RewriteRule",
                E("x"),
                E("x"),
                E("x"),
                MIR("DontKnowRule", E("f(x)"), E("x")),
            )
        ],
        {},
    ),
    (
        "RewriteRule.contains_dont_know",
        [
            MIR(
                "RewriteRule",
                E("x"),
                E("x"),
                E("x"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "PiecewiseRule.eval",
        [
            MIR(
                "PiecewiseRule",
                E("x"),
                E("x"),
                [
                    (MIR("ConstantRule", E("2"), E("x")), E("x>0")),
                    (MIR("ConstantRule", E("2"), E("x")), E("true")),
                ],
            )
        ],
        {},
    ),
    (
        "PiecewiseRule.eval",
        [
            MIR(
                "PiecewiseRule",
                E("y"),
                E("y"),
                [
                    (MIR("ConstantRule", E("2"), E("y")), E("y>0")),
                    (MIR("ConstantRule", E("2"), E("y")), E("true")),
                ],
            )
        ],
        {},
    ),
    (
        "PiecewiseRule.eval",
        [
            MIR(
                "PiecewiseRule",
                E("x"),
                E("x"),
                [
                    (MIR("ConstantRule", E("2"), E("x")), E("x>0")),
                    (MIR("ConstantRule", E("2"), E("x")), E("true")),
                ],
            )
        ],
        {"unexpected": 1},
    ),
    (
        "PiecewiseRule.contains_dont_know",
        [
            MIR(
                "PiecewiseRule",
                E("x"),
                E("x"),
                [
                    (MIR("ConstantRule", E("2"), E("x")), E("x>0")),
                    (MIR("ConstantRule", E("2"), E("x")), E("true")),
                ],
            )
        ],
        {},
    ),
    (
        "PiecewiseRule.contains_dont_know",
        [
            MIR(
                "PiecewiseRule",
                E("y"),
                E("y"),
                [
                    (MIR("ConstantRule", E("2"), E("y")), E("y>0")),
                    (MIR("ConstantRule", E("2"), E("y")), E("true")),
                ],
            )
        ],
        {},
    ),
    (
        "PiecewiseRule.contains_dont_know",
        [
            MIR(
                "PiecewiseRule",
                E("x"),
                E("x"),
                [
                    (MIR("DontKnowRule", E("f(x)"), E("x")), E("x>0")),
                    (MIR("DontKnowRule", E("f(x)"), E("x")), E("true")),
                ],
            )
        ],
        {},
    ),
    (
        "PiecewiseRule.contains_dont_know",
        [
            MIR(
                "PiecewiseRule",
                E("x"),
                E("x"),
                [
                    (MIR("ConstantRule", E("2"), E("x")), E("x>0")),
                    (MIR("ConstantRule", E("2"), E("x")), E("true")),
                ],
            )
        ],
        {"unexpected": 1},
    ),
    (
        "HeavisideRule.eval",
        [
            MIR(
                "HeavisideRule",
                E("x"),
                E("x"),
                E("x"),
                E("0"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "HeavisideRule.eval",
        [
            MIR(
                "HeavisideRule",
                E("y"),
                E("y"),
                E("y"),
                E("0"),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "HeavisideRule.eval",
        [
            MIR(
                "HeavisideRule",
                E("x"),
                E("x"),
                E("x"),
                E("0"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "HeavisideRule.contains_dont_know",
        [
            MIR(
                "HeavisideRule",
                E("x"),
                E("x"),
                E("x"),
                E("0"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {},
    ),
    (
        "HeavisideRule.contains_dont_know",
        [
            MIR(
                "HeavisideRule",
                E("y"),
                E("y"),
                E("y"),
                E("0"),
                MIR("ConstantRule", E("2"), E("y")),
            )
        ],
        {},
    ),
    (
        "HeavisideRule.contains_dont_know",
        [
            MIR(
                "HeavisideRule",
                E("x"),
                E("x"),
                E("x"),
                E("0"),
                MIR("DontKnowRule", E("f(x)"), E("x")),
            )
        ],
        {},
    ),
    (
        "HeavisideRule.contains_dont_know",
        [
            MIR(
                "HeavisideRule",
                E("x"),
                E("x"),
                E("x"),
                E("0"),
                MIR("ConstantRule", E("2"), E("x")),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "DiracDeltaRule.eval",
        [MIR("DiracDeltaRule", E("x"), E("x"), E("2"), E("2"), E("3"))],
        {},
    ),
    (
        "DiracDeltaRule.eval",
        [MIR("DiracDeltaRule", E("y"), E("y"), E("2"), E("2"), E("3"))],
        {},
    ),
    (
        "DiracDeltaRule.eval",
        [MIR("DiracDeltaRule", E("x"), E("x"), E("2"), E("2"), E("3"))],
        {"unexpected": 1},
    ),
    (
        "TrigSubstitutionRule.eval",
        [
            MIR(
                "TrigSubstitutionRule",
                E("x"),
                E("x"),
                E("t"),
                E("sin(t)"),
                E("x"),
                MIR("ConstantRule", E("2"), E("x")),
                E("true"),
            )
        ],
        {},
    ),
    (
        "TrigSubstitutionRule.eval",
        [
            MIR(
                "TrigSubstitutionRule",
                E("y"),
                E("y"),
                E("t"),
                E("sin(t)"),
                E("y"),
                MIR("ConstantRule", E("2"), E("y")),
                E("true"),
            )
        ],
        {},
    ),
    (
        "TrigSubstitutionRule.eval",
        [
            MIR(
                "TrigSubstitutionRule",
                E("x"),
                E("x"),
                E("t"),
                E("sin(t)"),
                E("x"),
                MIR("ConstantRule", E("2"), E("x")),
                E("true"),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "TrigSubstitutionRule.contains_dont_know",
        [
            MIR(
                "TrigSubstitutionRule",
                E("x"),
                E("x"),
                E("t"),
                E("sin(t)"),
                E("x"),
                MIR("ConstantRule", E("2"), E("x")),
                E("true"),
            )
        ],
        {},
    ),
    (
        "TrigSubstitutionRule.contains_dont_know",
        [
            MIR(
                "TrigSubstitutionRule",
                E("y"),
                E("y"),
                E("t"),
                E("sin(t)"),
                E("y"),
                MIR("ConstantRule", E("2"), E("y")),
                E("true"),
            )
        ],
        {},
    ),
    (
        "TrigSubstitutionRule.contains_dont_know",
        [
            MIR(
                "TrigSubstitutionRule",
                E("x"),
                E("x"),
                E("t"),
                E("sin(t)"),
                E("x"),
                MIR("DontKnowRule", E("f(x)"), E("x")),
                E("true"),
            )
        ],
        {},
    ),
    (
        "TrigSubstitutionRule.contains_dont_know",
        [
            MIR(
                "TrigSubstitutionRule",
                E("x"),
                E("x"),
                E("t"),
                E("sin(t)"),
                E("x"),
                MIR("ConstantRule", E("2"), E("x")),
                E("true"),
            )
        ],
        {"unexpected": 1},
    ),
    (
        "ArctanRule.eval",
        [MIR("ArctanRule", E("x"), E("x"), E("2"), E("3"), E("5"))],
        {},
    ),
    (
        "ArctanRule.eval",
        [MIR("ArctanRule", E("y"), E("y"), E("2"), E("3"), E("5"))],
        {},
    ),
    (
        "ArctanRule.eval",
        [MIR("ArctanRule", E("x"), E("x"), E("2"), E("3"), E("5"))],
        {"unexpected": 1},
    ),
    (
        "JacobiRule.eval",
        [MIR("JacobiRule", E("x"), E("x"), E("2"), E("2"), E("3"))],
        {},
    ),
    (
        "JacobiRule.eval",
        [MIR("JacobiRule", E("y"), E("y"), E("2"), E("2"), E("3"))],
        {},
    ),
    (
        "JacobiRule.eval",
        [MIR("JacobiRule", E("x"), E("x"), E("2"), E("2"), E("3"))],
        {"unexpected": 1},
    ),
    (
        "GegenbauerRule.eval",
        [MIR("GegenbauerRule", E("x"), E("x"), E("2"), E("2"))],
        {},
    ),
    (
        "GegenbauerRule.eval",
        [MIR("GegenbauerRule", E("y"), E("y"), E("2"), E("2"))],
        {},
    ),
    (
        "GegenbauerRule.eval",
        [MIR("GegenbauerRule", E("x"), E("x"), E("2"), E("2"))],
        {"unexpected": 1},
    ),
    ("ChebyshevTRule.eval", [MIR("ChebyshevTRule", E("x"), E("x"), E("2"))], {}),
    ("ChebyshevTRule.eval", [MIR("ChebyshevTRule", E("y"), E("y"), E("2"))], {}),
    (
        "ChebyshevTRule.eval",
        [MIR("ChebyshevTRule", E("x"), E("x"), E("2"))],
        {"unexpected": 1},
    ),
    ("ChebyshevURule.eval", [MIR("ChebyshevURule", E("x"), E("x"), E("2"))], {}),
    ("ChebyshevURule.eval", [MIR("ChebyshevURule", E("y"), E("y"), E("2"))], {}),
    (
        "ChebyshevURule.eval",
        [MIR("ChebyshevURule", E("x"), E("x"), E("2"))],
        {"unexpected": 1},
    ),
    ("LegendreRule.eval", [MIR("LegendreRule", E("x"), E("x"), E("2"))], {}),
    ("LegendreRule.eval", [MIR("LegendreRule", E("y"), E("y"), E("2"))], {}),
    (
        "LegendreRule.eval",
        [MIR("LegendreRule", E("x"), E("x"), E("2"))],
        {"unexpected": 1},
    ),
    ("HermiteRule.eval", [MIR("HermiteRule", E("x"), E("x"), E("2"))], {}),
    ("HermiteRule.eval", [MIR("HermiteRule", E("y"), E("y"), E("2"))], {}),
    (
        "HermiteRule.eval",
        [MIR("HermiteRule", E("x"), E("x"), E("2"))],
        {"unexpected": 1},
    ),
    ("LaguerreRule.eval", [MIR("LaguerreRule", E("x"), E("x"), E("2"))], {}),
    ("LaguerreRule.eval", [MIR("LaguerreRule", E("y"), E("y"), E("2"))], {}),
    (
        "LaguerreRule.eval",
        [MIR("LaguerreRule", E("x"), E("x"), E("2"))],
        {"unexpected": 1},
    ),
    (
        "AssocLaguerreRule.eval",
        [MIR("AssocLaguerreRule", E("x"), E("x"), E("2"), E("2"))],
        {},
    ),
    (
        "AssocLaguerreRule.eval",
        [MIR("AssocLaguerreRule", E("y"), E("y"), E("2"), E("2"))],
        {},
    ),
    (
        "AssocLaguerreRule.eval",
        [MIR("AssocLaguerreRule", E("x"), E("x"), E("2"), E("2"))],
        {"unexpected": 1},
    ),
    ("CiRule.eval", [MIR("CiRule", E("x"), E("x"), E("2"), E("3"))], {}),
    ("CiRule.eval", [MIR("CiRule", E("y"), E("y"), E("2"), E("3"))], {}),
    ("CiRule.eval", [MIR("CiRule", E("x"), E("x"), E("2"), E("3"))], {"unexpected": 1}),
    ("ChiRule.eval", [MIR("ChiRule", E("x"), E("x"), E("2"), E("3"))], {}),
    ("ChiRule.eval", [MIR("ChiRule", E("y"), E("y"), E("2"), E("3"))], {}),
    (
        "ChiRule.eval",
        [MIR("ChiRule", E("x"), E("x"), E("2"), E("3"))],
        {"unexpected": 1},
    ),
    ("EiRule.eval", [MIR("EiRule", E("x"), E("x"), E("2"), E("3"))], {}),
    ("EiRule.eval", [MIR("EiRule", E("y"), E("y"), E("2"), E("3"))], {}),
    ("EiRule.eval", [MIR("EiRule", E("x"), E("x"), E("2"), E("3"))], {"unexpected": 1}),
    ("SiRule.eval", [MIR("SiRule", E("x"), E("x"), E("2"), E("3"))], {}),
    ("SiRule.eval", [MIR("SiRule", E("y"), E("y"), E("2"), E("3"))], {}),
    ("SiRule.eval", [MIR("SiRule", E("x"), E("x"), E("2"), E("3"))], {"unexpected": 1}),
    ("ShiRule.eval", [MIR("ShiRule", E("x"), E("x"), E("2"), E("3"))], {}),
    ("ShiRule.eval", [MIR("ShiRule", E("y"), E("y"), E("2"), E("3"))], {}),
    (
        "ShiRule.eval",
        [MIR("ShiRule", E("x"), E("x"), E("2"), E("3"))],
        {"unexpected": 1},
    ),
    ("LiRule.eval", [MIR("LiRule", E("x"), E("x"), E("2"), E("3"))], {}),
    ("LiRule.eval", [MIR("LiRule", E("y"), E("y"), E("2"), E("3"))], {}),
    ("LiRule.eval", [MIR("LiRule", E("x"), E("x"), E("2"), E("3"))], {"unexpected": 1}),
    ("ErfRule.eval", [MIR("ErfRule", E("x"), E("x"), E("2"), E("3"), E("5"))], {}),
    ("ErfRule.eval", [MIR("ErfRule", E("y"), E("y"), E("2"), E("3"), E("5"))], {}),
    (
        "ErfRule.eval",
        [MIR("ErfRule", E("x"), E("x"), E("2"), E("3"), E("5"))],
        {"unexpected": 1},
    ),
    (
        "FresnelCRule.eval",
        [MIR("FresnelCRule", E("x"), E("x"), E("2"), E("3"), E("5"))],
        {},
    ),
    (
        "FresnelCRule.eval",
        [MIR("FresnelCRule", E("y"), E("y"), E("2"), E("3"), E("5"))],
        {},
    ),
    (
        "FresnelCRule.eval",
        [MIR("FresnelCRule", E("x"), E("x"), E("2"), E("3"), E("5"))],
        {"unexpected": 1},
    ),
    (
        "FresnelSRule.eval",
        [MIR("FresnelSRule", E("x"), E("x"), E("2"), E("3"), E("5"))],
        {},
    ),
    (
        "FresnelSRule.eval",
        [MIR("FresnelSRule", E("y"), E("y"), E("2"), E("3"), E("5"))],
        {},
    ),
    (
        "FresnelSRule.eval",
        [MIR("FresnelSRule", E("x"), E("x"), E("2"), E("3"), E("5"))],
        {"unexpected": 1},
    ),
    ("PolylogRule.eval", [MIR("PolylogRule", E("x"), E("x"), E("2"), E("3"))], {}),
    ("PolylogRule.eval", [MIR("PolylogRule", E("y"), E("y"), E("2"), E("3"))], {}),
    (
        "PolylogRule.eval",
        [MIR("PolylogRule", E("x"), E("x"), E("2"), E("3"))],
        {"unexpected": 1},
    ),
    (
        "UpperGammaRule.eval",
        [MIR("UpperGammaRule", E("x"), E("x"), E("2"), E("1"))],
        {},
    ),
    (
        "UpperGammaRule.eval",
        [MIR("UpperGammaRule", E("y"), E("y"), E("2"), E("1"))],
        {},
    ),
    (
        "UpperGammaRule.eval",
        [MIR("UpperGammaRule", E("x"), E("x"), E("2"), E("1"))],
        {"unexpected": 1},
    ),
    ("EllipticFRule.eval", [MIR("EllipticFRule", E("x"), E("x"), E("2"), E("2"))], {}),
    ("EllipticFRule.eval", [MIR("EllipticFRule", E("y"), E("y"), E("2"), E("2"))], {}),
    (
        "EllipticFRule.eval",
        [MIR("EllipticFRule", E("x"), E("x"), E("2"), E("2"))],
        {"unexpected": 1},
    ),
    ("EllipticERule.eval", [MIR("EllipticERule", E("x"), E("x"), E("2"), E("2"))], {}),
    ("EllipticERule.eval", [MIR("EllipticERule", E("y"), E("y"), E("2"), E("2"))], {}),
    (
        "EllipticERule.eval",
        [MIR("EllipticERule", E("x"), E("x"), E("2"), E("2"))],
        {"unexpected": 1},
    ),
    ("manualintegrate", [E("x**2"), E("x")], {}),
    ("integral_steps", [E("x**2"), E("x")], {}),
    ("manualintegrate", [E("sin(x)"), E("x")], {}),
    ("integral_steps", [E("sin(x)"), E("x")], {}),
    ("manualintegrate", [E("exp(x)"), E("x")], {}),
    ("integral_steps", [E("exp(x)"), E("x")], {}),
    ("manualintegrate", [E("x*sin(x)"), E("x")], {}),
    ("integral_steps", [E("x*sin(x)"), E("x")], {}),
    ("manualintegrate", [E("1/x"), E("x")], {}),
    ("integral_steps", [E("1/x"), E("x")], {}),
    ("manualintegrate", [], {"f": E("x**2"), "var": E("x")}),
    ("integral_steps", [], {"integrand": E("x**2"), "symbol": E("x")}),
    ("integral_steps", [E("x**2"), E("x")], {"arbitrary_option": True}),
    ("manualintegrate", [], {}),
    ("manualintegrate", [E("x")], {}),
    ("manualintegrate", [E("x"), E("x"), E("y")], {}),
    ("manualintegrate", [E("x"), E("x")], {"f": E("y")}),
    ("integral_steps", [], {}),
    ("integral_steps", [E("x")], {}),
    ("integral_steps", [E("x"), E("x"), E("y")], {}),
    ("integral_steps", [E("x"), E("x")], {"integrand": E("y")}),
]

CASES += [("AtomicRule.contains_dont_know", [MIR("ConstantRule", E("2"), E("x"))], {})]
