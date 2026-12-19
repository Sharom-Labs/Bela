# bela-ball — finite real enclosures (stages 1–2)

Pure Rust midpoint/radius intervals with exact arbitrary-precision integer
intermediates and directed binary endpoint rounding. The only production crate
dependency is `bela-mp`; `num-rational` and `proptest` are test-only.

```rust
use bela_ball::{Ball, Int, Precision};
fn main() -> Result<(), bela_ball::Error> {
    let p = Precision::new(256)?;
    let third = Ball::rational(Int::from(1), Int::from(3), p)?;
    let root = Ball::integer(2)?.sqrt(p)?;
    let result = third.mul(&root, p)?;
    let _bounds = result.bounds()?;
    Ok(())
}
```

Available: exact integer/dyadic input, rational enclosure, `neg`, `add`, `sub`,
`mul`, `div`, `sqrt`, `bounds`, `contains`, `overlaps`, `less_than`, `less_equal`,
and `equal`. Stage 2 adds certified `exp`, `log`, `sin`, `cos`, `atan`, and
`Ball::pi(precision)`. Mathematical comparisons return `Truth::{True,False,Unknown}`.
Fields are private and immutable. A zero radius marks an exact dyadic. A
precision request never removes uncertainty already present in an input.

All successful results enclose the exact range over the inputs. Subtraction
uses independent input sets (`X-X` is not generally zero). Division rejects any
divisor containing zero; real square root rejects any negative portion of its
input. Logarithm requires a strictly positive lower endpoint. No infinities,
NaNs, implicit domain clipping, or global rounding state. Elementary functions
use independently derived Taylor series with explicit remainder bounds;
trigonometric interval images include interior extrema through global derivative
bounds, not endpoint evaluation alone.

Working precision is 1–250,000 endpoint bits; normalized coefficients and
materialized shifts have a 1,000,000-bit budget. Exponents are checked `i64`.
Operations that exceed the representable exponent range or the explicit working
budget return errors. Elementary functions reserve additional working bits for
rounding, reduction and cancellation, and have a 100,000-term series budget;
requests that exceed these budgets return explicit errors. These limits are not
a hardware-float precision ceiling.
Endpoint-to-ball reconstruction is exact; representation fields can need more
bits than the requested endpoint precision.

Verification (from the repository root):

```text
just test-rust-target -p bela-ball
just ball-oracle
just lint-rust-target -p bela-ball --all-targets
```

The oracle recipe builds a test-only line bridge, then uses installed
`python-flint` strictly as a black box. It reports containment separately from
overlap-only checks, with exact dyadic transport and deterministic seeds. It
also checks certified comparison verdicts, invalid domains, all six elementary
functions, and sampled uncertain-input interiors. Missing Arb is
an error, not a skipped check. Production does not link Arb, FLINT, GMP or MPFR.
No Arb/FLINT library source was consulted or ported.

See `docs/design/ball-arithmetic.md` and
`docs/design/ball-arithmetic-stage2.md` for mathematical derivations, explicit
tail proofs, and the future certified `N`/`evalf` strategy. This stage does not
change symbolic evaluation or the Python/C operation tables.
