# `diophantine` finds only the trivial solution of some quadratic forms

SymPy 1.14.0 returns only the trivial solution of a homogeneous ternary quadratic
equation when the solution it starts from has two zero coordinates:
`diophantine(x*y + y*z + z*x)` is `{(0, 0, 0)}`, although `(1, 0, 0)` and
`(2, 2, -1)` are solutions.

sympy-Bela parametrizes the solutions from such a point, too. The lines through any
regular point of a conic meet it in one other point each, so nothing about the
zero coordinates prevents it.
