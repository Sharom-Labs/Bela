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
        S,
        init_printing,
        sqrt,
    )
    from sympy_bela.sympy.physics.quantum import (
        Dagger,
        represent,
    )
    from sympy_bela.sympy.physics.quantum.density import (
        Density,
        fidelity,
    )
    from sympy_bela.sympy.physics.quantum.spin import (
        Jx, Jy, Jz, Jplus, Jminus, J2,
        JxBra, JyBra, JzBra,
        JxKet, JyKet, JzKet,
    )
    from IPython.core.display import display_pretty
    import sympy_bela.sympy.physics.quantum.operator  # nothing used from *

    init_printing()
    return Dagger, Density, JzKet, S, display_pretty, fidelity, represent, sqrt


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ##Fidelity using some kets
    """)
    return


@app.cell
def _(Dagger, Density, JzKet, S, display_pretty, fidelity, represent, sqrt):
    up = JzKet(S(1) / 2, S(1) / 2)
    down = JzKet(S(1) / 2, -S(1) / 2)
    amp = 1 / sqrt(2)
    updown = amp * up + amp * down
    up_dm = represent(up * Dagger(up))
    # represent turns Kets into matrices
    down_dm = represent(down * Dagger(down))
    updown_dm = represent(updown * Dagger(updown))
    updown2 = sqrt(3) / 2 * up + 1 / 2 * down
    display_pretty(fidelity(up_dm, up_dm))
    display_pretty(fidelity(up_dm, down_dm))
    display_pretty(fidelity(up_dm, updown_dm).evalf())
    _d1 = Density([updown, 0.25], [updown2, 0.75])
    _d2 = Density([updown, 0.75], [updown2, 0.25])  #orthogonal states
    # alternatively, puts Kets into Density object and compute fidelity
    display_pretty(fidelity(_d1, _d2))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Fidelity on states as Qubits
    """)
    return


@app.cell
def _(Density, S, display_pretty, fidelity, sqrt):
    from sympy_bela.sympy.physics.quantum.qubit import Qubit
    state1 = Qubit('0')
    state2 = Qubit('1')
    state3 = 1 / sqrt(2) * state1 + 1 / sqrt(2) * state2
    state4 = sqrt(S(2) / 3) * state1 + 1 / sqrt(3) * state2
    state1_dm = Density([state1, 1])
    state2_dm = Density([state2, 1])
    state3_dm = Density([state3, 1])
    _d1 = Density([state3, 0.7], [state4, 0.3])
    _d2 = Density([state3, 0.2], [state4, 0.8])
    # mixed qubit states in density
    display_pretty(fidelity(_d1, _d2))
    return


if __name__ == "__main__":
    app.run()
