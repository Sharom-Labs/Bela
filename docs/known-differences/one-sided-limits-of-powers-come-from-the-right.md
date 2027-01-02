# One-sided limits of powers come from the right

SymPy 1.14.0 gives `oo` for `limit(2**(1/x), x, 0, '-')`. The exponent tends to
`-oo` on that side, and the limit is 0. For `3**(-1/x)` it gives 0 instead of
`oo`. The rule for a power with a constant base takes the limit of the exponent
from the right, whatever side is asked for. A sum such as `1 + 2**(1/x)` goes
another way and is right.

sympy-Bela takes the limits of the base and of the exponent from the side of the
limit.
