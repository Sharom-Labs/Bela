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
    from sympy_bela.sympy.polys.multivariate_resultants import MacaulayResultant

    sym.init_printing()
    return MacaulayResultant, sym


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Macaulay Resultant
    ------------------
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The Macauly resultant is a multivariate resultant. It is used for calculating the resultant of $n$ polynomials
    in $n$ variables. The Macaulay resultant is calculated as the determinant of two matrices,

    $$R = \frac{\text{det}(A)}{\text{det}(M)}.$$
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Matrix $A$
    -----------
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    There are a number of steps needed to construct matrix $A$. Let us consider an example from https://dl.acm.org/citation.cfm?id=550525 to
    show the construction.
    """)
    return


@app.cell
def _(sym):
    x, y, z = sym.symbols('x, y, z')
    return x, y, z


@app.cell
def _(sym):
    a_1_1, a_1_2, a_1_3, a_2_2, a_2_3, a_3_3 = sym.symbols('a_1_1, a_1_2, a_1_3, a_2_2, a_2_3, a_3_3')
    b_1_1, b_1_2, b_1_3, b_2_2, b_2_3, b_3_3 = sym.symbols('b_1_1, b_1_2, b_1_3, b_2_2, b_2_3, b_3_3')
    c_1, c_2, c_3 = sym.symbols('c_1, c_2, c_3')
    return (
        a_1_1,
        a_1_2,
        a_1_3,
        a_2_2,
        a_2_3,
        a_3_3,
        b_1_1,
        b_1_2,
        b_1_3,
        b_2_2,
        b_2_3,
        b_3_3,
        c_1,
        c_2,
        c_3,
    )


@app.cell
def _(x, y, z):
    variables = [x, y, z]
    return (variables,)


@app.cell
def _(a_1_1, a_1_2, a_1_3, a_2_2, a_2_3, a_3_3, x, y, z):
    f_1 = a_1_1 * x ** 2 + a_1_2 * x * y + a_1_3 * x * z + a_2_2 * y ** 2 + a_2_3 * y * z + a_3_3 * z ** 2
    return (f_1,)


@app.cell
def _(b_1_1, b_1_2, b_1_3, b_2_2, b_2_3, b_3_3, x, y, z):
    f_2 = b_1_1 * x ** 2 + b_1_2 * x * y + b_1_3 * x * z + b_2_2 * y ** 2 + b_2_3 * y * z + b_3_3 * z ** 2
    return (f_2,)


@app.cell
def _(c_1, c_2, c_3, x, y, z):
    f_3 = c_1 * x + c_2 * y + c_3 * z
    return (f_3,)


@app.cell
def _(MacaulayResultant, f_1, f_2, f_3, variables):
    polynomials = [f_1, f_2, f_3]
    mac = MacaulayResultant(polynomials, variables)
    return (mac,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    **Step 1** Calculated $d_i$ for $i \in n$.
    """)
    return


@app.cell
def _(mac):
    mac.degrees
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    **Step 2.** Get $d_M$.
    """)
    return


@app.cell
def _(mac):
    mac.degree_m
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    **Step 3.** All monomials of degree $d_M$ and size of set.
    """)
    return


@app.cell
def _(mac):
    mac.get_monomials_of_certain_degree(mac.degree_m)
    return


@app.cell
def _(mac):
    mac.monomial_set
    return


@app.cell
def _(mac):
    mac.monomials_size
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    These are the columns of matrix $A$.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    **Step 4** Get rows and fill matrix.
    """)
    return


@app.cell
def _(mac):
    mac.get_row_coefficients()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Each list is being multiplied by polynomials $f_1$, $f_2$ and $f_3$ equivalently. Then we fill the matrix
    based on the coefficient of the monomials in the columns.
    """)
    return


@app.cell
def _(mac):
    matrix = mac.get_matrix()
    matrix
    return (matrix,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Matrix $M$
    -----------
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Columns that are non reduced are kept. The rows which contain one if the $a_i$s is dropoed.
    $a_i$s are the coefficients of $x_i ^ {d_i}$.
    """)
    return


@app.cell
def _(mac, matrix):
    mac.get_submatrix(matrix)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Second example
    -----------------
    This is from: http://isc.tamu.edu/resources/preprints/1996/1996-02.pdf
    """)
    return


@app.cell
def _(sym):
    x_1, y_1, z_1 = sym.symbols('x, y, z')
    return x_1, y_1, z_1


@app.cell
def _(sym):
    a_0, a_1, a_2 = sym.symbols('a_0, a_1, a_2')
    b_0, b_1, b_2 = sym.symbols('b_0, b_1, b_2')
    c_0, c_1_1, c_2_1, c_3_1, c_4 = sym.symbols('c_0, c_1, c_2, c_3, c_4')
    return a_0, a_1, a_2, b_0, b_1, b_2, c_0, c_1_1, c_2_1, c_3_1, c_4


@app.cell
def _(
    a_0,
    a_1,
    a_2,
    b_0,
    b_1,
    b_2,
    c_0,
    c_1_1,
    c_2_1,
    c_3_1,
    c_4,
    x_1,
    y_1,
    z_1,
):
    f = a_0 * y_1 - a_1 * x_1 + a_2 * z_1
    g = b_1 * x_1 ** 2 + b_0 * y_1 ** 2 - b_2 * z_1 ** 2
    h = c_0 * y_1 - c_1_1 * x_1 ** 3 + c_2_1 * x_1 ** 2 * z_1 - c_3_1 * x_1 * z_1 ** 2 + c_4 * z_1 ** 3
    return f, g, h


@app.cell
def _(f, g, h):
    polynomials_1 = [f, g, h]
    return (polynomials_1,)


@app.cell
def _(MacaulayResultant, polynomials_1, x_1, y_1, z_1):
    mac_1 = MacaulayResultant(polynomials_1, variables=[x_1, y_1, z_1])
    return (mac_1,)


@app.cell
def _(mac_1):
    mac_1.degrees
    return


@app.cell
def _(mac_1):
    mac_1.degree_m
    return


@app.cell
def _(mac_1):
    mac_1.get_monomials_of_certain_degree(mac_1.degree_m)
    return


@app.cell
def _(mac_1):
    mac_1.get_size()
    return


@app.cell
def _(mac_1):
    mac_1.monomial_set
    return


@app.cell
def _(mac_1):
    mac_1.get_row_coefficients()
    return


@app.cell
def _(mac_1):
    matrix_1 = mac_1.get_matrix()
    matrix_1
    return (matrix_1,)


@app.cell
def _(matrix_1):
    matrix_1.shape
    return


@app.cell
def _(mac_1):
    mac_1.get_submatrix(mac_1.get_matrix())
    return


if __name__ == "__main__":
    app.run()
