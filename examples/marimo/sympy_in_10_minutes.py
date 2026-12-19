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
    # Tutorial - SymPy in 10 minutes
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Introduction

    In this tutorial we will learn the basics of [Jupyter](http://jupyter.org/) and [SymPy](https://es.wikipedia.org/wiki/SymPy). SymPy is a Python library for symbolic computation. It provides computer algebra capabilities either as a standalone application, as a library to other applications, or live on the web as [SymPy Live](http://live.sympy.org/) or [SymPy Gamma](http://www.sympygamma.com/). Sympy is similar to other CAS (Computer Algebra Software) like Mathematica, Maple or Maxima.

    A more complete tutorial can be found at [http://docs.sympy.org/latest/tutorial/index.html](http://docs.sympy.org/latest/tutorial/index.html).

    Before using SymPy we should load it, like any other Python libary. We will use

    ```python
    init_session()
    ```

    to make some imports, this will help us in its interactive use.

    For scripting it would be better to do the imports diffferently, for example

    ```python
    import sympy as sym
    ```

    and then call the functions from SymPy in the following manner

    ```python
    x = sym.Symbols("x")
    expr = sym.cos(x)**2 + 3*x
    deriv = expr.diff(x)
    ```

    where we computed the derivative of $\cos^2(x) + 3x$, that should be $-2\sin(x)\cos(x) + 3$.

    For further information on the Jupyter Notebook you can refer to the [User Manual](https://athena.brynmawr.edu/jupyter/hub/dblank/public/Jupyter%20Notebook%20Users%20Manual.ipynb).
    """)
    return


@app.cell
def _():
    # (IPython only) %matplotlib inline
    return


@app.cell
def _():
    import numpy as np
    import matplotlib.pyplot as plt
    from sympy_bela.sympy import (
        Eq,
        S,
        diff,
        factorial,
        init_printing,
        lambdify,
        plot,
        simplify,
        solveset,
    )

    return (
        Eq,
        S,
        diff,
        factorial,
        init_printing,
        lambdify,
        np,
        plot,
        plt,
        simplify,
        solveset,
    )


@app.cell
def _(init_printing):
    from sympy_bela import (
        Function,
        Matrix,
        cos,
        dsolve,
        exp,
        integrate,
        pi,
        sin,
        solve,
        sqrt,
        symbols,
    )
    x, y, z, t = symbols('x y z t')
    k, m, n = symbols('k m n', integer=True)
    f, g, h = symbols('f g h', cls=Function)
    init_printing()
    return (
        Function,
        Matrix,
        cos,
        dsolve,
        exp,
        integrate,
        pi,
        sin,
        solve,
        sqrt,
        symbols,
        t,
        x,
        y,
        z,
    )


@app.cell
def _(plt):
    plt.style.use("seaborn-v0_8-notebook")
    plt.rcParams["figure.figsize"] = 6, 4
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Let us start with some simple calculations. Below we have a _code cell_ with an addition. Place the cursor on it and press SHIFT + ENTER to evaluate it.
    """)
    return


@app.cell
def _():
    1 + 3
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Let us make some calculations
    """)
    return


@app.cell
def _(factorial):
    out_9 = factorial(5)
    out_9
    return (out_9,)


@app.cell
def _(out_9):
    out_9* 10
    return


@app.cell
def _():
    1 // 3
    return


@app.cell
def _():
    1 / 3
    return


@app.cell
def _(S):
    S(1) / 3
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We can evaluate an expression to its floating point version
    """)
    return


@app.cell
def _(pi, sqrt):
    out_15 = sqrt(2*pi)
    out_15
    return (out_15,)


@app.cell
def _(out_15):
    float(out_15)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    In the previous line we used the expression **Out[11]** that stores the output from the evaluation in cell 11 (In[11]). We can also store expressions as variables, just as any Python variable.
    """)
    return


@app.cell
def _(pi):
    radius = 10
    height = 100
    area = pi * radius**2
    volume = area * height
    return (volume,)


@app.cell
def _(volume):
    volume
    return


@app.cell
def _(volume):
    float(volume)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    So far, we have just used SymPy as a calculator. Let us try more advanced calculations
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Definite and indefinite integrals
    """)
    return


@app.cell
def _(integrate, sin, x):
    integrate(sin(x), x)
    return


@app.cell
def _(integrate, pi, sin, x):
    integrate(sin(x), (x, 0, pi))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We can define a function and integrate it
    """)
    return


@app.cell
def _():
    f_1 = lambda x: x ** 2 + 5
    return (f_1,)


@app.cell
def _(f_1):
    f_1(5)
    return


@app.cell
def _(f_1, integrate, z):
    integrate(f_1(z), z)
    return


@app.cell
def _(integrate, x, y):
    integrate(1/(x**2 + y), x)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    If we assume that the denominator is positive, the expression can be factorized further
    """)
    return


@app.cell
def _(integrate, symbols, x):
    a = symbols("a", positive=True)
    integrate(1/(x**2 + a), x)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We just learnt the basics, we can try some examples now.

    **Note:** If you want to know more about a specific function you can use ``help()`` or the IPython magic command ``??``
    """)
    return


@app.cell
def _(integrate):
    help(integrate)
    return


@app.cell
def _():
    # (IPython only) integrate??
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Examples
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Solving algebraic equations

    Right now, there are two main options for solution of algebraic systems, namely:
    [``solveset`` and ``solve``](http://docs.sympy.org/latest/tutorial/solvers.html).
    The preferred method is ``solveset`` (see this
    [explanation](http://docs.sympy.org/latest/modules/solvers/solveset.html), although
    there are systems that can be solved using ``solve`` and not ``solveset``.

    To solve equations using ``solveset``:
    """)
    return


