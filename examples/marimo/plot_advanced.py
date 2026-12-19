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
    ## Unevaluated Integrals
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy import (
        Integral,
        log,
        oo,
        sin,
        sqrt,
        summation,
    )
    from sympy_bela.sympy.abc import x, y
    from sympy_bela.sympy.plotting import plot

    return Integral, log, oo, plot, sin, sqrt, summation, x, y


@app.cell
def _(Integral, log, sin, sqrt, x, y):
    i = Integral(log((sin(x)**2+1)*sqrt(x**2+1)),(x,0,y))
    return (i,)


@app.cell
def _(i):
    i
    return


@app.cell
def _(i, y):
    i.evalf(subs={y:1})
    return


@app.cell
def _(i, plot, y):
    plot(i,(y, 1, 5))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Infinite Sums
    """)
    return


@app.cell
def _(oo, summation, x, y):
    s = summation(1/x**y,(x,1,oo))
    return (s,)


@app.cell
def _(s):
    s
    return


@app.cell
def _(plot, s, y):
    plot(s, (y, 2, 10))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Finite sums
    """)
    return


@app.cell
def _(plot, summation, x, y):
    p = plot(summation(1/x,(x,1,y)), (y, 2, 10))
    return (p,)


@app.cell
def _(p):
    p[0].only_integers = True

    p[0].steps = True

    p.show()
    return


if __name__ == "__main__":
    app.run()
