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
    # Example Notebook for sho1d.py
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Import the sho1d.py file as well as the test_sho1d.py file
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy import (
        init_printing,
        latex,
        pretty,
        srepr,
    )
    from IPython.display import display_pretty
    from sympy_bela.sympy.physics.quantum import (
        Commutator,
        Dagger,
        InnerProduct,
        qapply,
        represent,
    )
    from sympy_bela.sympy.physics.quantum.sho1d import (
        Hamiltonian,
        LoweringOp,
        NumberOp,
        RaisingOp,
        SHOBra,
        SHOKet,
    )
    init_printing(pretty_print=False, use_latex=False)
    return (
        Commutator,
        Dagger,
        Hamiltonian,
        InnerProduct,
        LoweringOp,
        NumberOp,
        RaisingOp,
        SHOBra,
        SHOKet,
        display_pretty,
        latex,
        pretty,
        qapply,
        represent,
        srepr,
    )


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Printing Of Operators
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Create a raising and lowering operator and make sure they print correctly
    """)
    return


@app.cell
def _(LoweringOp, RaisingOp):
    ad = RaisingOp('a')
    a = LoweringOp('a')
    return a, ad


@app.cell
def _(ad):
    ad
    return


@app.cell
def _(a):
    a
    return


@app.cell
def _(a, ad, latex):
    print(latex(ad))
    print(latex(a))
    return


@app.cell
def _(a, ad, display_pretty):
    display_pretty(ad)
    display_pretty(a)
    return


@app.cell
def _(a, ad, srepr):
    print(srepr(ad))
    print(srepr(a))
    return


@app.cell
def _(a, ad):
    print(repr(ad))
    print(repr(a))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Printing of States
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Create a simple harmonic state and check its printing
    """)
    return


@app.cell
def _(SHOBra, SHOKet):
    k = SHOKet('k')
    b = SHOBra('b')
    return b, k


@app.cell
def _(k):
    k
    return


@app.cell
def _(b):
    b
    return


@app.cell
def _(b, k, pretty):
    print(pretty(k))
    print(pretty(b))
    return


@app.cell
def _(b, k, latex):
    print(latex(k))
    print(latex(b))
    return


@app.cell
def _(b, k, srepr):
    print(srepr(k))
    print(srepr(b))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Properties
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Take the dagger of the raising and lowering operators. They should return each other.
    """)
    return


@app.cell
def _(Dagger, ad):
    Dagger(ad)
    return


@app.cell
def _(Dagger, a):
    Dagger(a)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Check Commutators of the raising and lowering operators
    """)
    return


@app.cell
def _(Commutator, a, ad):
    Commutator(ad,a).doit()
    return


@app.cell
def _(Commutator, a, ad):
    Commutator(a,ad).doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Take a look at the dual states of the bra and ket
    """)
    return


@app.cell
def _(k):
    k.dual
    return


@app.cell
def _(b):
    b.dual
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Taking the InnerProduct of the bra and ket will return the KroneckerDelta function
    """)
    return


@app.cell
def _(InnerProduct, b, k):
    InnerProduct(b,k).doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Take a look at how the raising and lowering operators act on states. We use qapply to apply an operator to a state
    """)
    return


@app.cell
def _(ad, k, qapply):
    qapply(ad*k)
    return


@app.cell
def _(a, k, qapply):
    qapply(a*k)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    But the states may have an explicit energy level. Let's look at the ground and first excited states
    """)
    return


@app.cell
def _(SHOKet):
    kg = SHOKet(0)
    kf = SHOKet(1)
    return kf, kg


@app.cell
def _(ad, kg, qapply):
    qapply(ad*kg)
    return


@app.cell
def _(ad, kf, qapply):
    qapply(ad*kf)
    return


@app.cell
def _(a, kg, qapply):
    qapply(a*kg)
    return


