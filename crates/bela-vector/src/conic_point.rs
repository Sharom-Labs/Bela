//! A rational point on a conic `a*x**2 + b*x*y + c*y**2 + d*x + e*y + f`,
//! as SymPy's `ImplicitRegion._regular_point_parabola` and
//! `_regular_point_ellipse` (Hillgarter, "Rational Points on Conics"): the
//! ellipse case reduces the conic to `a2*x**2 + b2*y**2 + c2*z**2 = 0` and
//! takes a solution of that ternary quadratic from `diophantine`.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed, Zero};

use super::value_error;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::number::{Integer, Number};

fn no_point() -> Error {
    value_error("Rational Point on the conic does not exist")
}

/// `e == 0` as SymPy's structural `==` (a `Float` zero isn't `0`).
fn is_int_zero(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(i)) if i.is_zero())
}

/// `bool(e > 0)` (`positive`) or `bool(e < 0)` for a number; SymPy raises
/// for an undecidable relational.
fn sign_test(e: &Expr, positive: bool) -> Result<bool> {
    match e.as_number() {
        Some(n) => Ok(if positive {
            n.is_positive()
        } else {
            n.is_negative()
        }),
        None => Err(Error::Type(
            "cannot determine truth value of Relational".into(),
        )),
    }
}

/// `Rational(e).limit_denominator(10**12)` as `(p, q)`.
fn limited_rational(e: &Expr) -> Result<(BigInt, BigInt)> {
    let Some(n) = e.as_number() else {
        return Err(Error::Type(format!("invalid input: {e}")));
    };
    let r = n.exact_value().ok_or_else(bela_core::number::too_large)?;
    Ok(crate::build::rational_support::limit_denominator(
        r.numer(),
        r.denom(),
        &BigInt::from(10u64.pow(12)),
    ))
}

/// `sign(n)*core(abs(n), 2)` and `sqrt(n/that)`.
fn square_free_part(n: &BigInt) -> (BigInt, BigInt) {
    let c = bela_ntheory::factor::core(&n.abs(), 2);
    let s = if n.is_negative() { -c } else { c };
    let r = (n / &s).sqrt();
    (s, r)
}

/// How far `for i in S.Integers` looks before giving up (SymPy loops on).
const INTEGER_SEARCH: usize = 100_000;

