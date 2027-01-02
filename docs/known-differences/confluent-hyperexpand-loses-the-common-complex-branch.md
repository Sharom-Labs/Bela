# Confluent hypergeometric expansions lose a common complex branch

In SymPy 1.14, expand `hyper([Rational(1, 4)], [Rational(5, 4)], x)`
with `hyperexpand`, then substitute `x = -2`. The expanded formula returns
about `-0.749 I`, while the defining convergent series gives about `0.749`.
More generally, for positive real `a`, that special case is the entire
function `a * integral(t**(a-1) * exp(x*t), t=0..1)`, so its value on the
negative real axis is strictly positive. The pair `(1/3, 4/3)` fails for
the same reason. At `x = 0.4703 + 2.8698 I`, the expansion of
`hyper([2], [Rational(1, 3)], -x**2)` also disagrees with its defining
series (about `-337685 + 15625 I` before expansion).

The fractional power and incomplete gamma factor need the same lifted
argument. Keeping a rotation in one factor, but selecting the principal
power separately in the other, does not preserve the entire function.
sympy-Bela leaves this fractional, polar incomplete-gamma representation
unexpanded outside a certified chart. Correct formulas not using that
polar representation are unaffected.

Replay input: [fractional incomplete-gamma basis](../../tests/py/fuzz/document_seeds/confluent-hyperexpand-loses-the-common-complex-branch.json).
