//! `order_at` and `order_at_oo`: `nu_p(a)` and the order at infinity.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use crate::risch::poly as P;

/// `oo` as an order.
pub const INF: i64 = i64::MAX / 4;

/// `order_at(a, p, t)`: the largest `n` with `p**n | a` (`INF` for zero).
pub fn order_at(c: &Context, a: &Poly, p: &Poly, t: &Expr) -> Result<i64> {
    if P::is_zero(c, a) {
        return Ok(INF);
    }
    let pt = P::poly1(c, t, t)?;
    if *p == pt {
        let a = P::repoly(c, a, std::slice::from_ref(t))?;
        let ts = P::terms(c, &a);
        return Ok(ts.last().map_or(0, |(m, _)| m[0] as i64));
    }
    let mut power_list = vec![];
    let mut p1 = p.clone();
    let mut r = P::rem(c, a, &p1)?;
    let mut tracks_power = 1i64;
    while P::is_zero(c, &r) {
        power_list.push((p1.clone(), tracks_power));
        p1 = P::mul(c, &p1, &p1)?;
        tracks_power *= 2;
        r = P::rem(c, a, &p1)?;
    }
    let mut n = 0;
    let mut product = P::poly_int(c, 1, t)?;
    while let Some((f, k)) = power_list.pop() {
        let productf = P::mul(c, &product, &f)?;
        let r = P::rem(c, a, &productf)?;
        if P::is_zero(c, &r) {
            n += k;
            product = productf;
        }
    }
    Ok(n)
}

/// `order_at_oo(a, d, t)`: `deg(d) - deg(a)` (`INF` for zero).
pub fn order_at_oo(c: &Context, a: &Poly, d: &Poly, t: &Expr) -> Result<i64> {
    if P::is_zero(c, a) {
        return Ok(INF);
    }
    Ok(P::deg_in(d, t)? - P::deg_in(a, t)?)
}

/// An order difference with `oo - x == oo`.
pub fn ord_sub(a: i64, b: i64) -> i64 {
    if a >= INF / 2 && b < INF / 2 {
        INF
    } else if b >= INF / 2 && a < INF / 2 {
        -INF
    } else {
        a - b
    }
}
