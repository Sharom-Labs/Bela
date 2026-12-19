"""Short-circuit predicates on owned ordinary field-bearing receivers."""

from _native_case_types import OB, E

CLASS = "sympy.categories.baseclasses.Class"
CASES = []
for injective in ("0", "1", "false", "true"):
    for surjective in ("0", "2", "false"):
        receiver = OB(
            CLASS,
            is_injective=E(f"Lambda((), {injective})"),
            is_surjective=E(f"Lambda((), {surjective})"),
        )
        CASES.append(("GroupHomomorphism.is_isomorphism", [receiver], {}))
CASES.append(
    (
        "GroupHomomorphism.is_isomorphism",
        [OB(CLASS, is_injective=E("Lambda((), 0)"))],
        {},
    )
)
for receiver in (None, 1, [], OB(CLASS, is_injective=1)):
    CASES.append(("GroupHomomorphism.is_isomorphism", [receiver], {}))
