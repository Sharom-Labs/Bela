"""Raw flag dispatch before symbolic conversion."""

from _native_case_types import E, K

CASES = (
    [
        (f"{name}.eval", [K(name), E(value)], {})
        for name in ("exp2",)
        for value in (
            "0",
            "1",
            "2",
            "8",
            "100",
            "x",
            "2**x",
            "10**x",
            "oo",
            "nan",
            "Float('0.125')",
        )
    ]
    + [
        ("SchurNumber.eval", [K("SchurNumber"), E(value)], {})
        for value in (
            "0",
            "1",
            "3",
            "5",
            "6",
            "10**30",
            "oo",
            "-1",
            "Rational(1,2)",
            "nan",
            "x",
        )
    ]
    + [(f"{name}.eval", [K(name), 1], {}) for name in ("exp2", "SchurNumber")]
)
