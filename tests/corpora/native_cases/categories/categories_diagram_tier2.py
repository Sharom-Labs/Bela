"""Diagram relations on structural mapping receivers, also owned C records."""

from _native_case_types import RO, ST, E, T


def diagram(premises, conclusions=None):
    return RO(
        "types.SimpleNamespace",
        premises=premises,
        conclusions={} if conclusions is None else conclusions,
    )


CASES = [
    ("Diagram.is_subdiagram", [diagram({}), diagram({})], {}),
    ("Diagram.is_subdiagram", [diagram({T("f"): 1}), diagram({})], {}),
    ("Diagram.is_subdiagram", [diagram({T("f"): 1}), diagram({T("f"): 1})], {}),
    ("Diagram.is_subdiagram", [diagram({T("f"): 1}), diagram({T("f"): 2})], {}),
    ("Diagram.is_subdiagram", [diagram({}), diagram({T("f"): 1})], {}),
    (
        "Diagram.is_subdiagram",
        [diagram({E("x"): E("FiniteSet(1)")}), diagram({E("x"): E("FiniteSet(1)")})],
        {},
    ),
    ("Diagram.is_subdiagram", [diagram({}, {T("g"): 1}), diagram({}, {T("g"): 1})], {}),
    ("Diagram.is_subdiagram", [diagram({}, {T("g"): 1}), diagram({}, {T("g"): 2})], {}),
    ("Diagram.is_subdiagram", [diagram({}), diagram({}, {T("g"): 1})], {}),
    ("Diagram.is_subdiagram", [None, diagram({T("f"): 1})], {}),
    ("Diagram.is_subdiagram", [diagram({}), None], {}),
]

# Also exercise the portable immutable category-node codecs.


def construct(name, *args):
    return ST("_obj_construct", T("sympy.categories.baseclasses." + name), *args)


f = construct("NamedMorphism", E("A"), E("B"), T("f"))
g = construct("NamedMorphism", E("B"), E("C"), T("g"))
id_a = construct("IdentityMorphism", E("A"))
empty = construct("Diagram", [])
single = construct("Diagram", [f])
chain = construct("Diagram", [f, g])
CASES += [
    ("Diagram.is_subdiagram", [empty, single], {}),
    ("Diagram.is_subdiagram", [single, empty], {}),
    ("Diagram.is_subdiagram", [chain, single], {}),
    ("Diagram.is_subdiagram", [single, chain], {}),
    (
        "Diagram.is_subdiagram",
        [construct("Diagram", [construct("CompositeMorphism", id_a, f)]), single],
        {},
    ),
]
