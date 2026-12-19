"""Category theory, as ``sympy.categories``: categories, morphisms,
diagrams, and the layout and Xy-pic drawing of diagrams. Functors are not
implemented (nor are they in SymPy).

The general reference work SymPy follows is [JoyOfCats] J. Adamek, H.
Herrlich, G. E. Strecker: Abstract and Concrete Categories. The Joy of
Cats.
"""

from sympy_bela.categories.baseclasses import (
    Category,
    CompositeMorphism,
    Diagram,
    IdentityMorphism,
    Morphism,
    NamedMorphism,
    Object,
)
from sympy_bela.categories.diagram_drawing import (
    DiagramGrid,
    XypicDiagramDrawer,
    preview_diagram,
    xypic_draw_diagram,
)

__all__ = [
    "Category",
    "CompositeMorphism",
    "Diagram",
    "DiagramGrid",
    "IdentityMorphism",
    "Morphism",
    "NamedMorphism",
    "Object",
    "XypicDiagramDrawer",
    "preview_diagram",
    "xypic_draw_diagram",
]
