# E-series Weyl generator 1 is not a reflection

SymPy 1.14's `WeylGroup('E6').matrix_form('r1')` (likewise E7/E8)
contains transcription errors: it is neither symmetric nor orthogonal, and its
square is not the identity. Consequently `element_order('r1')` never finishes.
A generating reflection must have order two. The published simple root is
`alpha = (1,-1,-1,-1,-1,-1,-1,1)/2`, of squared norm two; its reflection is
`I - 2*alpha*alpha.T/(alpha.T*alpha)`. This independently determines every
entry, reverses alpha, fixes its orthogonal complement, and squares to I.

**sympy-Bela fixes the defect**, not its output alone: both matrix products and
element orders use that exact rational reflection. The Rust regression checks
symmetry and involution of every E6/E7/E8 generator and reversal of alpha.
Reference comparisons pin the old wrong generator before applying the reviewed
root-derived correction, so an upstream fix fails closed rather than silently
changing the oracle. No numerical approximation or disabled assertion is used.

Seed 883 tested `r1*r1*r1` and `r1*r1*r1*r1` on all three E ranks.
An exact reflection's odd powers equal itself and its even powers equal
the identity. Both Bela interfaces passed the entrywise checks; pinned
SymPy failed all six mutations.

Three-backend replay seed: `tests/py/fuzz/document_seeds/e-series-weyl-generator-1-is-not-a-reflection.json`.
