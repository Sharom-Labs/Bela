# `solve` includes an undefined zero in logarithm and complex-power products

Pinned SymPy 1.14.0:

```python
from sympy import I, log, solve, Symbol

x = Symbol('x')
print(solve(x * log(x), x))  # [0, 1]
print(solve(x * x**I, x))    # [0]
```

Both expressions evaluate to `nan` at the proposed root `0`. The first
has only the root `1`: for nonzero `x`, the principal logarithm vanishes
exactly at `1`. In the second, the principal power is `exp(I*log(x))`
at every nonzero `x` and therefore never zero. A removable singularity
of a product is not a root of the original pointwise equation.

A historical variant squares a logarithm of a square root and includes
a nonzero parameter scale. The same undefined zero is returned:

```python
from sympy import sqrt

p = Symbol('p', positive=True)
print(solve((log(sqrt(x))/(-p**2/x))**2, x))  # [0, 1]
```

The complete finite root sets from both sympy-Bela interfaces are `[1]`, `[]`,
and `[1]`, respectively. The exact checks do not infer roots by limits.

Seed-877 record `:942` gives the same spurious zero in `x*log(-x)`;
the only finite root is `-1`. Its division-by-zero mutation `x*log(x/0)`
has no finite roots: nonzero `x` gives complex infinity inside the log,
and zero makes its argument undefined. Record `:1292` gives `[0]` for
`x/(fresnels(2/3)*asec(-7*x))`, where zero is outside the domain of the
inverse secant. Both Bela interfaces pass these three exact replays.

Seed 883 reproduced the spurious zero with parameterized logarithmic
products and quotients. For `r*x*exp(e)*log(x)/log(2)` with `r` real
and `e` even, take `r=1, e=0`. For
`x*z*exp(r)/((x ± 1/2)*log(x))`, take `r=0, z=1`. In both cases the
source is undefined at the reported `x=0`: a vanishing limit does not
make the logarithm defined there. The earlier Bela lists omitted zero but were still incomplete: take
`r=e=0` in the product or `r=z=0` in the quotient. In either case
`x=2` is an exact missing root and the equation is defined and zero
throughout a neighborhood of that point. Both Bela interfaces now
report that `solve` cannot express these non-isolated roots in a finite
list. The regression is in
`tests/py/solvers/solvers/test_solve_log_zero_scale.py`.

Historical record `:1066` has the roles of base and exponent reversed:

```python
from sympy import I, Symbol, nan, solve

x = Symbol('x')
f = (x - I)*0**x
assert solve(f, x) == [I]
assert f.subs(x, I) is nan
assert f.subs(x, 1) == 0
```

`0**I` is undefined: the phase of `t**I` has no limit as positive
`t` tends to zero. In contrast every positive real `x` solves the
pointwise equation. A finite list cannot describe that region; Bela
now declines the list-valued `solve` request and leaves the equation
as a membership predicate through `solveset`.
Replay seed: `tests/py/fuzz/document_seeds/solve-zero-base-continuum.json`.
