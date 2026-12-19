"""Exact mathematical comparisons for bounded historical parser renderings."""

from just.fuzzing._fuzz_extended_checks import good


def check(desc, result):
    match desc:
        case [
            "ptext",
            "noeval",
            [
                "mul",
                [
                    "sub",
                    ["pow", ["float", "0.5", None], ["int", n]],
                    ["neg", ["rat", 2, 3]],
                ],
                ["const", "pi"],
            ],
        ] if n in (1, 2):
            # 0.5 is exact, and distributing the unary minus over 2
            # leaves the same rational coefficient of pi. Compare only
            # these known renderings; do not run a parser on backend text.
            if result in (
                f"pi*(0.5**{n} - (-2)/3)",
                f"pi*(0.5**{n} - (-1)*2/3)",
            ):
                return {**good(), "scope": "closed-parser-rendering"}
    return None
