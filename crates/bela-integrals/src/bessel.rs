//! bela extension (not in SymPy 1.14): antiderivatives of a power times a
//! Bessel function, right on every sheet.
//!
//! The Meijer G form of an antiderivative of `K_n(x)` or `Y_n(x)` is a
//! function of `x**2`, so it is wrong for half of the complex plane. For a
//! solution `C_v` of Bessel's equation (DLMF 10.22.1, 10.22.2, and 11.9),
//!
//! ```text
//! d/dz (z**(v+1)*C_(v+1)) =  z**(v+1)*C_v
//! d/dz (z**(1-v)*C_(v-1)) = -z**(1-v)*C_v
//! d/dz (z**(m+1)/(m-v+1)*(C_v*h(m-1) - z/(m+v+1)*C_(v-1)*h(m))) = z**m*C_v
//! h(m-1) = 1F2(1; (m-v+3)/2, (m+v+1)/2; -z**2/4)
//! h(m)   = 1F2(1; (m-v+3)/2, (m+v+3)/2; -z**2/4)
//! ```
//!
//! where `h` is a Lommel function (a Struve function for `m = v`) without its
//! power of `z`, and is entire. The modified functions differ by signs. Two
//! steps in the order change the power by 2 with the order kept, which brings
//! some powers to the first two relations; the third holds for all others
//! unless `m - v` or `m + v` is a negative odd integer. Every function keeps
//! its own argument, so nothing changes sheet.
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::has;

/// The largest number of steps of 2 in the power.
const MOST_STEPS: i64 = 50;

/// The signs in the relations of a kind of Bessel function.
struct Kind {
    function: Func,
    /// Of `z**2` in the argument of `h`: -1 for the modified functions.
    square: i64,
    /// Of a change of the order by 1: -1 for `K`.
    shift: i64,
}

impl Kind {
    fn of(function: Func) -> Option<Self> {
        let (square, shift) = match function {
            Func::Besselj | Func::Bessely | Func::Hankel1 | Func::Hankel2 => (1, 1),
            Func::Besseli => (-1, 1),
            Func::Besselk => (-1, -1),
            _ => return None,
        };
        Some(Self {
            function,
            square,
            shift,
        })
    }
}

/// `C_v(scale*t)` with `t = base**q`.
struct Bessel<'a> {
    kind: Kind,
    order: &'a Expr,
    argument: &'a Expr,
    scale: Expr,
    base: Expr,
    q: Expr,
}

impl Bessel<'_> {
    fn function(&self, c: &Context, shift: i64) -> Expr {
        let order = c.add_(vec![self.order.clone(), c.int(shift)]);
        c.func_(self.kind.function, vec![order, self.argument.clone()])
    }

    fn power(&self, c: &Context, power: &Expr) -> Expr {
        c.pow_(
            &self.base,
            &c.expand_mul_(&c.mul_(vec![self.q.clone(), power.clone()])),
        )
    }

    /// The antiderivative of `t**m*C_v(scale*t)` in `t`.
    fn primitive(&self, c: &Context, m: &Expr) -> Result<Option<Expr>> {
        let v = self.order;
        let one = c.one();
        let steps = |target: &Expr| {
            let twice = c.expand_mul_(&c.sub_(m, target));
            let n = twice.as_number()?.as_integer()?.to_i64()?;
            (n % 2 == 0 && n.abs() <= 2 * MOST_STEPS).then_some(n / 2)
        };
        let next = c.add_(vec![v.clone(), one.clone()]);
        let previous = c.sub_(&one, v);
        if let Some(n) = steps(&next).filter(|n| *n >= 0) {
            let end = c.mul_(vec![
                c.int(self.kind.shift),
                self.power(c, &next),
                self.function(c, 1),
                c.pow_(&self.scale, &c.int(-1)),
            ]);
            return Ok(Some(self.climb(c, m, n, &end)));
        }
        if let Some(n) = steps(&previous).filter(|n| *n >= 0) {
            let end = c.mul_(vec![
                c.int(-self.kind.square * self.kind.shift),
                self.power(c, &previous),
                self.function(c, -1),
                c.pow_(&self.scale, &c.int(-1)),
            ]);
            return Ok(Some(self.climb(c, m, n, &end)));
        }
        self.lommel(c, m)
    }

    /// The antiderivative of `t**m*C_v(scale*t)` with Lommel functions.
    fn lommel(&self, c: &Context, m: &Expr) -> Result<Option<Expr>> {
        // With the order lowered or raised by 1: `v` or `-v` in the relation.
        let lower = c.sub_(self.order, &c.one());
        let (v, shift, sign) = if facts(&lower).nonnegative() == Some(true) {
            (self.order.clone(), -1, -self.kind.shift)
        } else {
            (c.neg_(self.order), 1, self.kind.square * self.kind.shift)
        };
        let m1 = c.add_(vec![m.clone(), c.one()]);
        let below = c.expand_mul_(&c.sub_(&m1, &v));
        let above = c.expand_mul_(&c.add_(vec![m1.clone(), v]));
        let half = |e: &Expr, k: i64| {
            c.expand_mul_(&c.mul_(vec![c.mj_rat(1, 2), c.add_(vec![e.clone(), c.int(k)])]))
        };
        for e in [&below, &above] {
            if facts(e).positive() != Some(true)
                && facts(e).even() != Some(false)
                && facts(&half(e, 0)).integer() != Some(false)
            {
                return Ok(None);
            }
        }
        let square = c.mul_(vec![
            c.mj_rat(-self.kind.square, 4),
            c.pow_(&self.scale, &c.int(2)),
            self.power(c, &c.int(2)),
        ]);
        let h = |k: i64| {
            c.hyper_new(
                &[c.one()],
                &[half(&below, 2), half(&above, k)],
                &square,
                true,
            )
        };
        let m2 = c.add_(vec![m.clone(), c.int(2)]);
        Ok(Some(c.add_(vec![
            c.div_(
                &c.mul_(vec![self.power(c, &m1), self.function(c, 0), h(0)?]),
                &below,
            ),
            c.div_(
                &c.mul_(vec![
                    c.int(sign),
                    self.scale.clone(),
                    self.power(c, &m2),
                    self.function(c, shift),
                    h(2)?,
                ]),
                &c.mul_(vec![below.clone(), above]),
            ),
        ])))
    }

    /// The antiderivative for the power `m` from that for `m - 2*n`, `end`.
    ///
    /// Two steps in the order relate them:
    /// `A(m) = t**m*C_(v+1) + (m-v-1)*t**(m-1)*C_v - (m-v-1)*(m+v-1)*A(m-2)`.
    fn climb(&self, c: &Context, m: &Expr, n: i64, end: &Expr) -> Expr {
        let v = self.order;
        let (mut first, mut second) = (vec![], vec![]);
        let mut factor = c.one();
        for k in 0..n {
            let at =
                |v: &Expr, k: i64| c.expand_mul_(&c.add_(vec![m.clone(), v.clone(), c.int(k)]));
            let below = at(&c.neg_(v), -2 * k - 1);
            let above = at(v, -2 * k - 1);
            first.push(c.mul_(vec![
                factor.clone(),
                c.int(self.kind.shift),
                self.power(c, &at(&c.zero(), -2 * k)),
                c.pow_(&self.scale, &c.int(-1)),
            ]));
            factor = c.mul_(vec![
                factor,
                c.int(self.kind.square),
                below,
                c.pow_(&self.scale, &c.int(-2)),
            ]);
            second.push(c.mul_(vec![
                factor.clone(),
                self.power(c, &at(&c.zero(), -2 * k - 1)),
            ]));
            factor = c.neg_(&c.mul_(vec![factor, above]));
        }
        c.add_(vec![
            c.mul_(vec![c.add_(first), self.function(c, 1)]),
            c.mul_(vec![c.add_(second), self.function(c, 0)]),
            c.mul_(vec![factor, end.clone()]),
        ])
    }
}

