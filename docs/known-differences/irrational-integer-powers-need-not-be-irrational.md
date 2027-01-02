# Nontrivial integer powers of an irrational need not be irrational

SymPy 1.14.0 reports `(Symbol("x", irrational=True)**2).is_irrational`
as true and `.is_rational` as false. But `x = sqrt(2)` gives 2, while
`x = pi` gives a transcendental number. Cubes have the same ambiguity
(e.g. the real cube root of 2 versus pi). Negative powers cannot solve
that ambiguity: taking the reciprocal of a nonzero rational preserves
rationality. sympy-Bela returns undecided for a general irrational raised to
an integer power other than 0, 1, or -1. It retains rationality for zero
exponents and irrationality for the identity and reciprocal.
