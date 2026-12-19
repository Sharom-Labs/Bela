"""Real immutable category receivers and their composed morphisms/diagrams."""

from _native_case_types import ST, E, T


def construct(name, *args):
    return ST("_obj_construct", T("sympy.categories.baseclasses." + name), *args)


f = construct("NamedMorphism", E("A"), E("B"), T("f"))
g = construct("NamedMorphism", E("B"), E("C"), T("g"))
h = construct("NamedMorphism", E("A"), E("C"), T("h"))
composite = construct("CompositeMorphism", f, g)
identity_a = construct("IdentityMorphism", E("A"))
identity_b = construct("IdentityMorphism", E("B"))
empty = construct("Diagram", [])
chain = construct("Diagram", [f, g])
properties = construct(
    "Diagram", {f: T("unique"), g: T("unique")}, {composite: T("unique")}
)

CASES = [
    ("Diagram.hom", [diagram, E(domain), E(codomain)], {})
    for diagram, domain, codomain in (
        (empty, "A", "B"),
        (chain, "A", "B"),
        (chain, "A", "C"),
        (chain, "A", "A"),
        (chain, "C", "A"),
        (chain, "D", "D"),
        (properties, "A", "C"),
    )
]
CASES += [
    ("Diagram.subdiagram_from_objects", [diagram, objects], {})
    for diagram, objects in (
        (empty, E("FiniteSet()")),
        (chain, E("FiniteSet()")),
        (chain, E("FiniteSet(A)")),
        (chain, E("FiniteSet(A,B)")),
        (chain, E("FiniteSet(A,B,C)")),
        (properties, E("FiniteSet(A,C)")),
        (chain, E("FiniteSet(D)")),
        (chain, []),
        (chain, None),
    )
]
CASES += [
    ("CompositeMorphism.flatten", [composite, name], {})
    for name in (T("h"), T(""), None, E("x"))
]
CASES += [
    ("Morphism.compose", [g, f], {}),
    ("Morphism.compose", [f, identity_a], {}),
    ("Morphism.compose", [identity_b, f], {}),
    ("Morphism.compose", [f, g], {}),
]
