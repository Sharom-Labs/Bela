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
    # Density operator and matrix
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy import (
        Matrix,
        S,
        init_printing,
        symbols,
    )
    from sympy_bela.sympy.physics.quantum import (
        Dagger,
        Ket,
        Operator,
        TensorProduct,
        UnitaryOperator,
        qapply,
        represent,
    )
    from sympy_bela.sympy.physics.quantum.density import (
        Density,
        entropy,
    )
    from sympy_bela.sympy.physics.quantum.spin import (
        Jx, Jy, Jz, Jplus, Jminus, J2,
        JxBra, JyBra, JzBra,
        JxKet, JyKet, JzKet,
    )
    from IPython.core.display import display_pretty

    return (
        Dagger,
        Density,
        Jy,
        Jz,
        JzKet,
        Ket,
        Matrix,
        Operator,
        S,
        TensorProduct,
        UnitaryOperator,
        display_pretty,
        entropy,
        init_printing,
        qapply,
        represent,
        symbols,
    )


@app.cell
def _(init_printing):
    init_printing()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Create n density matrix using symbolic states
    """)
    return


@app.cell
def _(Ket):
    psi = Ket('psi')
    phi = Ket('phi')
    return phi, psi


@app.cell
def _(Density, phi, psi):
    d = Density((psi,0.5),(phi,0.5)); d
    return (d,)


@app.cell
def _(d, display_pretty):
    display_pretty(d)
    return


@app.cell
def _(d):
    d.states()
    return


@app.cell
def _(d):
    d.probs()
    return


@app.cell
def _(d):
    d.doit()
    return


@app.cell
def _(Dagger, d):
    Dagger(d)
    return


@app.cell
def _(Operator):
    A = Operator('A')
    return (A,)


@app.cell
def _(A, d):
    d.apply_op(A)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Now create a density matrix using spin states
    """)
    return


@app.cell
def _(JzKet, S):
    up = JzKet(S(1)/2,S(1)/2)
    down = JzKet(S(1)/2,-S(1)/2)
    return down, up


@app.cell
def _(Density, down, up):
    d2 = Density((up,0.5),(down,0.5)); d2
    return (d2,)


@app.cell
def _(d2, represent):
    represent(d2)
    return


@app.cell
def _(Jz, d2):
    out_17 = d2.apply_op(Jz)
    out_17
    return (out_17,)


@app.cell
def _(out_17, qapply):
    qapply(out_17)
    return


@app.cell
def _(Jy, d2, qapply):
    qapply((Jy*d2).doit())
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Evaluate entropy of the density matrices
    """)
    return


@app.cell
def _(d2, entropy):
    entropy(d2)
    return


@app.cell
def _(d2, entropy, represent):
    entropy(represent(d2))
    return


@app.cell
def _(d2, entropy, represent):
    entropy(represent(d2,format="numpy"))
    return


@app.cell
def _(d2, entropy, represent):
    entropy(represent(d2,format="scipy.sparse"))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Density operators with Tensor Products as args
    """)
    return


@app.cell
def _(Density, TensorProduct, symbols):
    from sympy_bela.sympy.physics.quantum.trace import Tr
    A_1, _B, _C, _D = symbols('A B C D', commutative=False)
    _t1 = TensorProduct(A_1, _B, _C)
    d_1 = Density([_t1, 1.0])
    d_1.doit()
    t2 = TensorProduct(A_1, _B)
    t3 = TensorProduct(_C, _D)
    d_1 = Density([t2, 0.5], [t3, 0.5])
    d_1.doit()
    return Tr, t2, t3


@app.cell
def _(Density, t2, t3):
    #mixed states
    d_2 = Density([t2 + t3, 1.0])
    d_2.doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Trace operators on Density Operators with Spin States
    """)
    return


@app.cell
def _(Density, JzKet, Tr, display_pretty):
    d_3 = Density([JzKet(1, 1), 0.5], [JzKet(1, -1), 0.5])
    _t = Tr(d_3)
    display_pretty(_t)
    print(_t.doit())
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Partial Trace on Density Operators with Mixed State
    """)
    return


@app.cell
def _(Density, TensorProduct, Tr, symbols):
    A_2, _B, _C, _D = symbols('A B C D', commutative=False)
    _t1 = TensorProduct(A_2, _B, _C)
    d_4 = Density([_t1, 1.0])
    d_4.doit()
    t2_1 = TensorProduct(A_2, _B)
    t3_1 = TensorProduct(_C, _D)
    d_4 = Density([t2_1, 0.5], [t3_1, 0.5])
    tr = Tr(d_4, [1])
    tr.doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Partial Trace on Density Operators with Spin states
    """)
    return


@app.cell
def _(Density, JzKet, TensorProduct, Tr, display_pretty):
    tp1 = TensorProduct(JzKet(1, 1), JzKet(1, -1))
    d_5 = Density([tp1, 1])
    _t = Tr(d_5, [0])
    display_pretty(_t)
    display_pretty(_t.doit())
    _t = Tr(d_5, [1])
    display_pretty(_t)
    _t.doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Examples of qapply() on Density matrices with spin states
    """)
    return


@app.cell
def _(Density, JzKet, Ket, Matrix, S, UnitaryOperator, display_pretty, qapply):
    psi_1 = Ket('psi')
    phi_1 = Ket('phi')
    u = UnitaryOperator()
    d_6 = Density((psi_1, 0.5), (phi_1, 0.5))
    d_6
    display_pretty(qapply(u * d_6))
    up_1 = JzKet(S(1) / 2, S(1) / 2)
    down_1 = JzKet(S(1) / 2, -S(1) / 2)
    d_6 = Density((up_1, 0.5), (down_1, 0.5))
    _uMat = Matrix([[0, 1], [1, 0]])
    display_pretty(qapply(_uMat * d_6))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Example of qapply() on Density Matrices with qubits
    """)
    return


@app.cell
def _(Density, Matrix, display_pretty, qapply):
    from sympy_bela.sympy.physics.quantum.gate import UGate
    from sympy_bela.sympy.physics.quantum.qubit import Qubit
    _uMat = UGate((0,), Matrix([[0, 1], [1, 0]]))
    d_7 = Density([Qubit('0'), 0.5], [Qubit('1'), 0.5])
    display_pretty(d_7)
    display_pretty(qapply(_uMat * d_7))
    return


if __name__ == "__main__":
    app.run()
