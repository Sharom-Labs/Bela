import marimo

__generated_with = "0.25.2"
app = marimo.App()


@app.cell
def _():
    import marimo as mo

    return (mo,)


@app.cell
def _():
    from sympy_bela.sympy import (
        Ei,
        Max,
        Min,
        S,
        Symbol,
        besselj,
        cos,
        digamma,
        erf,
        exp,
        gamma,
        limit,
        log,
        loggamma,
        oo,
        pi,
        sin,
        sqrt,
        zeta,
    )

    return (
        Ei,
        Max,
        Min,
        S,
        Symbol,
        besselj,
        cos,
        digamma,
        erf,
        exp,
        gamma,
        limit,
        log,
        loggamma,
        oo,
        pi,
        sin,
        sqrt,
        zeta,
    )


@app.cell
def _(Symbol):
    x = Symbol("x")
    return (x,)


@app.cell
def _(erf, exp, limit, oo, x):
    limit(exp(x)*exp(x**2)*(erf(x+1/exp(x))-erf(x)), x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The examples here show the limit computation on exp-log expressions (from Gruntz' thesis pp. 122 to 123)
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.1
    """)
    return


@app.cell
def _(exp, x):
    out_5 = exp(x)*(exp(1/x-exp(-x))-exp(1/x))
    out_5
    return (out_5,)


@app.cell
def _(limit, oo, out_5, x):
    limit(out_5, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.2
    """)
    return


@app.cell
def _(exp, x):
    out_8 = exp(x)*(exp(1/x+exp(-x)+exp(-x**2)) - exp(1/x-exp(-exp(x))))
    out_8
    return (out_8,)


@app.cell
def _(limit, oo, out_8, x):
    limit(out_8, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.3
    """)
    return


@app.cell
def _(exp, x):
    out_11 = exp(exp(x-exp(-x))/(1-1/x)) - exp(exp(x))
    out_11
    return (out_11,)


@app.cell
def _(limit, oo, out_11, x):
    limit(out_11, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.4
    """)
    return


@app.cell
def _(exp, log, x):
    out_14 = exp(exp(exp(x)/(1-1/x))) - exp(exp(exp(x)/(1-1/x-log(x)**(-log(x)))))
    out_14
    return (out_14,)


@app.cell
def _(limit, oo, out_14, x):
    limit(out_14, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.5
    """)
    return


@app.cell
def _(exp, x):
    out_17 = exp(exp(exp(x+exp(-x)))) / exp(exp(exp(x)))
    out_17
    return (out_17,)


@app.cell
def _(limit, oo, out_17, x):
    limit(out_17, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.6
    """)
    return


@app.cell
def _(exp, x):
    out_20 = exp(exp(exp(x))) / exp(exp(exp(x-exp(-exp(x)))))
    out_20
    return (out_20,)


@app.cell
def _(limit, oo, out_20, x):
    limit(out_20, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.7
    """)
    return


@app.cell
def _(exp, x):
    out_23 = exp(exp(exp(x))) / exp(exp(exp(x-exp(-exp(exp(x))))))
    out_23
    return (out_23,)


@app.cell
def _(limit, oo, out_23, x):
    limit(out_23, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.8
    """)
    return


@app.cell
def _(exp, x):
    out_26 = exp(exp(x)) / exp(exp(x-exp(-exp(exp(x)))))
    out_26
    return (out_26,)


@app.cell
def _(limit, oo, out_26, x):
    limit(out_26, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.9
    """)
    return


@app.cell
def _(exp, log, sqrt, x):
    out_29 = log(x)**2 * exp(sqrt(log(x))*(log(log(x)))**2 * exp(sqrt(log(log(x))) * (log(log(log(x))))**3)) / sqrt(x)
    out_29
    return (out_29,)


@app.cell
def _(limit, oo, out_29, x):
    limit(out_29, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.10
    """)
    return


@app.cell
def _(exp, log, x):
    out_32 = (x*log(x)*(log(x*exp(x)-x**2))**2) / (log(log(x**2+2*exp(exp(3*x**3*log(x))))))
    out_32
    return (out_32,)


@app.cell
def _(limit, oo, out_32, x):
    limit(out_32, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.11
    """)
    return


@app.cell
def _(exp, x):
    out_35 = (exp(x*exp(-x)/(exp(-x)+exp(-2*x**2/(x+1)))) - exp(x))/x
    out_35
    return (out_35,)


@app.cell
def _(limit, oo, out_35, x):
    limit(out_35, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.12
    """)
    return


@app.cell
def _(x):
    out_38 = (3**x + 5**x)**(1/x)
    out_38
    return (out_38,)


@app.cell
def _(limit, oo, out_38, x):
    limit(out_38, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.13
    """)
    return


@app.cell
def _(log, x):
    out_41 = x/log(x**(log(x**(log(2)/log(x)))))
    out_41
    return (out_41,)


@app.cell
def _(limit, oo, out_41, x):
    limit(out_41, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.14
    """)
    return


@app.cell
def _(exp, log, x):
    out_44 = exp(exp(2*log(x**5+x)*log(log(x)))) / exp(exp(10*log(x)*log(log(x))))
    out_44
    return (out_44,)


@app.cell
def _(limit, oo, out_44, x):
    limit(out_44, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.15
    """)
    return


@app.cell
def _(S, exp, log, x):
    out_47 = 4*exp(exp(S(5)/2*x**(-S(5)/7)+ S(21)/8*x**(S(6)/11)+2*x**(-8)+S(54)/17*x**(S(49)/45) ))**8 / (9*log(log(-log(S(4)/3*x**(-S(5)/14))))**(S(7)/6))
    out_47
    return (out_47,)


@app.cell
def _(limit, oo, out_47, x):
    limit(out_47, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.16
    """)
    return


@app.cell
def _(exp, x):
    out_50 = (exp(4*x*exp(-x)/(1/exp(x)+1/exp(2*x**2/(x+1)))) - exp(x)) / exp(x)**4
    out_50
    return (out_50,)


@app.cell
def _(limit, oo, out_50, x):
    limit(out_50, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.17
    """)
    return


@app.cell
def _(exp, x):
    out_53 = exp(x*exp(-x)/(exp(-x)+exp(-2*x**2/(x+1))))/exp(x)
    out_53
    return (out_53,)


@app.cell
def _(limit, oo, out_53, x):
    limit(out_53, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.18
    """)
    return


@app.cell
def _(exp, x):
    out_56 = (exp(exp(-x/(1+exp(-x))))*exp(-x/(1+exp(-x/(1+exp(-x)))))*exp(exp(-x+exp(-x/(1+exp(-x)))))) / (exp(-x/(1+exp(-x))))**2 - exp(x) + x
    out_56
    return (out_56,)


@app.cell
def _(limit, oo, out_56, x):
    limit(out_56, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.19
    """)
    return


@app.cell
def _(log, x):
    out_59 = log(x)*(log(log(x)+log(log(x))) - log(log(x))) / (log(log(x)+log(log(log(x)))))
    out_59
    return (out_59,)


@app.cell
def _(limit, oo, out_59, x):
    limit(out_59, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.20
    """)
    return


@app.cell
def _(exp, log, x):
    out_62 = exp((log(log(x+exp(log(x)*log(log(x)))))) / (log(log(log(exp(x)+x+log(x))))))
    out_62
    return (out_62,)


@app.cell
def _(limit, oo, out_62, x):
    limit(out_62, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The following examples show limit computation on special functions (from Gruntz' thesis p. 126)
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.21
    """)
    return


@app.cell
def _(exp, sin, x):
    out_66 = exp(x)*(sin(1/x+exp(-x))-sin(1/x+exp(-x**2)))
    out_66
    return (out_66,)


@app.cell
def _(limit, oo, out_66, x):
    limit(out_66, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.22
    """)
    return


@app.cell
def _(exp, sin, x):
    out_69 = exp(exp(x)) * (exp(sin(1/x+exp(-exp(x)))) - exp(sin(1/x)))
    out_69
    return (out_69,)


@app.cell
def _(limit, oo, out_69, x):
    limit(out_69, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.23
    """)
    return


@app.cell
def _(erf, exp, x):
    out_72 = (erf(x-exp(-exp(x))) - erf(x)) * exp(exp(x)) * exp(x**2)
    out_72
    return (out_72,)


@app.cell
def _(limit, oo, out_72, x):
    limit(out_72, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.24
    """)
    return


@app.cell
def _(Ei, exp, x):
    out_75 = (Ei(x-exp(-exp(x))) - Ei(x)) *exp(-x)*exp(exp(x))*x
    out_75
    return (out_75,)


@app.cell
def _(limit, oo, out_75, x):
    limit(out_75, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.25
    """)
    return


@app.cell
def _(exp, log, x, zeta):
    exp((log(2)+1)*x) * (zeta(x+exp(-x)) - zeta(x))
    return


@app.cell
def _():
    #limit(_, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.26
    """)
    return


@app.cell
def _(exp, gamma, x):
    out_81 = exp(x)*(gamma(x+exp(-x)) - gamma(x))
    out_81
    return (out_81,)


@app.cell
def _(limit, oo, out_81, x):
    limit(out_81, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.27
    """)
    return


@app.cell
def _(exp, gamma, x):
    exp(gamma(x-exp(-x))*exp(1/x)) - exp(gamma(x))
    return


@app.cell
def _():
    #limit(_, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.28
    """)
    return


@app.cell
def _(gamma, log, x):
    out_87 = (gamma(x+1/gamma(x)) - gamma(x)) / log(x)
    out_87
    return (out_87,)


@app.cell
def _(limit, oo, out_87, x):
    limit(out_87, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.29
    """)
    return


@app.cell
def _(gamma, log, x):
    out_90 = x * (gamma(x-1/gamma(x)) - gamma(x) + log(x))
    out_90
    return (out_90,)


@app.cell
def _(limit, oo, out_90, x):
    limit(out_90, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.30
    """)
    return


@app.cell
def _(cos, gamma, log, x):
    out_93 = ((gamma(x+1/gamma(x)) - gamma(x))/log(x) - cos(1/x))*x*log(x)
    out_93
    return (out_93,)


@app.cell
def _(limit, oo, out_93, x):
    limit(out_93, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.31
    """)
    return


@app.cell
def _(S, exp, gamma, pi, sqrt, x):
    out_96 = gamma(x+1)/sqrt(2*pi) - exp(-x)*(x**(x+S(1)/2) + x**(x-S(1)/2)/12)
    out_96
    return (out_96,)


@app.cell
def _(limit, oo, out_96, x):
    limit(out_96, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.32
    """)
    return


@app.cell
def _(exp, gamma, log, x):
    out_99 = log(gamma(gamma(x)))/exp(x)
    out_99
    return (out_99,)


@app.cell
def _(limit, oo, out_99, x):
    limit(out_99, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.33
    """)
    return


@app.cell
def _(digamma, exp, x):
    out_102 = exp(exp(digamma(digamma(x))))/x
    out_102
    return (out_102,)


@app.cell
def _(limit, oo, out_102, x):
    limit(out_102, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.34
    """)
    return


@app.cell
def _(digamma, exp, log, x):
    out_105 = exp(exp(digamma(log(x))))/x
    out_105
    return (out_105,)


@app.cell
def _(limit, oo, out_105, x):
    limit(out_105, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.35
    """)
    return


@app.cell
def _(digamma, exp, x):
    exp(exp(exp(digamma(digamma(digamma(x))))))/x
    return


@app.cell
def _():
    # SymPy 1.14 runs this limit for many minutes (bela too), so it is
    # left out here: limit(_, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.36
    """)
    return


@app.cell
def _(besselj, exp, log, sqrt, x):
    besselj(2,x)*exp(x*(2*log(2+sqrt(3))-sqrt(3)))*sqrt(x)
    return


@app.cell
def _():
    #limit(_, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Eqn 8.37
    """)
    return


@app.cell
def _(Max, Min, exp, log, x):
    Max(x, exp(x))/log(Min(exp(-x), exp(-exp(x))))
    return


@app.cell
def _():
    #limit(_, x, oo)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Some other examples
    """)
    return


@app.cell
def _(digamma, x):
    out_117 = digamma(digamma(digamma(x)))
    out_117
    return (out_117,)


@app.cell
def _(limit, oo, out_117, x):
    limit(out_117, x, oo)
    return


@app.cell
def _(loggamma, x):
    out_119 = loggamma(loggamma(x))
    out_119
    return (out_119,)


@app.cell
def _(limit, oo, out_119, x):
    limit(out_119, x, oo)
    return


if __name__ == "__main__":
    app.run()
