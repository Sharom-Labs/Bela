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
    # Schwarzschild Solution to the Einstein's equation
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We will rederive the equations from *General Theory of Relativity*, chapter 18, by Dirac. They describe a spherically symmetric solution to the Einstein's equation in vacuum.

    We will not try to solve the resulting equations.

    This version of the notebook uses functions that explicitly calculate the Christoffel symbols, hence the work is coordinate-system-dependent.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Import the necessary modules.
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy import Function, exp, simplify, sin
    from sympy_bela.sympy.diffgeom import (
        CoordSystem,
        Manifold,
        Patch,
        TensorProduct,
        metric_to_Christoffel_2nd,
        metric_to_Ricci_components,
        twoform_to_matrix,
    )
    TP = TensorProduct
    f, g = Function('f'), Function('g')
    return (
        CoordSystem,
        Manifold,
        Patch,
        TP,
        exp,
        f,
        g,
        metric_to_Christoffel_2nd,
        metric_to_Ricci_components,
        simplify,
        sin,
        twoform_to_matrix,
    )


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Define a 4D manifold with a patch and a coordinate chart on which we will work.
    """)
    return


@app.cell
def _(CoordSystem, Manifold, Patch):
    m = Manifold('Schwarzschild', 4)
    p = Patch('origin', m)
    cs = CoordSystem('spherical', p, ['t', 'r', 'theta', 'phi'])
    return cs, m, p


@app.cell
def _(cs, m, p):
    m, p, cs
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Prepare the variables containing the scalar fields and the 1-form fields.
    """)
    return


@app.cell
def _(cs):
    t, r, theta, phi = cs.coord_functions()
    t, r, theta, phi
    return r, theta


@app.cell
def _(cs):
    dt, dr, dtheta, dphi = cs.base_oneforms()
    dt, dr, dtheta, dphi
    return dphi, dr, dt, dtheta


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The most general spherically-symmetric metric has the following form.
    """)
    return


@app.cell
def _(TP, dphi, dr, dt, dtheta, exp, f, g, r, sin, theta):
    metric = exp(2*f(r))*TP(dt, dt) - exp(2*g(r))*TP(dr, dr) - r**2*TP(dtheta, dtheta) - r**2*sin(theta)**2*TP(dphi, dphi)
    metric
    return (metric,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The matrix $M$ representing the two-form as a bilinear map $V,U\to V^tMU$ over the column vectors $V$ and $U$ in the canonical basis of the chosen coordinate system is:
    """)
    return


@app.cell
def _(metric, twoform_to_matrix):
    twoform_to_matrix(metric)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Now we will calculate the components in the same basis of the Ricci tensor.
    """)
    return


@app.cell
def _(metric, metric_to_Ricci_components):
    ricci = metric_to_Ricci_components(metric)
    return (ricci,)


@app.cell
def _(ricci, simplify):
    ricci_1 = [[simplify(ricci[i][j]) for j in range(4)] for i in range(4)]
    return (ricci_1,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The diagonal components give the equations we are interested in.
    """)
    return


@app.cell
def _(ricci_1):
    ricci_1[0][0]
    return


@app.cell
def _(ricci_1):
    ricci_1[1][1]
    return


@app.cell
def _(ricci_1):
    ricci_1[2][2]
    return


@app.cell
def _(ricci_1):
    ricci_1[3][3]
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The off-diagonal components are zero.
    """)
    return


@app.cell
def _(ricci_1):
    all((ricci_1[i][j] == 0 for i in range(4) for j in range(4) if i != j))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    For completeness we can also check out the Christoffel symbol of 2nd kind. We will print only the non-zero components, and only one of the symmetric components (symmetric in the last two indices).
    """)
    return


@app.cell
def _(metric, metric_to_Christoffel_2nd, simplify):
    ch_2nd = metric_to_Christoffel_2nd(metric)
    filt = [((i,j,k), simplify(ch_2nd[i][j][k]))
                for i in range(4) for j in range(4) for k in range(j,4)
                if ch_2nd[i][j][k]!=0]
    return ch_2nd, filt


@app.cell
def _(filt):
    filt[0:3]
    return


@app.cell
def _(filt):
    filt[3:6]
    return


@app.cell
def _(filt):
    filt[6:9]
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We can also confirm that the Christoffel symbol is symmetric.
    """)
    return


@app.cell
def _(ch_2nd):
    all([ch_2nd[k][i][j] == ch_2nd[k][j][i] for k in range(4) for i in range(4) for j in range(4)])
    return


if __name__ == "__main__":
    app.run()
