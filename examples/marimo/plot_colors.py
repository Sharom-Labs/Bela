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
    #Coloring
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Cartesian Line Plot
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy import (
        cos,
        pi,
        sin,
        sqrt,
    )
    from sympy_bela.sympy.abc import x, y
    from sympy_bela.sympy.plotting import plot, plot_parametric, plot3d, plot3d_parametric_line, plot3d_parametric_surface

    return (
        cos,
        pi,
        plot,
        plot3d,
        plot3d_parametric_line,
        plot3d_parametric_surface,
        plot_parametric,
        sin,
        sqrt,
        x,
        y,
    )


@app.cell
def _(plot, sin, x):
    p = plot(sin(x))
    return (p,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    If the `line_color` aesthetic is a function of arity 1 then the coloring is a function of the x value of a point.
    """)
    return


@app.cell
def _(p):
    p[0].line_color = lambda a : a

    p.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    If the arity is 2 then the coloring is a function of both coordinates.
    """)
    return


@app.cell
def _(p):
    p[0].line_color = lambda a, b : b

    p.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Parametric Lines
    """)
    return


@app.cell
def _(cos, plot_parametric, sin, x):
    p_1 = plot_parametric(x * sin(x), x * cos(x), (x, 0, 10))
    return (p_1,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    If the arity is 1 the coloring depends on the parameter.
    """)
    return


@app.cell
def _(p_1):
    p_1[0].line_color = lambda a: a
    p_1.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    For arity 2 the coloring depends on coordinates.
    """)
    return


@app.cell
def _(p_1):
    p_1[0].line_color = lambda a, b: a
    p_1.show()
    return


@app.cell
def _(p_1):
    p_1[0].line_color = lambda a, b: b
    p_1.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### 3D Parametric line
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Arity 1 - the first parameter. Arity 2 or 3 - the first two coordinates or all coordinates.
    """)
    return


@app.cell
def _(cos, pi, plot3d_parametric_line, sin, x):
    p_2 = plot3d_parametric_line(sin(x) + 0.1 * sin(x) * cos(7 * x), cos(x) + 0.1 * cos(x) * cos(7 * x), 0.1 * sin(7 * x), (x, 0, 2 * pi))
    return (p_2,)


@app.cell
def _(p_2, sin):
    p_2[0].line_color = lambda a: sin(4 * a)
    p_2.show()
    return


@app.cell
def _(p_2):
    p_2[0].line_color = lambda a, b: b
    p_2.show()
    return


@app.cell
def _(p_2):
    p_2[0].line_color = lambda a, b, c: c
    p_2.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Cartesian Surface Plot
    """)
    return


@app.cell
def _(pi, plot3d, sin, x, y):
    p_3 = plot3d(sin(x) * y, (x, 0, 6 * pi), (y, -5, 5))
    return (p_3,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Arity 1, 2 or 3 for first, the two first or all coordinates.
    """)
    return


@app.cell
def _(p_3):
    p_3[0].surface_color = lambda a: a
    p_3.show()
    return


@app.cell
def _(p_3):
    p_3[0].surface_color = lambda a, b: b
    p_3.show()
    return


@app.cell
def _(p_3):
    p_3[0].surface_color = lambda a, b, c: c
    p_3.show()
    return


@app.cell
def _(p_3, pi, sqrt):
    p_3[0].surface_color = lambda a, b, c: sqrt((a - 3 * pi) ** 2 + b ** 2)
    p_3.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Parametric surface plots
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Arity 1 or 2 - first or both parameters.
    """)
    return


@app.cell
def _(cos, plot3d_parametric_surface, sin, x, y):
    p_4 = plot3d_parametric_surface(x * cos(4 * y), x * sin(4 * y), y, (x, -1, 1), (y, -1, 1))
    return (p_4,)


@app.cell
def _(p_4):
    p_4[0].surface_color = lambda a: a
    p_4.show()
    return


@app.cell
def _(p_4):
    p_4[0].surface_color = lambda a, b: a * b
    p_4.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Arrity of 3 will color by coordinates.
    """)
    return


@app.cell
def _(p_4, sqrt):
    p_4[0].surface_color = lambda a, b, c: sqrt(a ** 2 + b ** 2 + c ** 2)
    p_4.show()
    return


if __name__ == "__main__":
    app.run()
