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
    The Bezout matrix is a special square matrix associated with two polynomials, introduced by Sylvester (1853) and Cayley (1857) and named after Étienne Bézout. Bézoutian may also refer to the determinant of this matrix, which is equal to the resultant of the two polynomials.

    The entries of Bezout matrix are bilinear functions of coefficients of the given polynomials. The Bezout formulation has gone over different generalizations. The most common one is the Cayley.. Cayley's matrix is given by,
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    $$ \left|
    \begin{array}{cc}
    p(x) & q(x)\\
    p(a)& q(a)
    \end{array}
    \right| = \Delta(x, a)$$
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    where $\Delta(x, a)$ is the determinant.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We have the polynomial:

    $$ \delta(x, a) = \frac{\Delta(x,a)}{x-a}$$

    The matrix is then constructed from the coefficients of polynomial $\alpha$. Each coefficient is viewed as a polynomial of $x_1,..., x_n$.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The Bezout matrix is highly related to the Sylvester matrix and the greatest common divisor of polynomials. Unlike in Sylvester's formulation, where the resultant of $p$ and $q$ is the determinant of an $(m + n) \times (m + n)$ matrix, in the Cayley formulation, the resultant is obtained
    as the determinant of a $n \times n$ matrix.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Example: Generic example
    ------------------------
    """)
    return


@app.cell
def _(sym):
    b_3, b_2, b_1, b_0 = sym.symbols("b_3, b_2, b_1, b_0")
    x = sym.symbols('x')
    return b_0, b_1, b_2, x


@app.cell
def _(sym):
    b = sym.IndexedBase("b")
    return


@app.cell
def _(b_0, b_1, b_2, sym, x):
    p = b_2 * x ** 2 + b_1 * x + b_0
    q = sym.diff(p, x)
    return p, q


@app.cell
def _(p, q, subresultants_qq_zz, x):
    subresultants_qq_zz.bezout(p, q, x)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Example: Existence of common roots
    ------------------------------------------

    Note that if the system has a common root we are expecting the resultant/determinant to equal to zero.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    **A commot root exists.**
    """)
    return


@app.cell
def _(x):
    # example one
    p_4 = x ** 3 + 1
    q_1 = x + 1
    return p_4, q_1


@app.cell
def _(p_4, q_1, subresultants_qq_zz, x):
    subresultants_qq_zz.bezout(p_4, q_1, x)
    return


@app.cell
def _(p_4, q_1, subresultants_qq_zz, x):
    subresultants_qq_zz.bezout(p_4, q_1, x).det()
    return


@app.cell
def _(x):
    # example two
    p_5 = x ** 2 - 5 * x + 6
    q_2 = x ** 2 - 3 * x + 2
    return p_5, q_2


@app.cell
def _(p_5, q_2, subresultants_qq_zz, x):
    subresultants_qq_zz.bezout(p_5, q_2, x)
    return


@app.cell
def _(p_5, q_2, subresultants_qq_zz, x):
    subresultants_qq_zz.bezout(p_5, q_2, x).det()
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
def _(h, subresultants_qq_zz, x, z):
    subresultants_qq_zz.bezout(z, h, x).det()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Dixon's Resultant
    -----------------

    Dixon (1908) showed how to extend this formulation to $m = 3$ polynomials in $n = 2$ variables.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    In a similar manner but this time,

    $$ \left|
    \begin{array}{cc}
    p(x, y) & q(x, y) & h(x, y) \cr
    p(a, y) & q(a, y) & h(b, y) \cr
    p(a, b) & q(a, b) & h(a, b) \cr
    \end{array}
    \right| = \Delta(x, y, \alpha, \beta)$$

    where $\Delta(x, y, \alpha, \beta)$ is the determinant.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Thus, we have the polynomial:

    $$ \delta(x,y, \alpha, \beta) = \frac{\Delta(x, y, \alpha, \beta)}{(x-\alpha)(y - \beta)}$$
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy.polys.multivariate_resultants import DixonResultant

    return (DixonResultant,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Example: Generic example of Dixon $(n=2, m=3)$
    ---------------------------------------------------
    """)
    return


@app.cell
def _(sym):
    a_1, a_2, b_1_1, b_2_1, u_1, u_2, u_3 = sym.symbols('a_1, a_2, b_1, b_2, u_1, u_2, u_3')
    return a_1, a_2, b_1_1, b_2_1, u_1, u_2, u_3


@app.cell
def _(sym):
    y = sym.symbols('y')
    return (y,)


@app.cell
def _(a_1, a_2, b_1_1, b_2_1, u_1, u_2, u_3, x, y):
    p_6 = a_1 * x ** 2 * y ** 2 + a_2 * x ** 2
    q_3 = b_1_1 * x ** 2 * y ** 2 + b_2_1 * y ** 2
    h_1 = u_1 * x + u_2 * y + u_3
    return h_1, p_6, q_3


@app.cell
def _(DixonResultant, h_1, p_6, q_3, x, y):
    dixon = DixonResultant(variables=[x, y], polynomials=[p_6, q_3, h_1])
    return (dixon,)


@app.cell
def _(dixon):
    poly = dixon.get_dixon_polynomial()
    return (poly,)


@app.cell
def _(poly):
    poly
    return


@app.cell
def _(dixon, poly):
    matrix = dixon.get_dixon_matrix(poly)
    return (matrix,)


@app.cell
def _(matrix):
    matrix
    return


@app.cell
def _(matrix):
    matrix.det().factor()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Dixon's General Case
    --------------------
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    [Yang et al.](https://rd.springer.com/chapter/10.1007/3-540-63104-6_11) generalized the Dixon resultant method of three polynomials with two variables to the system of $n+1$ polynomials with $n$ variables.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Example: Numerical example
    --------------------
    """)
    return