@app.cell
def _(a, kf, qapply):
    qapply(a*kf)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Notice that a*kg is 0 and a*kf is the |0> the ground state.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### NumberOp & Hamiltonian
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Let's look at the Number Operator and Hamiltonian Operator
    """)
    return


@app.cell
def _(Hamiltonian, LoweringOp, NumberOp, RaisingOp, SHOKet):
    k_1 = SHOKet('k')
    ad_1 = RaisingOp('a')
    a_1 = LoweringOp('a')
    N = NumberOp('N')
    H = Hamiltonian('H')
    return H, N, a_1, ad_1, k_1


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The number operator is simply expressed as ad*a
    """)
    return


@app.cell
def _(N):
    N.rewrite('a').doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The number operator expressed in terms of the position and momentum operators
    """)
    return


@app.cell
def _(N):
    N.rewrite('xp').doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    It can also be expressed in terms of the Hamiltonian operator
    """)
    return


@app.cell
def _(N):
    N.rewrite('H').doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The Hamiltonian operator can be expressed in terms of the raising and lowering operators, position and momentum operators, and the number operator
    """)
    return


@app.cell
def _(H):
    H.rewrite('a').doit()
    return


@app.cell
def _(H):
    H.rewrite('xp').doit()
    return


@app.cell
def _(H):
    H.rewrite('N').doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The raising and lowering operators can also be expressed in terms of the position and momentum operators
    """)
    return


@app.cell
def _(ad_1):
    ad_1.rewrite('xp').doit()
    return


@app.cell
def _(a_1):
    a_1.rewrite('xp').doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Properties
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Let's take a look at how the NumberOp and Hamiltonian act on states
    """)
    return


@app.cell
def _(N, k_1, qapply):
    qapply(N * k_1)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Apply the Number operator to a state returns the state times the ket
    """)
    return


@app.cell
def _(N, SHOKet, qapply):
    ks = SHOKet(2)
    qapply(N*ks)
    return


@app.cell
def _(H, k_1, qapply):
    qapply(H * k_1)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Let's see how the operators commute with each other
    """)
    return


@app.cell
def _(Commutator, N, ad_1):
    Commutator(N, ad_1).doit()
    return


@app.cell
def _(Commutator, N, a_1):
    Commutator(N, a_1).doit()
    return


@app.cell
def _(Commutator, H, N):
    Commutator(N,H).doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Representation
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We can express the operators in NumberOp basis. There are different ways to create a matrix in Python, we will use 3 different ways.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    #### Sympy
    """)
    return


@app.cell
def _(N, ad_1, represent):
    represent(ad_1, basis=N, ndim=4, format='sympy')
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    #### Numpy
    """)
    return


@app.cell
def _(N, ad_1, represent):
    represent(ad_1, basis=N, ndim=5, format='numpy')
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    #### Scipy.Sparse
    """)
    return


@app.cell
def _(N, ad_1, represent):
    represent(ad_1, basis=N, ndim=4, format='scipy.sparse', spmatrix='lil')
    return


@app.cell
def _(N, ad_1, represent):
    print(represent(ad_1, basis=N, ndim=4, format='scipy.sparse', spmatrix='lil'))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The same can be done for the other operators
    """)
    return


@app.cell
def _(N, a_1, represent):
    represent(a_1, basis=N, ndim=4, format='sympy')
    return


@app.cell
def _(N, represent):
    represent(N, basis=N, ndim=4, format='sympy')
    return


@app.cell
def _(H, N, represent):
    represent(H, basis=N, ndim=4, format='sympy')
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    #### Ket and Bra Representation
    """)
    return


@app.cell
def _(SHOBra, SHOKet):
    k0 = SHOKet(0)
    k1 = SHOKet(1)
    b0 = SHOBra(0)
    b1 = SHOBra(1)
    return b0, b1, k0, k1


@app.cell
def _(N, k0, represent):
    print(represent(k0, basis=N, ndim=5, format='sympy'))
    return


@app.cell
def _(N, k1, represent):
    print(represent(k1, basis=N, ndim=5, format='sympy'))
    return


@app.cell
def _(N, b0, represent):
    print(represent(b0, basis=N, ndim=5, format='sympy'))
    return


@app.cell
def _(N, b1, represent):
    print(represent(b1, basis=N, ndim=5, format='sympy'))
    return


if __name__ == "__main__":
    app.run()
