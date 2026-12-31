use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

#[cfg(test)]
#[path = "pair_rebuild_tests.rs"]
mod pair_rebuild_tests;

// In this restricted scalar normal form Add can only reorder the two terms,
// combine equal rational-coefficient terms into one, or leave them unchanged.
// No flattening of nested sums, numeric powers, opaque postprocessors, or held
// products can introduce different factors before the existing rejection test.
fn plain_pair_term(e: &Expr) -> bool {
    fn scalar_arg(e: &Expr) -> bool {
        crate::per_node::holds_throughout(e, &|n| match n.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_))
            | Node::Special(Special::Pi | Special::E | Special::ImaginaryUnit)
            | Node::Add(_)
            | Node::Mul(_)
            | Node::Func(Func::Sin | Func::Cos, _)
            | Node::Pow(_) => true,
            Node::Symbol(s) => s.subclass().is_none(),
            _ => false,
        })
    }
    fn factor(e: &Expr) -> bool {
        match e.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_)) => true,
            Node::Symbol(s) => s.subclass().is_none(),
            Node::Func(Func::Sin | Func::Cos, xs) => xs.iter().all(scalar_arg),
            Node::Pow([b, p]) => {
                (matches!(b.node(), Node::Symbol(s) if s.subclass().is_none())
                    || matches!(b.node(), Node::Func(Func::Sin | Func::Cos, xs) if xs.iter().all(scalar_arg)))
                    && matches!(
                        p.node(),
                        Node::Number(Number::Integer(_) | Number::Rational(_))
                    )
                    && !p.is_zero()
                    && !p.is_one()
            }
            _ => false,
        }
    }
    match e.node() {
        Node::Mul(xs) => xs.iter().all(factor),
        _ => factor(e),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FuSumRulesContextInternal {
    /// `process_common_addends(rv, do, key2, key1=True)`.
    fn process_common_addends(
        &self,
        rv: &Expr,
        do_: &dyn Fn(&Expr) -> Result<Expr>,
        key2: Option<Key2<'_>>,
    ) -> Result<Expr>;
    /// The pairwise search of `TR9` and `TR10i` (their inner `do`).
    fn pair_do(&self, rv: &Expr, two: bool) -> Result<Expr>;
    /// `TR9`: sums of cos or sin to products.
    fn tr9(&self, rv: &Expr) -> Result<Expr>;
}

impl FuSumRulesContextInternal for crate::Context {
    fn process_common_addends(
        &self,
        rv: &Expr,
        do_: &dyn Fn(&Expr) -> Result<Expr>,
        key2: Option<Key2<'_>>,
    ) -> Result<Expr> {
        #[allow(clippy::type_complexity)]
        let mut absc: Vec<((Expr, Vec<Expr>), Vec<Expr>)> = vec![];
        for a in sympy_args(rv) {
            let (c, a) = self.as_coeff_mul(&a);
            let (c, a) = if c.is_negative() {
                (c.neg(), self.neg_(&a))
            } else {
                (c, a)
            };
            let k = (c.expr(self), key2.map_or_else(Vec::new, |f| f(&a)));
            match absc.iter_mut().find(|(kk, _)| *kk == k) {
                Some(slot) => slot.1.push(a),
                None => absc.push((k, vec![a])),
            }
        }
        let mut args = vec![];
        let mut hit = false;
        for ((c, _), v) in absc {
            if v.len() > 1 {
                let mut e = self.add_unevaluated(v)?;
                let new = do_(&e)?;
                if new != e {
                    e = new;
                    hit = true;
                }
                args.push(self.fm(&c, &e));
            } else {
                args.push(self.fm(&c, &v[0]));
            }
        }
        if hit {
            return Ok(self.add_(args));
        }
        Ok(rv.clone())
    }
    fn pair_do(&self, rv: &Expr, two: bool) -> Result<Expr> {
        #[cfg(feature = "fu-profile")]
        let _profile = crate::fu_profile::Span::new("pair_do", 0, rv);
        if !is_add(rv) {
            return Ok(rv.clone());
        }
        let mut args = sympy_args(rv);
        ordered(&mut args);
        if args.len() != 2 {
            let native = two && !rv.needs_host() && !rv.has_impure_opaque() && !rv.maybe_nc();
            let mut eligible: Vec<bool> = if native {
                args.iter().map(plain_pair_term).collect()
            } else {
                vec![]
            };
            let mut args: Vec<Option<Expr>> = args.into_iter().map(Some).collect();
            let mut hit = false;
            for i in 0..args.len() {
                let Some(ai) = args[i].clone() else { continue };
                for j in i + 1..args.len() {
                    let Some(aj) = args[j].clone() else { continue };
                    crate::recursion::go_on()?;
                    // The same exact rejection as the two-term path, before
                    // allocating an otherwise unused Add. Keep pair order and
                    // every potentially matching pair on the original path.
                    if native
                        && eligible[i]
                        && eligible[j]
                        && self.trig_split_cannot_match(&ai, &aj)
                    {
                        continue;
                    }
                    bela_core::interrupt::check_work()?;
                    let was = {
                        #[cfg(feature = "fu-profile")]
                        let _profile = crate::fu_profile::Span::new("pair_add", 0, &ai);
                        self.fa(&ai, &aj)
                    };
                    let new = self.pair_do(&was, two)?;
                    if new != was {
                        if native {
                            eligible[i] = plain_pair_term(&new);
                        }
                        args[i] = Some(new);
                        args[j] = None;
                        hit = true;
                        break;
                    }
                }
            }
            let mut rv = rv.clone();
            if hit {
                rv = self.add_(
                    args.into_iter()
                        .flatten()
                        .filter(|x| !x.is_zero())
                        .collect(),
                );
                if is_add(&rv) {
                    rv = self.pair_do(&rv, two)?;
                }
            }
            return Ok(rv);
        }
        if self.trig_split_cannot_match(&args[0], &args[1]) {
            return Ok(rv.clone());
        }
        let Some((gcd, n1, n2, a, b, flag)) = self.trig_split(&args[0], &args[1], two)? else {
            return Ok(rv.clone());
        };
        let two_e = self.fi(2);
        let half = |x: &Expr| self.div_(x, &two_e);
        if !two {
            // TR9
            let (mut a, mut b) = (a, b);
            if flag {
                if n1 == n2 {
                    let mut r = self.fm(&gcd, &self.fi(n1));
                    r = self.fm(&r, &two_e);
                    r = self.fm(&r, &self.ff(Func::Cos, &half(&self.fa(&a, &b))));
                    r = self.fm(&r, &self.ff(Func::Cos, &half(&self.sub_(&a, &b))));
                    return Ok(r);
                }
                if n1 < 0 {
                    std::mem::swap(&mut a, &mut b);
                }
                let mut r = self.fm(&self.fi(-2), &gcd);
                r = self.fm(&r, &self.ff(Func::Sin, &half(&self.fa(&a, &b))));
                r = self.fm(&r, &self.ff(Func::Sin, &half(&self.sub_(&a, &b))));
                return Ok(r);
            }
            if n1 == n2 {
                let mut r = self.fm(&gcd, &self.fi(n1));
                r = self.fm(&r, &two_e);
                r = self.fm(&r, &self.ff(Func::Sin, &half(&self.fa(&a, &b))));
                r = self.fm(&r, &self.ff(Func::Cos, &half(&self.sub_(&a, &b))));
                return Ok(r);
            }
            if n1 < 0 {
                std::mem::swap(&mut a, &mut b);
            }
            let mut r = self.fm(&two_e, &gcd);
            r = self.fm(&r, &self.ff(Func::Cos, &half(&self.fa(&a, &b))));
            r = self.fm(&r, &self.ff(Func::Sin, &half(&self.sub_(&a, &b))));
            return Ok(r);
        }
        // TR10i
        let gcd = self.fm(&self.fi(n1), &gcd);
        Ok(if flag {
            if n1 == n2 {
                self.fm(&gcd, &self.ff(Func::Cos, &self.sub_(&a, &b)))
            } else {
                self.fm(&gcd, &self.ff(Func::Cos, &self.fa(&a, &b)))
            }
        } else if n1 == n2 {
            self.fm(&gcd, &self.ff(Func::Sin, &self.fa(&a, &b)))
        } else {
            self.fm(&gcd, &self.ff(Func::Sin, &self.sub_(&b, &a)))
        })
    }
    fn tr9(&self, rv: &Expr) -> Result<Expr> {
        self.bu(rv, &mut |rv| {
            if !is_add(rv) {
                return Ok(rv.clone());
            }
            self.process_common_addends(rv, &|x| self.pair_do(x, false), None)
        })
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_6.rs"));
