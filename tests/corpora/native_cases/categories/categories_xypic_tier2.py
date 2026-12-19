"""Xy-pic drawing on real category nodes and owned C grid/drawer instances."""

from _native_case_types import ST, E, T


def construct(name, *args):
    return ST("_obj_construct", T("sympy.categories." + name), *args)


def morphism(domain, codomain, name):
    return construct("baseclasses.NamedMorphism", E(domain), E(codomain), T(name))


def diagram(*morphisms):
    return construct("baseclasses.Diagram", list(morphisms))


f = morphism("A", "B", "f")
g = morphism("B", "C", "g")
h = morphism("A", "C", "h")
empty = diagram()
chain = diagram(f, g)
triangle = diagram(f, g, h)
drawer = construct("diagram_drawing.XypicDiagramDrawer")

CASES = [
    ("xypic_draw_diagram", [empty], {}),
    ("xypic_draw_diagram", [diagram(f)], {}),
    ("xypic_draw_diagram", [chain], {}),
    ("xypic_draw_diagram", [triangle], {}),
    ("xypic_draw_diagram", [chain, [f], T("@+1cm")], {}),
    ("xypic_draw_diagram", [chain], {"layout": T("sequential"), "transpose": True}),
    ("xypic_draw_diagram", [triangle], {"transpose": True}),
    ("xypic_draw_diagram", [chain, None, 3], {}),
    ("xypic_draw_diagram", [chain, None, None], {}),
    ("xypic_draw_diagram", [diagram(morphism("A", "A", "loop"))], {}),
    ("xypic_draw_diagram", [diagram(f, morphism("A", "B", "other"))], {}),
]
for d in (diagram(f), chain, triangle):
    CASES.append(
        (
            "XypicDiagramDrawer.draw",
            [drawer, d, construct("diagram_drawing.DiagramGrid", d)],
            {},
        )
    )
CASES.append(
    (
        "XypicDiagramDrawer.draw",
        [drawer, chain, construct("diagram_drawing.DiagramGrid", chain), [f]],
        {},
    )
)
