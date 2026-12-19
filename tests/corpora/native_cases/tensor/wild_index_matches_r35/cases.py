"""Wild-index type and variance guards, replacement-map copying and binding."""

from _native_case_types import ST, E


def node(name, *args):
    return ST("tensor.tensor." + name, *args)


L = node("TensorIndexType", E("L"), E("L"), 3)
M = node("TensorIndexType", E("M"), E("M"), 3)
CASES = []
for ignore in (False, True):
    for up in (False, True):
        wild = node("WildTensorIndex", E("w"), L, up, ignore)
        for target_up in (False, True):
            for space in (L, M):
                target = node("TensorIndex", E("i"), space, target_up)
                for replacement in (None, {E("x"): 7}):
                    CASES.append(
                        (
                            "WildTensorIndex.matches",
                            [wild, target, replacement, True],
                            {},
                        )
                    )
W = node("WildTensorIndex", E("w"), L)
i = node("TensorIndex", E("i"), L)
CASES.extend(
    ("WildTensorIndex.matches", [W, value], {}) for value in (None, 0, [], E("x"))
)
CASES.extend(
    [
        ("WildTensorIndex.matches", [W, i, 3], {}),
        ("WildTensorIndex.matches", [], {}),
        ("WildTensorIndex.matches", [W], {}),
        ("WildTensorIndex.matches", [W, i], {"bad": 1}),
    ]
)
