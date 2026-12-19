"""Reviewed native reference corrections: number theory."""

import sys

_EVIDENCE = "docs/known-differences/ecm-queues-the-unit-after-trial-division.md"


def _empty_range(end):
    # The pinned reference exposes Python's version-dependent RNG diagnostic.
    if sys.version_info >= (3, 14):
        return "ValueError", f"empty range in randint(6, {end})"
    if sys.version_info >= (3, 12):
        return "ValueError", f"empty range in randrange(6, {end + 1})"
    return "ValueError", f"empty range for randrange() (6, {end + 1}, {end - 5})"


CORRECTIONS = {
    ("ecm", repr([n]), "{}"): (_empty_range(end), factors, _EVIDENCE)
    for n, end, factors in (
        (7, 0, "{7}"),
        (12, 0, "{2, 3}"),
        (199982, 0, "{2, 99991}"),
        (1, 0, "set()"),
        (-1, -2, "set()"),
        (-6, -2, "{2, 3}"),
        (-5, -2, "{5}"),
        (-(2**31), -2, "{2}"),
    )
}
CORRECTIONS[("ecm", "[12]", "{'max_curve': 0}")] = (
    ("ValueError", "Increase the bounds"),
    "{2, 3}",
    _EVIDENCE,
)
