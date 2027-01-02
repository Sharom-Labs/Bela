# Independent calls

sympy-Bela exports `integrate_many`, `solve_many`, `simplify_many`, `limit_many`,
`summation_many`, `dsolve_many`, `diff_many`, `expand_many`, `factor_many`,
and `series_many` from `sympy_bela`. Each takes an iterable of requests
and returns a list in the order the iterable yields its items.
The results have the forms and types of the corresponding scalar calls in
a loop. An empty iterable returns `[]`. A string can be an item where the
scalar operation accepts it. To submit one string or expression, wrap it in
a list; passing it directly as the collection raises `TypeError`.

```python
from sympy_bela import integrate_many, limit_many, set_num_threads, solve_many
from sympy_bela.sympy import exp, sin, symbols

x, y = symbols("x y")
with set_num_threads(2):
    primitives = integrate_many((x**i for i in range(1, 3)), x)
    # [x**2/2, x**3/3]
    integrals = integrate_many([(x, x), (y, (y, 0, 1))])
    # [x**2/2, 1/2]
    limits = limit_many([sin(x) / x, (exp(x) - 1) / x], x, 0, dir="-")
    # [1, 1]
    system = [x + y - 3, x - y - 1]
    solutions = solve_many([(x**2 - 1, x), (system, [x, y])])
    # [[-1, 1], {x: 2, y: 1}]
```

Positional arguments after `items` are shared. Alternatively, give each
request its own positional arguments as a tuple. Do not combine tuple
requests with shared positional arguments. Keyword options apply to every
request. To solve a system, pass the equations together as a list within a
request; the equations in that system are not independent batch entries.
`dsolve_many` numbers the arbitrary constants for each equation independently,
just as a loop of `dsolve` calls does.

Warnings are emitted in input order and follow the current warning filters.
If a request raises, the batch raises the first exception in input order
and returns no partial list. Earlier requests and their side effects are
not undone. Iterators are not advanced past the failing request, and later
Python callbacks are not called. Eligible native requests can be attempted
speculatively on workers, so a later pure native request may already have
run before the exception is raised. An unevaluated `Integral` is a result,
not an exception. With `series_many(..., n=None)`, the list contains lazy
series iterators, just as a loop of `series` calls would. `Ctrl-C` raises
`KeyboardInterrupt` on the main Python thread; later calls can still use
the pool.

Bela uses one thread by default. Use `BELA_THREADS=2` at startup or
`set_num_threads(2)` on the calling thread. Lists and tuples can use the
pool for runs of sufficiently large native requests, including non-polynomial
and definite integrals. Requests needing the caller (for example, a Python
callback or string conversion) separate those runs. The next run starts after
the caller-only request finishes. General iterators stay on the caller so
requests are not pulled ahead. Small batches and batches under Python global
assumptions also stay on the caller. Limits at nonzero finite points use
the caller so they can reuse asymptotic calculations after a shift to zero.
Batching is convenient even for short requests, such as ordinary
derivatives and expansions, but do not expect a speedup on them. Larger
derivatives and expansions can use workers.
