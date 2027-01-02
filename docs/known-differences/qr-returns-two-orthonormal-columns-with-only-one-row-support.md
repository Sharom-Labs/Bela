# QR returns two orthonormal columns with only one-row support

**SymPy 1.14.0, independently verified; additional witness for the adopted
symbolic dependent-column QR defect (#29040).** For generic complex
`x, z` and real `r`, `Matrix([[0, 0], [r + x, x/z]]).QRdecomposition()`
returns a 2x2 `Q` whose first row is identically zero. The minimized input is
`Matrix([[0, 0], [x + 1, 2]])`. Both purported orthonormal columns therefore
lie in the one-dimensional span of `(0, 1)`. Their Gram matrix has determinant
zero for **every** choice of their entries, whereas `det(I_2) = 1`. This is
an exact dimension/orthonormality contradiction, not a rank inferred from
numerical tolerance or a disagreement over optional full versus reduced QR.

**sympy-Bela retains the correct reduced factors.** Writing the supported row as
`[a, b]`, for `a != 0` they are `Q = [[0], [a/Abs(a)]]` and
`R = [[Abs(a), Abs(a)*b/a]]`. Their product is the original matrix and
`Q.H*Q = I_1`, using `Abs(a)**2 = conjugate(a)*a`. For the original input the
ordinary expression domain also requires `z != 0`. The regression compares
**all entries** of the native factors with these independently derived
formulas by exact rational cancellation, plus high-precision reconstruction
and orthonormality at three nonsingular complex points. Independent-coordinate,
zero-first-column and zero-matrix controls keep their existing dimensions.

`tests/py/matrices/decompositions/test_fuzz_backlog_qr_row_support.py` pins the two exact
reviewed shape observations through `QR_ROW_SUPPORT_CORRECTIONS` in
`tests/py/support/verified_sympy_bugs.py`; unreviewed inputs and reference drift
are not waived. The complete-factor checks are separate from those shape
corrections. No copied upstream test or `TEST_EDITS` entry changes. Original
backlog record `1794882594:241` reproduces at hash seeds 0, 1 and 42; the
project shrinker took 59 attempts, description cost 11 to 7. Final regression
and integration verification is pending; **no new backlog credit yet**.

The seed-883 replay of record `:1834` checks the historical row `[r+x, x/z]`
entry by entry. Both Bela interfaces reconstruct the matrix and return one
unit column on the chart `z != 0, r+x != 0`; the certificate does not assert
that this formula can be specialized at a zero pivot. SymPy returns two
columns supported on one row, so they cannot be orthonormal on that chart.
