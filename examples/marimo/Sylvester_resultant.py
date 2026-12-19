import marimo

__generated_with = "0.25.2"
app = marimo.App()


@app.cell
def _():
    import marimo as mo

    return (mo,)


@app.cell
def _():
    import sympy_bela.sympy as sym
    from sympy_bela.sympy.polys import subresultants_qq_zz

    sym.init_printing()
    return subresultants_qq_zz, sym


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Resultant
    ----------
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    If $p$ and $q$ are two polynomials over a commutative ring with identity which can be factored into linear factors,
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    $$p(x)= a_0 (x - r_1) (x- r_2) \dots (x - r_m) $$
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    $$q(x)=b_0 (x - s_1)(x - s_2) \dots (x - s_n)$$
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    then the resultant $R(p,q)$ of $p$ and $q$ is defined as:

    $$R(p,q)=a^n_{0}b^m_{0}\prod_{i=1}^{m}\prod_{j=1}^{n}(r_i - s_j)$$
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Since the resultant is a symmetric function of the roots of the polynomials $p$ and $q$, it can be expressed as a polynomial in the coefficients of $p$ and $q$.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    From the definition, it is clear that the resultant will equal zero if and only if $p$ and $q$ have at least one common root. Thus, the resultant becomes very useful in identifying whether common roots exist.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Sylvester's Resultant
    ---------------------

    It was proven that the determinant of the Sylvester's matrix is equal to the resultant. Assume the two polynomials:
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    -  $$p(x) = a_0 x_m + a_1 x_{m-1}+\dots+a_{m-1}x+a_m$$
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    -  $$q(x)=b_0x_n + b_1x_{n-1}+\dots+b_{n-1}x+b_n$$
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Then the Sylverster matrix in the $(m+n)\times(m+n)$ matrix:

    $$
    \left|
    \begin{array}{cccccc}
    a_{0} & a_{1} & a_{2} & \ldots & a_{m}    & 0     & \ldots &0 \\
    0     & a_{0} & a_{1} & \ldots &a_{m-1}   & a_{m} & \ldots &0 \\
    \vdots     &     \ddots & \ddots&       \ddots&         \ddots&      \ddots&       \ddots&\vdots \\
    0     & 0     & \ddots     &       \ddots&         \ddots&      \ddots&       \ddots&a_{m}\\
    b_{0} & b_{1} & b_{2} & \ldots & b_{n}    & 0    & \ldots & 0 \\
    0     & b_{0} & b_{1} & \ldots & b_{n-1}  & b_{n} & \ldots & 0\\
    \ddots     &\ddots      & \ddots&       \ddots&         \ddots&      \ddots&       \ddots&\ddots \\
    0     & 0     &      \ldots&       \ldots&         \ldots&      \ldots&       \ldots& b_{n}\\
    \end{array}
    \right| = \Delta $$
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Thus $\Delta$ is equal to the $R(p, q)$.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Example: Existence of common roots
    ------------------------------------------

    Two examples are consider here. Note that if the system has a common root we are expecting the resultant/determinant to equal to zero.
    """)
    return


@app.cell
def _(sym):
    x = sym.symbols('x')
    return (x,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    **A common root exists.**
    """)
    return


@app.cell
def _(x):
    f = x ** 2 - 5 * x + 6
    g = x ** 2 - 3 * x + 2
    return f, g


@app.cell
def _(f, g):
    f, g
    return


@app.cell
def _(f, g, subresultants_qq_zz, x):
    subresultants_qq_zz.sylvester(f, g, x)
    return


@app.cell
def _(f, g, subresultants_qq_zz, x):
    subresultants_qq_zz.sylvester(f, g, x).det()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    **A common root does not exist.**
    """)
    return


@app.cell
def _(x):
    z = x ** 2 - 7 * x + 12
    h = x ** 2 - x
    return h, z


@app.cell
def _(h, z):
    z, h
    return


@app.cell
def _(h, subresultants_qq_zz, x, z):
    matrix = subresultants_qq_zz.sylvester(z, h, x)
    matrix
    return (matrix,)


@app.cell
def _(matrix):
    matrix.det()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Example: Two variables, eliminator
    ----------

    When we have system of two variables we solve for one and the second is kept as a coefficient.Thus we can find the roots of the equations, that is why the resultant is often refeered to as the eliminator.
    """)
    return


@app.cell
def _(sym):
    y = sym.symbols('y')
    return (y,)


@app.cell
def _(x, y):
    f_1 = x ** 2 + x * y + 2 * x + y - 1
    g_1 = x ** 2 + 3 * x - y ** 2 + 2 * y - 1
    (f_1, g_1)
    return f_1, g_1


@app.cell
def _(f_1, g_1, subresultants_qq_zz, y):
    matrix_1 = subresultants_qq_zz.sylvester(f_1, g_1, y)
    return (matrix_1,)


@app.cell
def _(matrix_1):
    matrix_1
    return


@app.cell
def _(matrix_1):
    matrix_1.det().factor()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Three roots for x $\in \{-3, 0, 1\}$.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    For $x=-3$ then $y=1$.
    """)
    return


@app.cell
def _(f_1, g_1, x):
    (f_1.subs({x: -3}).factor(), g_1.subs({x: -3}).factor())
    return


@app.cell
def _(f_1, g_1, x, y):
    (f_1.subs({x: -3, y: 1}), g_1.subs({x: -3, y: 1}))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    For $x=0$ the $y=1$.
    """)
    return


@app.cell
def _(f_1, g_1, x):
    (f_1.subs({x: 0}).factor(), g_1.subs({x: 0}).factor())
    return


@app.cell
def _(f_1, g_1, x, y):
    (f_1.subs({x: 0, y: 1}), g_1.subs({x: 0, y: 1}))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    For $x=1$ then $y=-1$ is the common root,
    """)
    return


@app.cell
def _(f_1, g_1, x):
    (f_1.subs({x: 1}).factor(), g_1.subs({x: 1}).factor())
    return


@app.cell
def _(f_1, g_1, x, y):
    (f_1.subs({x: 1, y: -1}), g_1.subs({x: 1, y: -1}))
    return


@app.cell
def _(f_1, g_1, x, y):
    (f_1.subs({x: 1, y: 3}), g_1.subs({x: 1, y: 3}))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Example: Generic Case
    -----------------
    """)
    return


@app.cell
def _(sym):
    a = sym.IndexedBase("a")
    b = sym.IndexedBase("b")
    return a, b


@app.cell
def _(a, b, x):
    f_2 = a[1] * x + a[0]
    g_2 = b[2] * x ** 2 + b[1] * x + b[0]
    return f_2, g_2


@app.cell
def _(f_2, g_2, subresultants_qq_zz, x):
    matrix_2 = subresultants_qq_zz.sylvester(f_2, g_2, x)
    return (matrix_2,)


@app.cell
def _(matrix_2):
    matrix_2.det()
    return


if __name__ == "__main__":
    app.run()