/// The antiderivative of a Bessel function of `a*x**q` or `a*x + b` times
/// powers of `x`, if one of the relations above gives it.
pub(crate) fn primitive(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    let mut found = None;
    let (mut constants, mut rest) = (vec![], vec![]);
    for factor in c.make_mul_args(f) {
        if !has(&factor, x) {
            constants.push(factor);
        } else if let Node::Func(function, args) = factor.node()
            && let Some(kind) = Kind::of(*function)
        {
            if found.is_some() || has(&args[0], x) {
                return Ok(None);
            }
            found = Some((kind, args[0].clone(), args[1].clone()));
        } else {
            rest.push(factor);
        }
    }
    let Some((kind, order, argument)) = found else {
        return Ok(None);
    };
    let (scale, dependent) = c.indep_mul(&argument, x);
    let (scale, base, q) = match dependent.node() {
        _ if dependent == *x => (scale, x.clone(), c.one()),
        Node::Pow([base, q]) if base == x && !has(q, x) => (scale, x.clone(), q.clone()),
        _ => match c.linear_coeffs(&argument, std::slice::from_ref(x)) {
            Some(parts) if !has(&parts[0], x) && !has(&parts[1], x) => {
                let shift = c.div_(&parts[1], &parts[0]);
                (parts[0].clone(), c.add_(vec![x.clone(), shift]), c.one())
            }
            _ => return Ok(None),
        },
    };
    if facts(&order).finite() == Some(false) || facts(&scale).finite() == Some(false) {
        return Ok(None);
    }
    let nonzero = |e: &Expr| facts(e).zero() == Some(false);
    // `K_v(0)` and `Y_v(0)` are infinite: `scale = 0` has no antiderivative.
    let entire = matches!(kind.function, Func::Besselj | Func::Besseli);
    if !nonzero(&q) || (entire && !nonzero(&scale)) {
        return Ok(None);
    }
    let t = c.dummy(Some("t"), &[], None)?;
    let mut rest = c.mul_(rest);
    if base != *x {
        rest = c.subs(&rest, x, &c.add_(vec![t.clone(), c.sub_(x, &base)]))?;
    } else {
        rest = c.subs(&rest, x, &t)?;
    }
    let bessel = Bessel {
        kind,
        order: &order,
        argument: &argument,
        scale,
        base,
        q,
    };
    let mut parts = vec![];
    for term in c.make_add_args(&c.expand(&rest)?) {
        let (coefficient, power) = c.indep_mul(&term, &t);
        let (power_base, power) = c.as_base_exp(&power);
        let power = match () {
            () if power_base.is_one() => c.zero(),
            () if power_base == t && !has(&power, &t) => power,
            () => return Ok(None),
        };
        // x**p dx = t**((p + 1)/q - 1) dt/q for t = x**q
        let p1 = c.add_(vec![power, c.one()]);
        let m = c.expand_mul_(&c.sub_(&c.div_(&p1, &bessel.q), &c.one()));
        let Some(found) = bessel.primitive(c, &m)? else {
            return Ok(None);
        };
        parts.push(c.div_(&c.mul_(vec![coefficient, found]), &bessel.q));
    }
    constants.push(c.add_(parts));
    let value = c.mul_(constants);
    Ok((!crate::undefined(&value)).then_some(value))
}
