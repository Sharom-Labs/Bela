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
    The module does not cope well with discontinuities.
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy import (
        Heaviside,
        LambertW,
        sqrt,
    )
    from sympy_bela.sympy.abc import x, y
    from sympy_bela.sympy.plotting import plot

    return Heaviside, LambertW, plot, sqrt, x


@app.cell
def _(plot, x):
    plot(1/x)
    return


@app.cell
def _(plot, x):
    plot(1/x,(x, 0, 3))
    return


@app.cell
def _(Heaviside, plot, x):
    plot(Heaviside(x))
    return


@app.cell
def _(plot, sqrt, x):
    plot(sqrt(x))
    return


@app.cell
def _(plot, sqrt, x):
    plot(-sqrt(sqrt(x)),sqrt(sqrt(x)))
    return


@app.cell
def _(LambertW, plot, x):
    plot(LambertW(x))
    return


@app.cell
def _(LambertW, plot, sqrt, x):
    plot(LambertW(x), sqrt(LambertW(x)), (x, -2, 1))
    return


if __name__ == "__main__":
    app.run()
