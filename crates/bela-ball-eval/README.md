# bela-ball-eval: opt-in symbolic certificates

This engine reads the immutable `bela-core` expression DAG and uses
`bela-ball` for arithmetic. These are its only production dependencies. The
kernel has no dependency back on this crate; `bela-ball` still depends only on
`bela-mp`. No existing `evalf`, `N`, Float or assumptions hook is changed.

Supported real expressions: finite numbers, pi, E, sums, products, powers,
exp, log, sin, cos and atan. Integer powers use repeated squaring; +/-1/2 use
sqrt/inversion; other powers require a positive base. A stored Float represents
its exact stored binary value, not a guarantee about an original decimal input.
Unsupported heads, free symbols and non-real domains never get approximate
fallbacks. Evaluation is iterative and memoized per precision pass. Precision
retries re-evaluate the original DAG, not an already rounded approximation.

## Extension API (shared Python and C implementation)

```python
from sympy_bela import pi
from sympy_bela.ext import certified_eval, certified_sign

answer = certified_eval(pi, 30, max_bits=4096)
assert answer["status"] == "certified"
certificate = answer["decimal"]
# Exact decimal: certificate["significand"] * 10**certificate["exponent"]
assert certificate["digits"] == 30
assert certified_sign(pi)["sign"] == "positive"
assert certified_sign(pi, oriented=False)["sign"] == "zero-excluded"
```

Both are shared-table operations (`certified_eval`, `certified_sign`), callable
from C with `bela_op_find` / `bela_op_call`. Python is a direct native alias,
not an implementation. Result dicts contain:

- `status`: `certified` or `cannot_certify`;
- `ball`: exact `midpoint`, `radius`, `lower`, `upper` dyadics, each an integer
  pair `(coefficient, binary_exponent)`, or None when no valid enclosure exists;
- `decimal`: `{significand, exponent, digits}` on digit certification, otherwise
  None (also None for the separate sign-only operation);
- `sign`: `positive`, `negative`, `zero-excluded` (unoriented sign query only),
  or `unknown`;
- `working_bits`, `attempts`, `reason` (None on success).

A decimal certificate proves both exact endpoints round to the same requested
number of **significant decimal digits**, nearest/ties-even. Trailing zeros are
retained in the significand. Zero must be excluded: this is not an absolute-error
API. Exact zero returns cannot-certify immediately; an unresolved `sin(pi)` or
rounding-boundary identity retries up to the cap. A valid enclosure may still be
returned on failure, but it is **not** a digit certificate. Sign-only queries
need no decimal agreement. ZeroExcluded is the information-erasing view of an
oriented nonzero proof; connected real balls excluding zero always have a sign.

Limits: 1–10000 digits, node precisions 16–131072 bits, default cap 4096,
10000 DAG visits, bounded traversal storage, and explicit arithmetic/decimal
integer budgets. Stage-2 primitives use additional bounded internal guard bits;
`max_bits` caps the adaptive node precision rather than temporary integer sizes.
Invalid options raise an argument error; supported-but-inconclusive evaluation
returns a structured failure. Success is decided by exact integer decimal
rounding, never by f64 formatting, an epsilon or a guessed sign.

## Verification

```text
just test-rust-target -p bela-ball-eval
just ball-tree-oracle --samples 100
just build-ext
just slots -n 1 -- uv run --no-sync pytest -q tests/py/ext/test_certified_eval.py
just lint-rust-target -p bela-ball-eval --all-targets --no-deps
```

The oracle is an exact-dyadic/postfix expression bridge checked against Arb at
higher precision, with independent Python Decimal rounding assertions. It never
reads Arb/FLINT source. Tests include generated rational/composed expressions,
decimal ties, precision caps, `sin(pi)`, and the near-integer
`exp(pi*sqrt(163))-262537412640768744`. Python checks existing SymPy-dialect
N/evalf text before and after extension calls. The production default remains
pure Rust; Arb is test-only.
