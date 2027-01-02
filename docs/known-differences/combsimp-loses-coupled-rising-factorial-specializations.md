# Combinatorial simplification loses coupled rising-factorial specializations

For `n = Symbol("n", integer=True)`, SymPy 1.14 simplifies
`combsimp(rf(n, n))` to `factorial(2*n)/(2*factorial(n))`. At `n = 0`
that formula gives `1/2`, but a rising factorial of order zero is the empty
product, `1`. At `n = -1` the factorial quotient is undefined; the rising
factorial of order `-1` is the reciprocal of `x - 1`, which gives `-1/2`
for `x = -1`.

When both arguments vary with the same parameter, the generic gamma
quotient can approach coincident poles with different slopes. This is
not the same specialization as fixing the order first and using the
finite product (or its reciprocal). `rf(2*n, n)` and products containing
`rf(n, n)` can lose the same value at zero.

sympy-Bela keeps the expression with a rising factorial intact when its base
and order are positive integer multiples of the same integer symbol
and the symbol is not known positive. This does not disable the
combinatorial transformations of independently varying base and order.

Replay input: [coupled base and order](../../tests/py/fuzz/document_seeds/combsimp-loses-coupled-rising-factorial-specializations.json).
