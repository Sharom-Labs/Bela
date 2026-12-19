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
    # Quantum Angular Momentum Module

    This file will show how to use the various objects and methods in the `sympy.physics.quantum.spin` module, with some examples. Much of the work in this module is based off Varschalovich "Quantum Theory of Angular Momentum".
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy.physics.quantum.spin import Jminus, Jx, Jz, J2, J2Op, JzKet, JzKetCoupled, Rotation, WignerD, couple, uncouple
    from sympy_bela.sympy.physics.quantum import Dagger, hbar, qapply, represent, TensorProduct
    from sympy_bela.sympy import factor, pi, S, Sum, symbols

    return (
        Dagger,
        J2,
        J2Op,
        Jminus,
        Jx,
        Jz,
        JzKet,
        JzKetCoupled,
        Rotation,
        S,
        Sum,
        TensorProduct,
        WignerD,
        couple,
        factor,
        pi,
        qapply,
        represent,
        symbols,
        uncouple,
    )


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Basic spin states and operators

    We can define simple spin states and operators and manipulate them with standard quantum machinery.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Define a spin ket:
    """)
    return


@app.cell
def _(JzKet):
    jz = JzKet(1,1); jz
    return (jz,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Find the vector representation of the state:
    """)
    return


@app.cell
def _(jz, represent):
    represent(jz)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Create and evaluate an innerproduct of a bra and a ket:
    """)
    return


@app.cell
def _(Dagger, jz):
    ip = Dagger(jz) * jz; ip
    return (ip,)


@app.cell
def _(ip):
    ip.doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Apply an angular momentum operator to the state:
    """)
    return


@app.cell
def _(Jz, jz):
    Jz * jz
    return


@app.cell
def _(Jz, jz, qapply):
    qapply(Jz * jz)
    return


@app.cell
def _(Jminus, jz):
    Jminus * jz
    return


@app.cell
def _(Jminus, jz, qapply):
    qapply(Jminus * jz)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We can also do this for symbolic angular momentum states:
    """)
    return


@app.cell
def _(JzKet, symbols):
    j, m = symbols('j m')
    jz_1 = JzKet(j, m)
    jz_1
    return j, jz_1, m


@app.cell
def _(J2, jz_1):
    J2 * jz_1
    return


@app.cell
def _(J2, jz_1, qapply):
    qapply(J2 * jz_1)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Find the matrix representation of a angular momentum operator:
    """)
    return


@app.cell
def _(Jz, represent):
    represent(Jz, j=1)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Utilizing different bases

    Angular momentum states and operators are able to go between different spin bases
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We can rewrite states as states in another basis:
    """)
    return


@app.cell
def _(JzKet):
    jz_2 = JzKet(1, 1)
    jz_2.rewrite('Jx')
    return (jz_2,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Vector representation can also be done into different bases:
    """)
    return


@app.cell
def _(Jx, jz_2, represent):
    represent(jz_2, basis=Jx)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    When applying operators in another spin basis, any conversion necessary to apply the state is done, then the states are given back in the original basis. So in the following example, the state returned by `qapply` are in the $J_z$ basis:
    """)
    return


@app.cell
def _(Jx, jz_2):
    Jx * jz_2
    return


@app.cell
def _(Jx, jz_2, qapply):
    qapply(Jx * jz_2)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Rewriting states and applying operators between bases can also be done symbolically. In this case, the result is given in terms of Wigner-D matrix elements (see the next section for more information on the `Rotation` operator).
    """)
    return


@app.cell
def _(JzKet, j, m):
    jz_3 = JzKet(j, m)
    jz_3.rewrite('Jx')
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Rotation Operator

    Arbitrary rotations of spin states, written in terms of Euler angles, can be modeled using the rotation operator. These methods are utilized to go between spin bases, as seen in the section above.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Define an arbitrary rotation operator. The given angles are Euler angles in the `z-y-z` convention.
    """)
    return


@app.cell
def _(Rotation, symbols):
    a, b, g = symbols('alpha beta gamma')
    Rotation(a, b, g)
    return a, b, g


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Find the Wigner-D matrix elements of the rotation operator as given by $\langle j, m'|\mathcal{R}(\alpha, \beta, \gamma)|j,m\rangle$:
    """)
    return


