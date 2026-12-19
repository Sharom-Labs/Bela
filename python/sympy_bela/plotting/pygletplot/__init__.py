"""SymPy's ``sympy.plotting.pygletplot``: the interactive pyglet plot.

Only the entry point exists: like SymPy's, it needs pyglet, and the pyglet
window itself is not ported.
"""

__all__ = ["PygletPlot"]


def PygletPlot(*args, **kwargs):
    import pyglet  # noqa: F401 - SymPy's PygletPlot requires pyglet

    raise NotImplementedError("PygletPlot is not supported by bela.")
