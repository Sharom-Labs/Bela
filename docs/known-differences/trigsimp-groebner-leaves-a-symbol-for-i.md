# `trigsimp` with the Groebner method leaves a symbol for `I`

In SymPy 1.14.0 `trigsimp(exp(I*x) + exp(-I*x), method='groebner')` is
`exp(_I*x) + exp(-_I*x)`: `_I` is a symbol that stands for `I` during the
computation, and it isn't replaced when there is nothing to simplify.

sympy-Bela returns the expression with `I`.
