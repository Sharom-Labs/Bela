# `stirling` with a distance and too few sets

SymPy 1.14.0 returns 1 for `stirling(7, 0, d=2)`, the number of partitions of seven
elements into no sets. With a distance `d`, the first `d` elements are in different
sets, so for `k < d` there is no partition of more than `k` elements.

sympy-Bela returns 0 there.
