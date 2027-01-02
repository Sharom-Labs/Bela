# sympy-Bela for Rust

Bela is a symbolic mathematics engine. The typed Rust facade currently
supports a bounded univariate rational-polynomial fragment. It does not require
Python. Cargo users will be able to use `bela = "0.2"` after this release;
`0.1.0` on crates.io is an unrelated older project.

```rust
use bela::{Context, Evidence, integrate, parse, simplify};

let ctx = Context::new();
let x = ctx.symbol("x");
let input = parse(&ctx, "x**2 + x - x").unwrap();
let simple = simplify(&input).unwrap();
assert_eq!(simple, x.powi(2));

let proof = integrate::with_minimum_evidence(&simple, &x, Evidence::Proved).unwrap();
assert!(matches!(proof.evidence, Evidence::Proved));
assert_eq!(proof.result, x.powi(3) / ctx.integer(3));
```

The integration proof checks an exact differentiated identity in the admitted
polynomial domain. Unsupported inputs or failed checks are not reported as
verified. Ordinary `integrate` does not require proof. Use the evidence-envelope
API above to request a proof; the typed pilot’s `integrate::verified` fails closed.
