# `rsolve_poly` returns an inconsistent free ansatz

Pinned SymPy 1.14.0, `sympy.solvers.recurr.rsolve_poly([-1, n+1], n**2, n)`
returns a free linear polynomial rather than `None`. `symbols=True` also
returns the invalid family. Run the witness in
[`pinned.py`](../../just/fuzzing/recurrence_pde_sets_hunt/pinned.py).

The defining equation is `(n+1)y(n+1) - y(n) = n**2`. A polynomial of
positive degree `k` produces a left-hand side of degree `k+1`, and a
constant produces degree at most one. So `y = p*n + q` is forced. Its
residual has coefficients `p-1`, `p+q`, and `p`, requiring both `p=1`
and `p=0`.

sympy-Bela treats an empty coefficient solution with a nonzero residual as
inconsistent rather than returning the unspecialized ansatz.

The C parity fixture also exercises forcing `n**2+3` with a shifted
constant index (which cannot change the requirements `p=1`, `p=3`),
and the operator `n*y(n)-y(n+1)` with forcing `2*n**2`. For the latter,
a linear polynomial is forced and its residual has coefficients
`p-2`, `q-p`, and `-p-q`: they cannot all vanish.

The table-fuzz case `rsolve_poly([n, -1, 2], n**2 + a*n, n)` has the
same failure for generic `a`. The leading term forces a linear solution
`p*n + q`. The residual coefficients require `p=1`, `q+p=a`, and
`3*p+q=0`, which are only compatible at `a=-2`. The pinned reference's
free linear ansatz is not a solution for generic `a`.
