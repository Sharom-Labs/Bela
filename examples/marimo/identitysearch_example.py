import marimo

__generated_with = "0.25.2"
app = marimo.App()


@app.cell
def _():
    """Demonstration of quantum gate identity search."""

    from sympy_bela.sympy.physics.quantum.gate import (X, Y, Z, H, S, T, CNOT,
            IdentityGate, CGate, gate_simp)
    from sympy_bela.sympy.physics.quantum.identitysearch import (
        bfs_identity_search,
    )
    from sympy_bela.sympy.physics.quantum.dagger import Dagger

    return CGate, CNOT, H, X, Y, Z, bfs_identity_search


@app.cell
def _(CGate, CNOT, H, X, Y, Z):
    # Declare a few quantum gates
    x = X(0)
    y = Y(0)
    z = Z(0)
    h = H(0)
    cnot = CNOT(1,0)
    cgate_z = CGate((0,), Z(1))
    return cgate_z, cnot, h, x, y, z


@app.cell
def _(bfs_identity_search, x):
    # Start with the trivial cases
    gate_list = [x]

    bfs_identity_search(gate_list, 1, max_depth=2)
    return


@app.cell
def _(bfs_identity_search, y):
    gate_list_1 = [y]
    bfs_identity_search(gate_list_1, 1, max_depth=2)
    return


@app.cell
def _(bfs_identity_search, x, y, z):
    # bfs_identity_search looks for circuits that reduce to a
    # scalar value unless told otherwise.
    # The following list should produce 4 identities as a result.
    gate_list_2 = [x, y, z]
    bfs_identity_search(gate_list_2, 2)
    return


@app.cell
def _(bfs_identity_search, h, x, y, z):
    gate_list_3 = [x, y, z, h]
    bfs_identity_search(gate_list_3, 2)
    return (gate_list_3,)


@app.cell
def _(bfs_identity_search, gate_list_3):
    # One has the option to limit the max size of the circuit.
    # The default size is the size of the gate list.
    bfs_identity_search(gate_list_3, 2, max_depth=3)
    return


@app.cell
def _(bfs_identity_search, gate_list_3):
    # One also has the option to find circuits that only reduce
    # to the Identity matrix rather than only scalar matrices.
    bfs_identity_search(gate_list_3, 2, identity_only=True)
    return


@app.cell
def _(bfs_identity_search, cgate_z, cnot, h):
    gate_list_4 = [cnot, cgate_z, h]
    bfs_identity_search(gate_list_4, 2, max_depth=4)
    return


if __name__ == "__main__":
    app.run()