@app.cell
def _(x, y):
    p_7 = x + y
    q_4 = x ** 2 + y ** 3
    h_2 = x ** 2 + y
    return h_2, p_7, q_4


@app.cell
def _(DixonResultant, h_2, p_7, q_4, x, y):
    dixon_1 = DixonResultant([p_7, q_4, h_2], (x, y))
    return (dixon_1,)


@app.cell
def _(dixon_1):
    poly_1 = dixon_1.get_dixon_polynomial()
    poly_1.simplify()
    return (poly_1,)


@app.cell
def _(dixon_1, poly_1):
    matrix_1 = dixon_1.get_dixon_matrix(polynomial=poly_1)
    matrix_1
    return (matrix_1,)


@app.cell
def _(matrix_1):
    matrix_1.det()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Example: Generic example
    ---------
    """)
    return


@app.cell
def _(sym):
    a, b_4, c = sym.symbols('a, b, c')
    return a, b_4, c


@app.cell
def _(a, b_4, c, x, y):
    p_1 = a * x ** 2 + b_4 * x * y + (b_4 + c - a) * x + a * y + 3 * (c - 1)
    p_2 = 2 * a ** 2 * x ** 2 + 2 * a * b_4 * x * y + a * b_4 * y + b_4 ** 3
    p_3 = 4 * (a - b_4) * x + c * (a + b_4) * y + 4 * a * b_4
    return p_1, p_2, p_3


@app.cell
def _(p_1, p_2, p_3):
    polynomials = [p_1, p_2, p_3]
    return (polynomials,)


@app.cell
def _(DixonResultant, polynomials, x, y):
    dixon_2 = DixonResultant(polynomials, [x, y])
    return (dixon_2,)


@app.cell
def _(dixon_2):
    poly_2 = dixon_2.get_dixon_polynomial()
    return (poly_2,)


@app.cell
def _(poly_2):
    size = len(poly_2.monoms())
    size
    return


@app.cell
def _(dixon_2, poly_2):
    matrix_2 = dixon_2.get_dixon_matrix(poly_2)
    matrix_2
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Example:
    --------------------------------------------------------------------------------------------------
    **From [Dixon resultant’s solution of systems of geodetic polynomial equations](https://rd.springer.com/content/pdf/10.1007%2Fs00190-007-0199-0.pdf)**
    """)
    return


@app.cell
def _(sym):
    z_1 = sym.symbols('z')
    return (z_1,)


@app.cell
def _(x, y, z_1):
    f = x ** 2 + y ** 2 - 1 + z_1 * 0
    g = x ** 2 + z_1 ** 2 - 1 + y * 0
    h_3 = y ** 2 + z_1 ** 2 - 1
    return f, g, h_3


@app.cell
def _(DixonResultant, f, g, h_3, y, z_1):
    dixon_3 = DixonResultant([f, g, h_3], [y, z_1])
    return (dixon_3,)


@app.cell
def _(dixon_3):
    poly_3 = dixon_3.get_dixon_polynomial()
    return (poly_3,)


@app.cell
def _(dixon_3, poly_3):
    matrix_3 = dixon_3.get_dixon_matrix(poly_3)
    matrix_3
    return (matrix_3,)


@app.cell
def _(matrix_3):
    matrix_3.det()
    return


if __name__ == "__main__":
    app.run()
