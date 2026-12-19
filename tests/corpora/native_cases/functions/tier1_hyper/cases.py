"""Hypergeometric plans and recognizers retain helper/operator types."""

from _capi_native_tests.model import RO, E


def h(ap, bq):
    return RO(
        "sympy.simplify.hyperexpand.Hyper_Function",
        ap=[E(str(x)) for x in ap],
        bq=[E(str(x)) for x in bq],
    )


def g(an, ap, bm, bq):
    return RO(
        "sympy.simplify.hyperexpand.G_Function",
        an=[E(str(x)) for x in an],
        ap=[E(str(x)) for x in ap],
        bm=[E(str(x)) for x in bm],
        bq=[E(str(x)) for x in bq],
    )


z = E("z")
CASES = []
for ap, bq in (
    ([], []),
    ([0], []),
    ([-1], []),
    ([-3], [2]),
    ([-2, "1/2"], [3]),
    ([1], [2]),
    (["1/2"], ["3/2"]),
    ([1], [0]),
    ([-2], [-1]),
    ([-1], [-2]),
    ([-3, -2], [2]),
    ([2], [3]),
    ([3, "1/2"], [2, "3/2"]),
    ([0], [0]),
):
    for op in ("try_polynomial", "try_shifted_sum"):
        CASES.append((op, [h(ap, bq), z], {}))
for tap, tbq, oap, obq in (
    ([0], [], [0], []),
    ([2], [], [1], []),
    ([1], [], [2], []),
    ([3], [2], [2], [2]),
    ([2], [2], [2], [3]),
    ([2], [3], [2], [2]),
    ([1], [], [], []),
    ([2], [1], [2], [2]),
    ([2], [], ["1/2"], []),
    ([2, "1/2"], [3], [1, "1/2"], [3]),
):
    CASES.append(("devise_plan", [h(tap, tbq), h(oap, obq), z], {}))
for fro, to in (
    (([], [], [], []), ([], [], [], [])),
    (([1], [], [], []), ([2], [], [], [])),
    (([2], [], [], []), ([1], [], [], [])),
    (([], [], [1], []), ([], [], [2], [])),
    (([], [1], [], []), ([], [2], [], [])),
    (([], [], [], [1]), ([], [], [], [2])),
    (([1], [], [], []), ([], [], [], [])),
):
    CASES.append(("devise_plan_meijer", [g(*fro), g(*to), z], {}))
for op in ("devise_plan", "devise_plan_meijer", "try_polynomial", "try_shifted_sum"):
    CASES.append((op, [], {}))
    args = [None, z] if op.startswith("try_") else [None, None, z]
    CASES.append((op, args, {}))
for tap, tbq, oap, obq in (
    ([3], [4], [2], [4]),
    ([2], [4], [2], [5]),
    ([2], [5], [2], [4]),
):
    CASES.append(("devise_plan", [h(tap, tbq), h(oap, obq), z], {}))
