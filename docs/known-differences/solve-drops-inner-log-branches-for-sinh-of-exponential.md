# `solve` drops inner logarithm branches for `sinh` of an exponential

SymPy 1.14.0 returns only principal-inner-log formulas for this input:

```python
from sympy import I, Symbol, acos, exp, log, pi, sinh, solve

x = Symbol('x')
n = Symbol('n', negative=True)
f = sinh(4*exp(x) + acos(-n))
roots = solve(f, x)
witness = log(5*pi*I/2)
assert f.subs({n: -1, x: witness}) == 0
```

At `n=-1`, the exact roots satisfy `exp(x) = j*pi*I/4` for any
nonzero integer `j`. The reported `log(log(u))` candidates instead
have `exp(x)=Log(u)` for unit-modulus phases `u` and hence
`abs(exp(x)) <= pi`. The witness has `j=10` and is missing even if the
reported roots are extended by all integer multiples of `2*pi*I`.

The literal input from historical record `:700` is seeded in
`tests/py/fuzz/document_seeds/solve-nested-sinh-exp.json`. Its original
and 4-to-3 mutation have a small dyadic perturbation in the exponential
coefficient `a`. Directed ball bounds on the stored phases at `n=-1`
put their magnitudes in `(1/2, 2)`, so `abs(Log(u)) < 4`; the omitted
`log(10*pi*I/a)` still has `abs(exp(x)) > 6`.

Both sympy-Bela interfaces now decline this finite-list request before rewriting
`sinh` in terms of exponentials. The regression is in
`tests/py/solvers/solvers/test_solve_nested_sinh_exp.py`.