@app.cell
def _(solveset, symbols, x):
    a_1, b, c = symbols('a b c')
    solveset(a_1 * x ** 2 + b * x + c, x)
    return a_1, b, c


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We should enter the equations as equated to 0, or as an equation
    """)
    return


@app.cell
def _(Eq, a_1, b, c, solveset, x):
    solveset(Eq(a_1 * x ** 2 + b * x, -c), x)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Currently solveset is not capable of solving the following types of equations:

    - Non-linear multivariate system
    - Equations solvable by LambertW (Transcendental equation solver).

    solve can be used for such cases:
    """)
    return


@app.cell
def _(solve, x, y):
    solve([x*y - 1, x - 2], x, y)
    return


@app.cell
def _(exp, solve, x):
    solve(x*exp(x) - 1, x )
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Linear Algebra

    We use ``Matrix`` to create matrices. Matrices can contain expressions. And we use the method ``.inv()`` to compute the inverse and ``*`` to multiply matrices.
    """)
    return


@app.cell
def _(Matrix, c, sin):
    from IPython.display import display
    A = Matrix([
            [1, -1],
            [1, sin(c)]
        ])
    display(A)
    return A, display


@app.cell
def _(A, display):
    B = A.inv()
    display(B)
    return (B,)


@app.cell
def _(A, B):
    A * B
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    This should be the identity matrix, let us simplify the expression. There are several simplification functions, and ``simplify`` is the most general one. Simplifying is a complicated matter... if you are uncertain; use ``simplify``.
    """)
    return


@app.cell
def _(A, B, simplify):
    simplify(A * B)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Plotting

    We can make 2D and 3D plots
    """)
    return


@app.cell
def _():
    from sympy_bela.sympy.plotting import plot3d

    return (plot3d,)


@app.cell
def _(pi, plot, sin, x):
    plot(sin(x), (x, -pi, pi));
    return


@app.cell
def _(plot3d, x, y):
    monkey_saddle = x**3 - 3*x*y**2
    p = plot3d(monkey_saddle, (x, -2, 2), (y, -2, 2))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ### Derivatives and differential equations

    We can use the function ``diff`` or the method ``.diff()`` to compute derivatives.
    """)
    return


@app.cell
def _():
    f_2 = lambda x: x ** 2
    return (f_2,)


@app.cell
def _(diff, f_2, x):
    diff(f_2(x), x)
    return


@app.cell
def _(f_2, x):
    f_2(x).diff(x)
    return


@app.cell
def _(sin):
    g_1 = lambda x: sin(x)
    return (g_1,)


@app.cell
def _(diff, f_2, g_1, x):
    diff(g_1(f_2(x)), x)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    Yes, SymPy knows about the chain rule.

    To finish, let us solve a second order ODE

    $$ u''(t) + \omega^2 u(t) = 0$$
    """)
    return


@app.cell
def _(Function, symbols):
    u = symbols("u", cls=Function)
    omega = symbols("omega", positive=True)
    return omega, u


@app.cell
def _(dsolve, omega, t, u):
    ode = u(t).diff(t, 2) + omega**2 * u(t)
    dsolve(ode, u(t))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## Turning Sympy expression into evaluable functions

    ``lambdify`` provides convenient functions to transform sympy expressions to lambda functions which can be used to calculate numerical values very fast.

    Let's try a first example
    """)
    return


@app.cell
def _(lambdify, x):
    f_3 = lambdify(x, x ** 2, 'numpy')
    f_3(3)
    return (f_3,)


@app.cell
def _(f_3, np):
    f_3(np.array([1, 2, 3]))
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    We can try a more difficult one
    """)
    return


@app.cell
def _(cos, diff, sin, x):
    fun = diff(sin(x)*cos(x**3) - sin(x)/x, x)
    fun
    return (fun,)


@app.cell
def _(fun, lambdify, x):
    fun_numpy = lambdify(x, fun, "numpy")
    return (fun_numpy,)


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    and then evaluate it for some points in, let's say, $[0, 5]$
    """)
    return


@app.cell
def _(fun_numpy, np):
    pts = np.linspace(0, 5, 1000)
    fun_pts = fun_numpy(pts + 1e-6) # To avoid division by 0
    return fun_pts, pts


@app.cell
def _(fun_pts, plt, pts):
    plt.figure()
    plt.plot(pts, fun_pts);
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    ## References

    - Žiga Lenarčič. ["10 minute (wx)Maxima tutorial:"](https://andrejv.github.io/wxmaxima/tutorials/10minute.zip), (2008). Accessed on: July 25, 2017.
    - Borland, David, and Russell M. Taylor II. ["Rainbow color map (still) considered harmful."](https://data3.mprog.nl/course/15%20Readings/40%20Reading%204/Borland_Rainbow_Color_Map.pdf) IEEE computer graphics and applications 27.2 (2007): 14-17.
    """)
    return


@app.cell(hide_code=True)
def _(mo):
    mo.md(r"""
    The following cell change the style of the notebook.
    """)
    return


@app.cell
def _():
    from IPython.core.display import HTML
    def css_styling():
        styles = open('../upstream/styles/sympy.css', 'r').read()
        return HTML(styles)
    css_styling()
    return


if __name__ == "__main__":
    app.run()
