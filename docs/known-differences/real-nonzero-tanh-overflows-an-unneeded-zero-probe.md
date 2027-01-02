# Real nonzero tanh overflows an unneeded zero probe

sympy-Bela formerly raised `OverflowError: too many digits in integer` on
`simplify(tanh(exp(2**64+1)))`, as well as an associated Legendre expression
containing it. The original constructors are supported and unchanged.
SymPy 1.14 can either return that unchanged expression or raise the same
error, depending on assumptions traversal/cache/hash order. This is not an
unsupported input or a legitimate domain error.

## Independent exact fact

For finite real t, `tanh(t)=(exp(2*t)-1)/(exp(2*t)+1)`. The denominator is
positive and the numerator vanishes exactly when t=0. Thus a known nonzero
real argument guarantees `tanh(t).is_zero=False` without numeric evaluation.
In particular `exp(2**64+1)` is finite, positive, real and nonzero. Its tanh
lies strictly between 0 and 1. The tiny difference from 1 must not be lost by
replacing the exact function with a rounded endpoint.

A 384-bit Arb computation independently encloses this tanh in a finite
positive ball. The ball can contain 1 at that precision; strict inequality
comes from the exact identity `1-2/(exp(2*t)+1)`, not an unseparated ball.

## Algorithm correction and controls

The tanh zero handler previously reported only the zero-argument true case,
leaving a known nonzero real argument to optional numeric sign inference.
That inference can attempt an exponential outside the numeric exponent
range. Bela now returns false directly when the argument is extended-real
and known nonzero. The unchanged zero case and unresolved complex cases
retain their previous behavior. The real guard is essential: nonzero
imaginary multiples of pi are tanh zeros. The separate inverse-function
handler is not changed.

The scoped source reference makes this same exact-domain extension and
patches both the method and SymPy's cached `_prop_handler['zero']` dispatch.
Patching only the method would not exercise the corrected algorithm. It
pins the inspected original handler and restores both dispatch paths. No
actual-output normalization, changed input or general error waiver is used.

Legacy record `1794874424:92`: the actual 22-attempt fuzzer shrink reduces
cost 47 to 4, exactly the standalone tanh above. Complete original/minimum
constructor and corrected-value literals are retained in
`tests/py/fuzz/functions/data/tanh_real_nonzero.json`. Raw source permits only
the two exact pre-fix observations: the same unchanged constructor or the
specific OverflowError. Only the latter uses a literal correction; all
unlisted outcomes and different exception classes remain uncorrected.

Native kernels supply this metadata to the existing shared operations, with
no new adapter or by-name dispatch entry. Tests cover real signs, periodic
complex zeros, poles, unresolved arguments, unchanged constructors and
exception-safe restoration. No upstream assertion or TEST_EDITS is changed.
An overflow is a protocol/capability error, not an Arb-proved wrong scalar
value; this is not credited as a new self-check finding.
