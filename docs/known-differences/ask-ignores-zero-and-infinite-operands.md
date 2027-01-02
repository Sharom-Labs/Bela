# `ask` ignores zero and infinite operands in sums, products and powers

Several handlers of the new-style assumptions answer from the predicates of
the operands alone. A zero or infinite operand satisfies those predicates and
breaks the conclusion. Pinned SymPy 1.14.0:

```python
from sympy import I, Q, Symbol, ask, sqrt
from sympy.assumptions.satask import satask

x, y = Symbol("x"), Symbol("y")
assert ask(Q.complex(x**y), Q.complex(x) & Q.complex(y)) is True
assert ask(Q.finite(2**x), ~Q.finite(x)) is False
assert ask(Q.hermitian(I * x), Q.hermitian(x)) is False
assert ask(Q.imaginary(I * x), Q.real(x)) is True
assert ask(Q.imaginary(x + I), Q.real(x)) is False
assert ask(Q.imaginary(x + I), Q.imaginary(x)) is True
assert ask(Q.integer(sqrt(2) * x), Q.integer(x)) is False
assert satask(Q.zero(x * y), Q.zero(x)) is True
```

Each has a witness that satisfies the facts and contradicts the answer:

| Query | Witness | Value |
| --- | --- | --- |
| `complex(x**y)` | `x = 0`, `y = -1` | `zoo`, which is not complex |
| `finite(2**x)` | `x = -oo` | `0` |
| `hermitian(I*x)` | `x = 0` | `0`, which is hermitian |
| `imaginary(I*x)` | `x = 0` | `0`, which is not imaginary |
| `imaginary(x + I)` with real `x` | `x = 0` | `I` |
| `imaginary(x + I)` with imaginary `x` | `x = -I` | `0` |
| `integer(sqrt(2)*x)` | `x = 0` | `0` |
| `zero(x*y)` | `x = 0`, `y = oo` | `nan` |

The same gaps affect `Q.antihermitian(I*x)` for antihermitian `x`,
`Q.imaginary(x + y)` and `Q.imaginary(x*y)` for an imaginary `x` and real `y`,
and `Q.imaginary((2*I)**x)` for imaginary `x`
(`(2*I)**(I*t) = exp(-pi*t/2)*exp(I*t*log(2))` is imaginary at
`t = pi/(2*log(2))`).

sympy-Bela answers `None` unless the facts exclude the witness: with
`Q.nonzero(x)`, `Q.imaginary(I*x)` is true, and with `Q.finite(y)` as well as
`Q.zero(x)`, `Q.zero(x*y)` is true.

The same domain check applies at callable singularities. SymPy 1.14.0
claims `Q.algebraic(1/x)` from `Q.algebraic(x)` and `Q.complex(log(x))`
from `Q.complex(x)`, but both expressions are `zoo` at `x=0`. It also
claims `Q.complex(exp(x))` given `Q.positive_infinite(x)`, despite
`exp(oo) = oo`, and that `log(x)` is finite given `Q.extended_positive(x)`,
which admits `oo`. The real part of a real infinity is infinite; sine
and cosine do not have a complex value there. Bela leaves the output
undecided where the assumptions do not exclude these cases, and knows
that `exp(-oo) = 0`.
