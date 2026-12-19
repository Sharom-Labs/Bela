import marimo

__generated_with = "0.25.2"
app = marimo.App()


@app.cell
def _():
    import marimo as mo

    return (mo,)


@app.cell
def _():
    from sympy_bela.sympy import symbols
    from sympy_bela.sympy.physics.quantum.trace import Tr
    from sympy_bela.sympy.matrices import Matrix
    from IPython.core.display import display_pretty
    from sympy_bela.sympy.printing.latex import (
        latex,
    )

    from sympy_bela.sympy import init_printing
    init_printing()
    return Matrix, Tr, display_pretty, latex, symbols


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ###Basic Examples
    """)
    return


@app.cell
def _(Tr, symbols):
    a, b, c, d = symbols('a b c d'); 
    A, B = symbols('A B', commutative=False)
    t = Tr(A*B)
    return (t,)


@app.cell
def _(t):
    t
    return


@app.cell
def _(latex, t):
    latex(t)
    return


@app.cell
def _(display_pretty, t):
    display_pretty(t)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Using Matrices
    """)
    return


@app.cell
def _(Matrix, Tr):
    t_1 = Tr(Matrix([[2, 3], [3, 4]]))
    return (t_1,)


@app.cell
def _(t_1):
    t_1
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Example using modules in physics.quantum
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy.physics.quantum.density import Density
    from sympy_bela.sympy.physics.quantum.spin import (
        Jx, Jy, Jz, Jplus, Jminus, J2,
        JxBra, JyBra, JzBra,
        JxKet, JyKet, JzKet,
    )

    return Density, JzKet


@app.cell
def _(Density, JzKet):
    d_1 = Density([JzKet(1, 1), 0.5], [JzKet(1, -1), 0.5])
    d_1
    return (d_1,)


@app.cell
def _(Tr, d_1):
    t_2 = Tr(d_1)
    return (t_2,)


@app.cell
def _(t_2):
    t_2
    return


@app.cell
def _(latex, t_2):
    latex(t_2)
    return


@app.cell
def _(t_2):
    t_2.doit()
    return


if __name__ == "__main__":
    app.run()
