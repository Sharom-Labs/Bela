//! `count_ops`'s memoized total against the visual walk's sum.
use crate::Func;
use crate::expr::{Context, Expr};

/// Sums, products, quotients and functions over a few shared
/// subexpressions with negative and fractional coefficients.
fn shared_exprs(c: &Context) -> Vec<Expr> {
    let mut pool: Vec<Expr> = ["count_ops_a", "count_ops_b", "count_ops_c"]
        .iter()
        .map(|s| c.symbol(s))
        .collect();
    let mut state = 91_u64;
    let mut next = |n: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % n
    };
    for _ in 0..60 {
        let a = pool[next(pool.len() as u64) as usize].clone();
        let b = pool[next(pool.len() as u64) as usize].clone();
        let k = c.div_(&c.int(next(7) as i64 - 3), &c.int(next(3) as i64 + 1));
        let e = match next(5) {
            0 => c.add_(vec![a, c.mul_(vec![k, b])]),
            1 => c.mul_(vec![k, a, b]),
            2 => c.div_(&a, &c.add_(vec![b, c.int(1)])),
            3 => c.func_(Func::Cos, vec![c.sub_(&a, &b)]),
            _ => c.add_(vec![c.mul_(vec![c.int(-1), a]), c.pow_(&b, &c.int(2)), k]),
        };
        pool.push(e);
    }
    pool
}

#[test]
fn memoized_total_matches_the_visual_walk() {
    let c = Context::new();
    for e in shared_exprs(&c) {
        let visual: num_bigint::BigInt = c.count_ops_visual(&e).into_iter().map(|(_, n)| n).sum();
        assert_eq!(num_bigint::BigInt::from(c.count_ops(&e)), visual, "{e:?}");
    }
}
