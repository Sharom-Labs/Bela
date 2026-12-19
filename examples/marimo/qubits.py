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
    import sympy_bela.sympy.printing.latex  # nothing used from *
    import sympy_bela.sympy.physics.quantum.cartesian  # nothing used from *
    from sympy_bela.sympy.physics.quantum.qubit import Qubit
    from sympy_bela.sympy.physics.quantum.density import Density
    from sympy_bela.sympy import init_printing
    #TODO: Add examples of simple qubit usage
    init_printing()
    return Density, Qubit, Tr, display_pretty


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Examples of Tr operations on Qubits
    """)
    return


@app.cell
def _(Density, Qubit, Tr, display_pretty):
    q1 = Qubit('10110')
    q2 = Qubit('01010')
    _d = Density([q1, 0.6], [q2, 0.4])
    _t = Tr(_d, [0])
    # Trace one bit 
    display_pretty(_t.doit())
    _t = Tr(_d, [2, 1, 3])
    # Partial trace of 3 qubits
    # the 0th bit is the right-most bit
    display_pretty(_t.doit())
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Partial Tr of mixed state
    """)
    return


@app.cell
def _(Density, Qubit, Tr, display_pretty):
    from sympy_bela.sympy import sqrt
    q = 1 / sqrt(2) * (Qubit('00') + Qubit('11'))
    _d = Density([q, 1.0])
    _t = Tr(_d, [0])
    display_pretty(_t.doit())
    return


if __name__ == "__main__":
    app.run()
