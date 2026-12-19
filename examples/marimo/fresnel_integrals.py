import marimo

__generated_with = "0.25.2"
app = marimo.App()


@app.cell
def _():
    import marimo as mo

    return (mo,)


@app.cell
def _():
    from numpy import pi

    return (pi,)


@app.cell
def _():
    from sympy_bela.sympy import Symbol, fresnels, fresnelc, oo, I, re, im, series, Rational, sin, cos, exp
    from sympy_bela.sympy.plotting import plot, plot_parametric
    from IPython.core.pylabtools import figsize

    return (
        Rational,
        Symbol,
        cos,
        exp,
        figsize,
        fresnelc,
        fresnels,
        im,
        plot,
        plot_parametric,
        re,
        series,
        sin,
    )


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Plot of the two Fresnel integrals $S(x)$ and $C(x)$
    """)
    return


@app.cell
def _(Symbol):
    x = Symbol("x")
    return (x,)


@app.cell
def _(fresnelc, fresnels, plot, x):
    plot(fresnels(x), fresnelc(x), (x, 0, 8))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The Cornu spiral defined as the parametric curve $u(t),v(t) := C(t), S(t)$
    """)
    return


@app.cell
def _(figsize, fresnelc, fresnels, plot_parametric, x):
    figsize(8,8)
    plot_parametric(fresnelc(x), fresnels(x))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Compute and plot the leading order behaviour around $x=0$
    """)
    return


@app.cell
def _(fresnelc, fresnels, series, x):
    ltc = series(fresnelc(x), x, n=2).removeO()
    lts = series(fresnels(x), x, n=4).removeO()
    return ltc, lts


@app.cell
def _(ltc, lts):
    lts, ltc
    return


@app.cell
def _(figsize, fresnelc, fresnels, ltc, lts, plot, x):
    figsize(4,4)
    plot(fresnels(x), lts, (x, 0, 1))
    plot(fresnelc(x), ltc, (x, 0, 1))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Compute and plot the asymptotic series expansion at $x=\infty$
    """)
    return


@app.cell
def _():
    # Series expansion at infinity is not implemented yet
    #ats = series(fresnels(x), x, oo)
    #atc = series(fresnelc(x), x, oo)
    return


@app.cell
def _(Rational, cos, pi, sin, x):
    # However we can use the well known values
    ats = Rational(1,2) - cos(pi*x**2/2)/(pi*x)
    atc = Rational(1,2) + sin(pi*x**2/2)/(pi*x)
    return atc, ats


@app.cell
def _(atc, ats, figsize, fresnelc, fresnels, plot, x):
    figsize(4,4)
    plot(fresnels(x), ats, (x, 6, 8))
    plot(fresnelc(x), atc, (x, 6, 8))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Another nice example of a parametric plot
    """)
    return


@app.cell
def _(Symbol, exp):
    alpha = Symbol("alpha")
    r = 3.0
    circ = r*exp(1.0j*alpha)
    return alpha, circ


@app.cell
def _(alpha, circ, figsize, fresnelc, im, pi, plot_parametric, re):
    figsize(8,8)
    plot_parametric(re(fresnelc(circ)), im(fresnelc(circ)), (alpha, 0, 2*pi))
    return


if __name__ == "__main__":
    app.run()
