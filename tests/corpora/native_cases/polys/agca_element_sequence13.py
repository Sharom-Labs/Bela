"""General-object Ideal and mathematical sequence prerequisites."""

from _native_case_types import AD, AE, AM, OB, D, E, X  # noqa: F401

CASES = [
    (
        "FreeModuleElement.__iter__",
        [
            AE(
                AM(
                    AD("QQ", "x", order="grevlex", ideal=None), 2, "free", (), killed=()
                ),
                [E("x"), E("1")],
            )
        ],
        {},
    ),
    (
        "FreeModuleElement.__getitem__",
        [
            AE(
                AM(
                    AD("QQ", "x", order="grevlex", ideal=None), 2, "free", (), killed=()
                ),
                [E("x"), E("1")],
            ),
            0,
        ],
        {},
    ),
]