/// `iter(S.Integers)`: 0, 1, -1, 2, -2, ...
fn integers_in_order() -> impl Iterator<Item = BigInt> {
    std::iter::once(BigInt::zero()).chain((1u64..).flat_map(|n| {
        let n = BigInt::from(n);
        [n.clone(), -n]
    }))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ConicPointContextInternal {
    /// `(a, d) != (0, 0)`.
    fn pair_nonzero(a: &Expr, b: &Expr) -> bool;
    /// `ImplicitRegion._regular_point_parabola(a, b, c, d, e, f)`.
    fn conic_point_parabola(&self, k: &[Expr; 6]) -> Result<(Expr, Expr)>;
    /// `ImplicitRegion._regular_point_ellipse(a, b, c, d, e, f)`.
    fn conic_point_ellipse(&self, k: &[Expr; 6]) -> Result<(Expr, Expr)>;
    /// `next(iter(Complement(S.Integers, solveset(Eq(e, 0), p,
    /// S.Integers))))`: the first integer in `S.Integers`' order (0, 1,
    /// -1, 2, ...) that isn't a root of `e`; `None` when every integer is.
    fn first_integer_avoiding(&self, e: &Expr, p: &Expr) -> Result<Option<Expr>>;
}

impl ConicPointContextInternal for crate::Context {
    fn pair_nonzero(a: &Expr, b: &Expr) -> bool {
        !(is_int_zero(a) && is_int_zero(b))
    }
    fn conic_point_parabola(&self, k: &[Expr; 6]) -> Result<(Expr, Expr)> {
        let [a, b, c, d, e, f] = k;
        let (two, four) = (self.int(2), self.int(4));
        let ok = Self::pair_nonzero(a, d)
            && Self::pair_nonzero(c, e)
            && self.pow_(b, &two) == self.mul_(vec![four.clone(), a.clone(), c.clone()])
            && Self::pair_nonzero(a, c);
        if !ok {
            return Err(no_point());
        }
        // (d', f') from the variable whose square appears.
        let solve = |p: &Expr, q: &Expr, u: &Expr| -> Option<(Expr, Expr)> {
            // d' = 4*p*q - 2*b*u, f' = 4*p*f - u**2
            let d_dash = self.sub_(
                &self.mul_(vec![four.clone(), p.clone(), q.clone()]),
                &self.mul_(vec![two.clone(), b.clone(), u.clone()]),
            );
            let f_dash = self.sub_(
                &self.mul_(vec![four.clone(), p.clone(), f.clone()]),
                &self.pow_(u, &two),
            );
            if is_int_zero(&d_dash) {
                return None;
            }
            let v = self.neg_(&self.div_(&f_dash, &d_dash));
            let w = self.neg_(&self.div_(
                &self.add_(vec![u.clone(), self.mul_(vec![b.clone(), v.clone()])]),
                &self.mul_(vec![two.clone(), p.clone()]),
            ));
            Some((v, w))
        };
        let r = if !is_int_zero(a) {
            solve(a, e, d).map(|(y, x)| (x, y))
        } else if !is_int_zero(c) {
            solve(c, d, e)
        } else {
            None
        };
        r.ok_or_else(no_point)
    }
    fn conic_point_ellipse(&self, k: &[Expr; 6]) -> Result<(Expr, Expr)> {
        let [a, b, c, d, e, f] = k;
        let i = |v: i64| self.int(v);
        let m = |v: Vec<Expr>| self.mul_(v);
        let sq = |v: &Expr| self.pow_(v, &i(2));
        let dd = self.sub_(&m(vec![i(4), a.clone(), c.clone()]), &sq(b));
        // `if not D`: only a zero number is falsy.
        if matches!(dd.as_number(), Some(n) if n.is_zero()) {
            return Err(no_point());
        }
        let (kk, ll) = if is_int_zero(a) && is_int_zero(c) {
            (
                i(-1),
                m(vec![
                    i(4),
                    self.sub_(
                        &m(vec![d.clone(), e.clone()]),
                        &m(vec![b.clone(), f.clone()]),
                    ),
                ]),
            )
        } else if !is_int_zero(c) {
            let l = self.add_(vec![
                m(vec![i(4), sq(c), sq(d)]),
                m(vec![i(-4), b.clone(), c.clone(), d.clone(), e.clone()]),
                m(vec![i(4), a.clone(), c.clone(), sq(e)]),
                m(vec![i(4), sq(b), c.clone(), f.clone()]),
                m(vec![i(-16), a.clone(), sq(c), f.clone()]),
            ]);
            (dd.clone(), l)
        } else {
            let l = self.add_(vec![
                m(vec![i(4), sq(a), sq(e)]),
                m(vec![i(-4), b.clone(), a.clone(), d.clone(), e.clone()]),
                m(vec![i(4), sq(b), a.clone(), f.clone()]),
            ]);
            (dd.clone(), l)
        };
        if is_int_zero(&ll) || (sign_test(&kk, true)? && sign_test(&ll, false)?) {
            return Err(no_point());
        }
        let (k1, k2) = limited_rational(&kk)?;
        let (l1, l2) = limited_rational(&ll)?;
        let kq = self.rational(Integer::from_big(k1.clone()), Integer::from_big(k2.clone()))?;
        let g = k2.gcd(&l2);
        let a1 = &l2 * &k2 / &g;
        let b1 = &k1 * &l2 / &g;
        let c1 = -(&l1 * &k2) / &g;
        let (mut a2, r1) = square_free_part(&a1);
        let (mut b2, r2) = square_free_part(&b1);
        let (mut c2, r3) = square_free_part(&c1);
        let g = a2.gcd(&b2).gcd(&c2);
        a2 /= &g;
        b2 /= &g;
        c2 /= &g;
        let g1 = a2.gcd(&b2);
        a2 /= &g1;
        b2 /= &g1;
        c2 *= &g1;
        let g2 = a2.gcd(&c2);
        a2 /= &g2;
        b2 *= &g2;
        c2 /= &g2;
        let g3 = b2.gcd(&c2);
        a2 *= &g3;
        b2 /= &g3;
        c2 /= &g3;
        let (sx, sy, sz) = (self.symbol("x"), self.symbol("y"), self.symbol("z"));
        let eq = self.add_(vec![
            m(vec![self.big(a2), sq(&sx)]),
            m(vec![self.big(b2), sq(&sy)]),
            m(vec![self.big(c2), sq(&sz)]),
        ]);
        let solutions = crate::ext::solve::diophantine(self, &eq, None, None, false)?;
        if solutions.is_empty() {
            return Err(no_point());
        }
        let (mut x, mut y, mut z) = (sx, sy, sz);
        let mut flag = false;
        for sol in &solutions {
            let syms = self.free_symbols_sorted(&self.tuple_(sol.clone()));
            let mut rep: Vec<(Expr, Expr)> = syms.iter().map(|s| (s.clone(), i(3))).collect();
            let sol_z = &sol[2];
            if is_int_zero(sol_z) {
                flag = true;
                continue;
            }
            if matches!(sol_z.as_number(), Some(Number::Integer(_))) {
                continue;
            }
            let syms_z = self.free_symbols_sorted(sol_z);
            let set = |s: &mut Vec<(Expr, Expr)>, k: &Expr, v: Expr| {
                if let Some(p) = s.iter_mut().find(|(o, _)| o == k) {
                    p.1 = v;
                }
            };
            if syms_z.len() == 1 {
                let p = &syms_z[0];
                let v = self
                    .first_integer_avoiding(sol_z, p)?
                    .ok_or_else(|| Error::Index("StopIteration".into()))?;
                set(&mut rep, p, v);
            }
            if syms_z.len() == 2 {
                let mut pq = syms_z.clone();
                crate::order::ordered(&mut pq);
                let (p, q) = (&pq[0], &pq[1]);
                let mut found = false;
                for n in integers_in_order().take(INTEGER_SEARCH) {
                    let iv = self.big(n);
                    let sub = self.subs_(sol_z, p, &iv)?;
                    if let Some(v) = self.first_integer_avoiding(&sub, q)? {
                        set(&mut rep, p, iv);
                        set(&mut rep, q, v);
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Err(Error::NotImplemented(
                        "no integer parameters giving a nonzero z".into(),
                    ));
                }
            }
            if !syms.is_empty() {
                x = self.subs_dict(&sol[0], &rep)?;
                y = self.subs_dict(&sol[1], &rep)?;
                z = self.subs_dict(&sol[2], &rep)?;
            } else {
                (x, y, z) = (sol[0].clone(), sol[1].clone(), sol[2].clone());
            }
            flag = false;
            break;
        }
        if flag {
            return Err(no_point());
        }
        let x = self.div_(&m(vec![x, self.big(g3)]), &self.big(r1));
        let y = self.div_(&m(vec![y, self.big(g2)]), &self.big(r2));
        let z = self.div_(&m(vec![z, self.big(g1)]), &self.big(r3));
        let (x, y) = (self.div_(&x, &z), self.div_(&y, &z));
        let two = i(2);
        Ok(if is_int_zero(a) && is_int_zero(c) {
            let den = m(vec![two.clone(), b.clone()]);
            let e2 = m(vec![two.clone(), e.clone()]);
            let d2 = m(vec![two.clone(), d.clone()]);
            (
                self.div_(
                    &self.sub_(&self.add_(vec![x.clone(), y.clone()]), &e2),
                    &den,
                ),
                self.div_(&self.sub_(&self.sub_(&x, &y), &d2), &den),
            )
        } else if !is_int_zero(c) {
            let x_reg = self.div_(
                &self.add_(vec![
                    x.clone(),
                    m(vec![i(-2), d.clone(), c.clone()]),
                    m(vec![b.clone(), e.clone()]),
                ]),
                &kq,
            );
            let y_reg = self.div_(
                &self.add_(vec![
                    y,
                    self.neg_(&m(vec![b.clone(), x_reg.clone()])),
                    self.neg_(e),
                ]),
                &m(vec![two, c.clone()]),
            );
            (x_reg, y_reg)
        } else {
            let y_reg = self.div_(
                &self.add_(vec![
                    x.clone(),
                    m(vec![i(-2), e.clone(), a.clone()]),
                    m(vec![b.clone(), d.clone()]),
                ]),
                &kq,
            );
            let x_reg = self.div_(
                &self.add_(vec![
                    y,
                    self.neg_(&m(vec![b.clone(), y_reg.clone()])),
                    self.neg_(d),
                ]),
                &m(vec![two, a.clone()]),
            );
            (x_reg, y_reg)
        })
    }
    fn first_integer_avoiding(&self, e: &Expr, p: &Expr) -> Result<Option<Expr>> {
        let integers = self.set_singleton(Compound::Integers);
        let roots = crate::ext::solve::solveset(self, e, p, &integers)?;
        let excluded: Vec<Expr> = match roots.node() {
            Node::Compound(Compound::EmptySet, _) => vec![],
            Node::Compound(Compound::FiniteSet, a) => a.to_vec(),
            Node::Compound(Compound::Integers, _) => return Ok(None),
            _ => {
                return Err(Error::NotImplemented(format!(
                    "iterating the integers outside {roots}"
                )));
            }
        };
        Ok(integers_in_order()
            .map(|n| self.big(n))
            .find(|n| !excluded.contains(n)))
    }
}
