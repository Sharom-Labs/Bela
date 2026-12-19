"""Source documentation for portable category construction codecs."""

PRIVATE_FUNCTIONS = {
    "sympy.categories.baseclasses": (
        "IdentityMorphism.__new__",
        "NamedMorphism.__new__",
        "CompositeMorphism.__new__",
        "Diagram.__new__",
    ),
    "sympy.categories.diagram_drawing": (
        "XypicDiagramDrawer.__init__",
        "ArrowStringDescription.__init__",
        "DiagramGrid.__init__",
        "DiagramGrid.__getitem__",
    ),
}

DOC_ALIASES = {
    "sympy_bela._probes.category_identity_new": "sympy.categories.baseclasses.IdentityMorphism.__new__",
    "sympy_bela._probes.category_named_new": "sympy.categories.baseclasses.NamedMorphism.__new__",
    "sympy_bela._probes.category_composite_new": "sympy.categories.baseclasses.CompositeMorphism.__new__",
    "sympy_bela._probes.category_diagram_new": "sympy.categories.baseclasses.Diagram.__new__",
    "sympy_bela._probes.xypic_drawer_new": "sympy.categories.diagram_drawing.XypicDiagramDrawer.__init__",
    "sympy_bela._probes.xypic_arrow_new": "sympy.categories.diagram_drawing.ArrowStringDescription.__init__",
    "sympy_bela._probes.xypic_grid_new": "sympy.categories.diagram_drawing.DiagramGrid.__init__",
    "sympy_bela._probes.xypic_grid_getitem": "sympy.categories.diagram_drawing.DiagramGrid.__getitem__",
}
