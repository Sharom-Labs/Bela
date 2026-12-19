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
    #New Plotting Framework for SymPy
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Structure of the Module

    This module implements a new plotting framework for SymPy. The central class of the module is the `Plot` class that connects the data representations (subclasses of `BaseSeries`) with different plotting backends. It's not imported by default for backward compatibility with the old module.

    Then there are the `plot_*()` functions for plotting different kinds of plots and is better suited for interactive work.

    * ``plot``: Plots line plots in 2D.

    * ``plot_parametric``: Plots parametric line plots in 2D.

    * ``plot_implicit`` : Plots implicit equations and region plots in 2D

    * ``plot3d`` : Plots functions of two variables in 3D

    * ``plot3d_parametric_line``: Plots line parametric plots in 3D

    * ``plot3d_parametric_surface``   : Plots surface parametric plots of functions with two variables in 3D.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ##General examples
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy import (
        cos,
        plot_backends,
        sin,
        sqrt,
    )
    from sympy_bela.sympy.abc import x, y
    from sympy_bela.sympy.plotting import plot, plot_parametric, plot3d, plot3d_parametric_line, plot3d_parametric_surface

    return (
        cos,
        plot,
        plot3d,
        plot3d_parametric_line,
        plot3d_parametric_surface,
        plot_backends,
        plot_parametric,
        sin,
        sqrt,
        x,
        y,
    )


@app.cell
def _(plot, x):
    p = plot(x)
    return (p,)


@app.cell
def _(p):
    p # the Plot object
    return


@app.cell
def _(p):
    p[0] # one of the data series objects
    return


@app.cell
def _(p):
    p[0].label # an option of the data series
    return


@app.cell
def _(p):
    p.legend # a global option of the plot
    return


@app.cell
def _(p):
    p.legend = True

    p.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    You can plot 2D different functions in the same plot.
    """)
    return


@app.cell
def _(cos, p, plot_parametric, sin, x):
    p1 = plot_parametric(x*sin(x),x*cos(x), show=False)

    p1.extend(p) # Plot objects are just like lists.

    p1.show()
    return (p1,)


@app.cell
def _(p1):
    p1.legend = True

    p1.show()
    return


@app.cell
def _(p1):
    p1[0].line_color='r'

    p1[1].line_color='b' # a constant color

    p1.show()
    return


@app.cell
def _(p1):
    p1[0].line_color = lambda a : a # color dependent on the parameter

    p1.show()
    return


@app.cell
def _(p1):
    p1.title = 'Big title'

    p1.xlabel = 'the x axis'

    p1[1].label = 'straight line'

    p1.show()
    return


@app.cell
def _(p1):
    p1.aspect_ratio
    return


@app.cell
def _(p1):
    p1.aspect_ratio = (1,1)

    p1.xlim = (-15,20)

    p1.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Hm, `xlim` does not work in the notebook. Hopefully it works in IPython.
    """)
    return


@app.cell
def _(p1):
    p1._backend.ax.get_xlim()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Yeah, the backend got the command, but the `inline` backend does not honour it.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Adding expressions to a plot
    """)
    return


@app.cell
def _(plot, x):
    p_1 = plot(x)
    p_1
    return (p_1,)


@app.cell
def _(p_1, plot, x):
    p_1.extend(plot(x + 1, show=False))
    p_1.show()
    p_1
    return


@app.cell
def _(p_1, plot, x):
    p_1.append(plot(x + 3, x ** 2, show=False)[1])
    p_1.show()
    p_1
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Different types of plots
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ###``plot``

    The ``plot`` by default uses an recursive adaptive algorithm to plot line plots. The default depth of recursion is 12, which means the function will be sampled at a maximum of $2^{12}$ points.
    """)
    return


@app.cell
def _(plot):
    help(plot)
    return


@app.cell
def _(plot, sin, x):
    plot(sin(x**2)) # plots with adaptive sampling and default range of (-10, 10)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    You can also specify the depth of the recursion. It is also possible to disable adaptive sampling and use uniform sampling with ``nb_of_points``.
    """)
    return


@app.cell
def _(plot, sin, x):
    plot(sin(x**2), depth=7)  #specifying the depth of recursion.
    return


@app.cell
def _(plot, sin, x):
    plot(sin(x**2), adaptive=False, nb_of_points=500)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ###``plot_parametric``

    ``plot_parametric`` uses an recursive adaptive sampling algorithm to plot.
    """)
    return


@app.cell
def _(plot_parametric):
    help(plot_parametric)
    return


@app.cell
def _(cos, plot_parametric, sin, x):
    plot_parametric(cos(x), sin(x))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Multiple plots.
    """)
    return


@app.cell
def _(cos, plot_parametric, sin, x):
    plot_parametric((cos(x), sin(x)), (x, cos(x)))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We can combine parametric and line plots into a single plot.
    """)
    return


@app.cell
def _(cos, plot, plot_parametric, sin, x):
    p_2 = plot(sin(x), show=False)
    p_2.extend(plot_parametric(cos(x), sin(x), show=False))
    p_2.show()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ###``plot3d``
    """)
    return


@app.cell
def _(plot3d):
    help(plot3d)
    return


@app.cell
def _(plot3d, x, y):
    plot3d(x*y)
    return


@app.cell
def _(plot3d, x, y):
    plot3d(x*y, nb_of_points_x=100, nb_of_points_y=50)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ###``plot3_parametric_line``
    """)
    return


@app.cell
def _(plot3d_parametric_line):
    help(plot3d_parametric_line)
    return


@app.cell
def _(cos, plot3d_parametric_line, sin, x):
    plot3d_parametric_line(cos(x), sin(x), x)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ###``plot3d_parametric_surface``
    """)
    return


@app.cell
def _(plot3d_parametric_surface):
    help(plot3d_parametric_surface)
    return


@app.cell
def _(cos, plot3d_parametric_surface, sin, x, y):
    plot3d_parametric_surface(cos(x + y), sin(x - y), x - y)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Complex values

    If complex values are encountered, they are discarded while plotting.
    """)
    return


@app.cell
def _(plot, sqrt, x):
    plot(sqrt(x), (x, -5, 5))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Textplot

    There is also the textplot backend that permits plotting in the terminal.
    """)
    return


@app.cell
def _(plot, sin, x):
    pt = plot(sin(x),show=False)
    return


@app.cell
def _(plot, plot_backends, sin, x):
    pt_1 = plot(sin(x), show=False, backend=plot_backends['text'])
    return (pt_1,)


@app.cell
def _(pt_1):
    pt_1.show()
    return


if __name__ == "__main__":
    app.run()