@app.cell
def _(Rotation, a, b, g, j, m, symbols):
    mp = symbols('mp')
    r = Rotation.D(j, m, mp, a, b, g); r
    return (mp,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Numerical matrix elements can be evaluated using the `.doit()` method:
    """)
    return


@app.cell
def _(Rotation, pi):
    r_1 = Rotation.D(1, 1, 0, pi, pi / 2, 0)
    r_1
    return (r_1,)


@app.cell
def _(r_1):
    r_1.doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The Wigner small-d matrix elements give rotations when $\alpha=\gamma=0$. These matrix elements can be found in the same manner as above:
    """)
    return


@app.cell
def _(Rotation, b, j, m, mp):
    r_2 = Rotation.d(j, m, mp, b)
    r_2
    return


@app.cell
def _(Rotation, pi):
    r_3 = Rotation.d(1, 1, 0, pi / 2)
    r_3
    return (r_3,)


@app.cell
def _(r_3):
    r_3.doit()
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    You can also directly create a Wigner-D matrix element:
    """)
    return


@app.cell
def _(WignerD, a, b, g, j, m, mp):
    WignerD(j, m, mp, a, b, g)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Coupled and Uncoupled States and Operators

    States and operators can also written in terms of coupled or uncoupled angular momentum spaces.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Coupled States and Operators
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Define a simple coupled state of two $j=1$ spin states:
    """)
    return


@app.cell
def _(JzKetCoupled):
    jzc = JzKetCoupled(1, 0, (1, 1)); jzc
    return (jzc,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Note that the Hilbert space of coupled states is the direct sum of the coupled spin spaces. This can be seen in the matrix representation of coupled states:
    """)
    return


@app.cell
def _(jzc):
    jzc.hilbert_space
    return


@app.cell
def _(jzc, represent):
    represent(jzc)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We can also couple more than two spaces together. See the `JzKetCoupled` documentation for more complex coupling schemes involving more than 2 spaces.
    """)
    return


@app.cell
def _(JzKetCoupled, S):
    jzc_1 = JzKetCoupled(1, 1, (S(1) / 2, S(1) / 2, 1))
    jzc_1
    return (jzc_1,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The normal operators are assumed to be diagonal in the corresponding coupled basis:
    """)
    return


@app.cell
def _(Jz, jzc_1, qapply):
    qapply(Jz * jzc_1)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Uncoupled States and Operators
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Uncoupled states are defined as tensor products of states:
    """)
    return


@app.cell
def _(JzKet, S, TensorProduct):
    jzu = TensorProduct(JzKet(1, 1), JzKet(S(1)/2, -S(1)/2)); jzu
    return (jzu,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Vector representation of tensor product states gives the vector in the direct product space:
    """)
    return


@app.cell
def _(jzu, represent):
    represent(jzu)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Uncoupled operators are also defined as tensor products:
    """)
    return


@app.cell
def _(Jz, TensorProduct):
    jzopu = TensorProduct(Jz, 1); jzopu
    return (jzopu,)


@app.cell
def _(jzopu, jzu, qapply):
    qapply(jzopu * jzu)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Coupled operators which are diagonalized by uncoupled states (e.g. $J_z$ and uncoupled $J_z$ eigenstates) can also be applied:
    """)
    return


@app.cell
def _(Jz, jzu, qapply):
    qapply(Jz * jzu)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Rewriting states works as before:
    """)
    return


@app.cell
def _(jzu):
    jzu.rewrite("Jx")
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Coulping and Uncoupling States
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The `couple` method will couple an uncoupled state:
    """)
    return


@app.cell
def _(JzKet, S, TensorProduct, couple):
    jzu_1 = TensorProduct(JzKet(1, 1), JzKet(S(1) / 2, -S(1) / 2))
    couple(jzu_1)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Similarly, the uncouple method will uncouple a coupled state
    """)
    return


@app.cell
def _(JzKetCoupled, S, uncouple):
    jzc_2 = JzKetCoupled(2, 1, (1, S(1) / 2, S(1) / 2))
    uncouple(jzc_2)
    return (jzc_2,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Uncoupling can also be done with the `.rewrite` method:
    """)
    return


@app.cell
def _(jzc_2):
    jzc_2.rewrite('Jz', coupled=False)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The `uncouple` method can also uncouple normal states if given a set of spin bases to consider:
    """)
    return


