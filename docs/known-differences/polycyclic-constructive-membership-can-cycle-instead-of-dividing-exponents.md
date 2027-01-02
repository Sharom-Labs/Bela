# Polycyclic constructive membership can cycle instead of dividing exponents

**SymPy 1.14.0, independently verified.** For `G = CyclicGroup(5)`, let
`g = G.generators[0]` and `c = G.polycyclic_group().collector`.
`c.constructive_membership_test([g**2], g)` does not terminate. Its reduction
multiplies the leading exponents instead of solving the leading congruence.
For current exponent `h`, it subtracts `2*(2*h)` modulo 5; the nonzero
coordinates cycle `1, 2, 4, 3, 1`. This precedes, and is distinct from, the
already adopted #28651 final-depth/identity-comparison corrections.

The independent group law `(g**2)**3 == g` proves that the answer is `[3]`.
The reference regression delegates every depth calculation to the original
method, aborting only after 64 observations; no observed coordinate is zero.
This bounds the reference defect without a hanging subprocess or changing its
mathematical results. The target is
`tests/py/combinatorics/test_pc_groups.py`.

**sympy-Bela fixes the defect.** Both the typed Rust collector and its shared native
operation solve `leading * coordinate = target (mod relative_order)` using
extended GCD. This also handles a nonunit leading exponent when the target is
in its cyclic subgroup, and returns nonmembership when the congruence has no
solution. Independent C5/C6 reconstruction tests check `[3]`, `[2]` and a
nonmember; no reference output is rewritten or test assertion weakened.
