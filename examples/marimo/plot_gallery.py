import marimo

__generated_with = "0.25.2"
app = marimo.App()


@app.cell
def _():
    import marimo as mo

    return (mo,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Beach ball
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy import (
        cos,
        pi,
        sin,
    )
    from sympy_bela.sympy.abc import x, y
    from sympy_bela.sympy.plotting import plot3d_parametric_surface

    return cos, pi, plot3d_parametric_surface, sin, x, y


@app.cell
def _(cos, pi, plot3d_parametric_surface, sin, x, y):
    p = plot3d_parametric_surface(sin(x)*sin(y), sin(x)*cos(y), cos(x), (x, 0, pi), (y, 0, 2*pi))
    return (p,)


@app.cell
def _(cos, p, sin):
    p[0].surface_color = lambda a, b : cos(4*a)*sin(2*b)

    p.show()
    return


if __name__ == "__main__":
    app.run()
