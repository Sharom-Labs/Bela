"""Reviewed native reference corrections: simplification."""

from _native_case_types import E

_EVIDENCE = "docs/known-differences/tr12i-crashes-on-an-unmatched-tangent-sum.md"

CORRECTIONS = {
    (
        "TR12i",
        repr([E("(tan(x) + tan(y)) / (1 - tan(x) * tan(1))")]),
        "{}",
    ): (("KeyError", "x + y"), "(tan(x) + tan(y))/(-tan(1)*tan(x) + 1)", _EVIDENCE),
    (
        "TR12i",
        repr([E("(tan(x) + tan(y)) / (1 - tan(x) * tan(Symbol('w', nonzero=True)))")]),
        "{}",
    ): (("KeyError", "x + y"), "(tan(x) + tan(y))/(-tan(w)*tan(x) + 1)", _EVIDENCE),
}
