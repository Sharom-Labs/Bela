# G2 element order loses an initial fixed-point reduction

SymPy 1.14 returns `6.0` for each of
`WeylGroup('G2').element_order('r1*r1')` and `element_order('r2*r2')`.
Both are the identity: the source's own exact rational reflection matrices
square to `eye(3)`, so their order is one. The count of reflections remains
unreduced when the first `delete_doubles` result is already a fixed point:
`reflections` is assigned only inside the subsequent while loop.

**sympy-Bela fixes the reduction**, in both the core helper and shared operation,
by retaining the initial reduced word before that loop. Other G2 results keep
the source's int/float families and live reducer calls. A-F retain repeated
live matrix composition, with the corrected E reflections of bug 29.

Reference controls pin the two wrong `6.0` outputs before accepting `1`;
nonempty-residual controls pin `3.0` to `6.0` and `2.0` to `3.0`, showing this
is not an identity-only patch. Exact source reflection products independently
prove each corrected least positive order.
The regressions also cover ordinary rotations and longer reducible identities,
actual caller method hooks, and native-C parity. No copied upstream assertion
is changed; `TEST_EDITS` is unchanged.

Seed 883 also refuted the result `2.0` for `r1*r1*r2*r1*r1*r1`.
Cancelling the adjacent squares leaves `r2*r1`, a rotation of order six.
Both Bela interfaces returned the correct order. Three other appended
square variants were certified on all three interfaces.

Three-backend replay seed: `tests/py/fuzz/document_seeds/g2-element-order-loses-an-initial-fixed-point-reduction.json`.
