# Convergence tests read an upper bound as the size of a term

`Order(sin(k)/k, (k, oo))` is `O(1/k)`. That is only an upper bound. SymPy
1.14.0 compares it with `1/k` and reports divergence, so
`Sum(sin(k)/k, (k, 1, oo)).is_convergent()` is `False` for an integer `k`. The
sum is `(pi - 1)/2`. In the same way, `Sum((2*sin(k)**2 - 1)/k, (k, 1, oo))`,
which is the convergent sum of `-cos(2*k)/k`, is reported divergent, and so is
`Sum(sin(n)/log(log(n)), (n, 22, oo))`.

`Order(tan(x), (x, oo))` is `O(1)` in SymPy, although `tan(x)` is unbounded.
From this, `Sum(tan(k)/k**2, (k, 1, oo)).is_convergent()` is `True`, which isn't
known.

sympy-Bela uses the bound to prove divergence only if the term divided by it has a
finite nonzero limit. Dirichlet's test is applied to the term and not to its
order. For a term `g(k)*u(k)`, with `g` decreasing to 0 and `u` a polynomial in
sines, cosines and powers of -1, Bela splits off the mean of `u` over the
integers. The rest converges, so a nonzero mean leaves the sum of `g` to decide.
An `Order` keeps a function that has poles arbitrarily near the point.