@app.cell
def _(JzKet, S, uncouple):
    jz_4 = JzKet(2, 1)
    uncouple(jz_4, (1, S(1) / 2, S(1) / 2))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Example: Spin-orbit Coupling

    If we start with a hydrogen atom, i.e. a nucleus of charge $Ze$ orbited by a single electron of charge $e$ with reduced mass $\mu$, ignoring energy from center-of-mass motion, we can write the Hamiltonian in terms of the relative momentum, $p$, and position, $r$, as:

    $$H=\frac{p^2}{2\mu} - \frac{Ze^2}{r}$$

    The resulting eigenfunctions have a separate radial and angular compents, $\psi=R_{n,l}(r)Y_{l,m}(\phi,\theta)$. While the radial component is a complicated function involving Laguere polynomials, the radial part is the familiar spherical harmonics with orbital angular momentum $\vec{L}$, where $l$ and $m$ give the orbital angular momentum quantum numbers. We represent this as a angular momentum state:
    """)
    return


@app.cell
def _(JzKet, symbols):
    l, ml = symbols('l m_l')
    orbit = JzKet(l, ml); orbit
    return (orbit,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Now, the spin orbit interaction arises from the electron experiencing a magnetic field as it orbits the electrically charged nucleus. This magnetic field is:

    $$\vec{B} = \frac{1}{c}\frac{Ze\vec{v}\times\vec{r}}{r^3} = \frac{Ze\vec{p}\times\vec{r}}{mcr^3}=\frac{Ze\vec{L}}{mc\hbar r^3}$$

    Then the spin-orbit Hamiltonian can be written, using the electron's magnetic dipole moment $\mu$, as:

    $$H_{SO} = -\vec{\mu}\cdot\vec{B} = -\left(-\frac{g\mu_B \vec{S}}{\hbar}\right)\cdot\left(\frac{Ze\vec{L}}{mc\hbar r^3}\right)$$

    Ignoring the radial term:

    $$\propto \vec{L}\cdot\vec{S} = J^2 - L^2 - S^2$$

    for $\vec{J}$, the coupled angular momentum.

    The electron spin angular momentum is given as $\vec{S}$, where the spin wavefunction is:
    """)
    return


@app.cell
def _(JzKet, S, symbols):
    ms = symbols('m_s')
    spin = JzKet(S(1)/2, ms); spin
    return (spin,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    From this we build our uncoupled state:
    """)
    return


@app.cell
def _(TensorProduct, orbit, spin):
    state = TensorProduct(orbit, spin); state
    return (state,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    For clarity we will define $L^2$ and $S^2$ operators. These behave the same as `J2`, they only display differently.
    """)
    return


@app.cell
def _(J2Op):
    L2 = J2Op('L')
    S2 = J2Op('S')
    return L2, S2


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We also have the spin-orbit Hamiltonian:
    """)
    return


@app.cell
def _(J2, L2, S2, TensorProduct):
    hso = J2 - TensorProduct(L2, 1) - TensorProduct(1, S2); hso
    return (hso,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Now we apply this to our state:
    """)
    return


@app.cell
def _(hso, qapply, state):
    apply1 = qapply(hso * state); apply1
    return (apply1,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Note this has not applied the coupled $J^2$ operator to the states, so we couple the states and apply again:
    """)
    return


@app.cell
def _(apply1, couple, qapply):
    apply2 = qapply(couple(apply1)); apply2
    return (apply2,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We now collect the terms of the sum, since they share the same limits, and factor the result:
    """)
    return


@app.cell
def _(Sum, apply2, factor):
    subs = []
    for sum_term in apply2.atoms(Sum):
        subs.append((sum_term, sum_term.function))
        limits = sum_term.limits
    final = Sum(factor(apply2.subs(subs)), limits)
    final
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    This gives us the modification of the angular part of the spin-orbit Hamiltonian. We see there is now the new $j$ quantum number in the coupled states, which we see from looking at the equation will have values $l\pm \frac{1}{2}$, and $m_j=m_l + m_s$. We still have the $l$ and $s$ quantum numbers.
    """)
    return


if __name__ == "__main__":
    app.run()
