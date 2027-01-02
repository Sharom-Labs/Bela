# Solveset discards a vanishing product coefficient

SymPy 1.14.0 drops an independent multiplier even when it can vanish:

```python
from sympy import E, S, Symbol, solveset, symbols

x, y = symbols('x y')
r = Symbol('r', real=True)
f = (r*y**2 + 1 - E)*(x**4 - 1)
roots = solveset(f, x)  # {-1, 1, -I, I}
witness = {r: E - 1, y: S.One}
assert solveset(f.xreplace(witness), x) == S.Complexes
assert roots.xreplace(witness).contains(0)  # fails
```

The multiplier vanishes at the witness and the remaining factor is
finite, so every finite complex `x` solves the specialized equation.
Historical record `:676` and its literal mutation exhibit the same
problem at `k=o=p=y=1, r=E-1/2`. Both sympy-Bela interfaces now retain the
original predicate as a `ConditionSet` instead of dropping the
multiplier; the fix does not presume the remaining factor is defined
at every specialization.

The same split covers a coefficient of the unknown in a sum, where the
solution divides by it: `solveset(a*x**2 - 1, x)` is
`{-sqrt(1/a), sqrt(1/a)}` for `a != 0` and empty at `a = 0`, and
`solveset(d*exp(exp(x)) + c, x)` is every complex number at `c = d = 0`.

Adopted pinned assertions (`just/reference/sympy_adoptions.py`), all in
`solvers/tests/test_solveset.py` and with the original equations:
`test_solve_mul` (`a*x + b = 0` stays a condition), `test_issue_13396`
(`x = 0` makes every `y` a solution), `test_issue_11174` (`tan(t) = 0`) and
`test_multi_exp` (`d = 0`).

Replay seed: `tests/py/fuzz/document_seeds/solveset-zero-product-coefficient.json`.

## Divisors in the answer

The solution can divide by a parameter that is no factor of the equation:

```python
from sympy import exp, log, sin, solveset, symbols
x, a = symbols('x a')
solveset(exp(a*x) - 1, x)        # ImageSet of 2*n*I*pi/a; at a = 0 every x
solveset(a*x**2 + x - 1, x)      # divides by a; at a = 0 the root is 1
solveset(sin(a*x), x)            # requires a != 0; at a = 0 every x
solveset(log(a*x), x)            # {1/a}; at a = 0 there is no solution
```

Bela looks for polynomials in the parameters that the answer divides by,
solves the equation again where each is zero, and returns both parts under
their conditions. Roots that all parts share stay unconditional:
`solveset(a*x**2 + x, x)` is `{0}` and, for `a != 0`, `-1/a`. Divisors that are
not polynomials, such as `log(b)` in `a*log(b)*x**2 + x - 1 = 0`, are not
looked for.

Adopted pinned assertions, each with the original equations:
`test_solve_invert`, `test_solve_polynomial_symbolic_param`,
`test_solveset_complex_polynomial`, `test_solve_complex_sqrt`,
`test_solve_trig_hyp_symbolic` and `test_multi_exp`.

Regression: `tests/py/solvers/solveset/test_solveset_parameter_fibers.py::test_zero_fiber_is_the_solution_of_the_specialized_equation`.
