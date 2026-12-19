"""Laying out diagrams on a grid and drawing them with Xy-pic, as
``sympy.categories.diagram_drawing``. ``DiagramGrid``,
``XypicDiagramDrawer`` and the helpers are native (see
``bela_core::categories::grid`` and ``xypic``)."""

from sympy_bela._sympy_bela import (
    ArrowStringDescription,
    DiagramGrid,
    XypicDiagramDrawer,
    _GrowableGrid,
)

__all__ = [
    "ArrowStringDescription",
    "DiagramGrid",
    "XypicDiagramDrawer",
    "_GrowableGrid",
    "preview_diagram",
    "xypic_draw_diagram",
]


def preview_diagram(
    diagram, masked=None, diagram_format="", groups=None, output="png",
    viewer=None, euler=True, **hints,
):  # fmt: skip
    """``preview`` of ``xypic_draw_diagram(...)``."""
    from sympy_bela.printing import preview

    latex_output = xypic_draw_diagram(diagram, masked, diagram_format, groups, **hints)
    preview(latex_output, output, viewer, euler, ("xypic",))


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

from sympy_bela import _sympy_bela as _r

_r._native_install(XypicDiagramDrawer, "XypicDiagramDrawer")
xypic_draw_diagram = _r._native_function("xypic_draw_diagram", _sys.modules[__name__])
