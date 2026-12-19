//! Analytic oscillatory tails for the two lowest inverse powers. Avoid
//! convergence extrapolation over many panels when Si and Ci give the
//! answer directly. The sign and the half-line are checked symbolically.
use super::*;

fn rational(e: &Expr) -> Option<f64> {
    let n = e.as_number()?;
    let v = n.to_f64();
    (n.is_exact() && v.is_finite()).then_some(v)
}

impl Evaluator<'_> {
    pub(super) fn elementary_osc_tail(
        self,
        f: &Expr,
        x: &Expr,
        lo: &Expr,
        hi: &Expr,
    ) -> Option<Expr> {
        let c = self;
        let (end, reflected) = match (lo.node(), hi.node()) {
            (_, Node::Special(Special::Infinity)) if rational(lo)? > 0.0 => (lo.clone(), false),
            (Node::Special(Special::NegativeInfinity), _) if rational(hi)? < 0.0 => {
                (c.neg_(hi), true)
            }
            _ => return None,
        };
        let mut amp = c.one();
        let mut power = None;
        let mut trig = None;
        let factors = match f.node() {
            Node::Mul(a) => a,
            _ => return None,
        };
        for factor in factors {
            match factor.node() {
                Node::Pow([base, exp]) if base == x && power.is_none() => {
                    power = match exp.as_number()?.as_integer()?.to_i64()? {
                        -1 => Some(1),
                        -2 => Some(2),
                        _ => return None,
                    };
                }
                Node::Func(s @ (Func::Sin | Func::Cos), a) if trig.is_none() => {
                    trig = Some((*s, &a[0]));
                }
                _ if rational(factor).is_some() => amp = c.mul_(vec![amp, factor.clone()]),
                _ => return None,
            }
        }
        let (trig, arg) = trig?;
        let power = power?;
        let (mut phase, dep) = c.indep_add(arg, x);
        rational(&phase)?;
        let (mut freq, only_x) = c.indep_mul(&dep, x);
        if &only_x != x {
            return None;
        }
        let pi = c.special(Special::Pi);
        let approx = rational(&freq).or_else(|| {
            let (scale, atom) = c.indep_mul(&freq, &pi);
            if atom != pi {
                return None;
            }
            Some(rational(&scale)? * std::f64::consts::PI)
        })?;
        // Leave extreme arguments to the existing path. This is a cost
        // filter only; the actual signs and all formulae below are exact.
        if !(0.0625..=64.0).contains(&(approx.abs() * rational(&end)?)) {
            return None;
        }
        if reflected && power == 1 {
            amp = c.neg_(&amp);
        }
        if reflected {
            freq = c.neg_(&freq);
        }
        if (approx < 0.0) != reflected {
            phase = c.neg_(&phase);
            freq = c.neg_(&freq);
            if trig == Func::Sin {
                amp = c.neg_(&amp);
            }
        }
        let at = c.mul_(vec![freq.clone(), end.clone()]);
        let fun = |f, a: &Expr| c.func_(f, vec![a.clone()]);
        let mut s = c.sub_(&c.mul_(vec![c.half(), pi]), &fun(Func::Si, &at));
        let mut t = c.neg_(&fun(Func::Ci, &at));
        if power == 2 {
            let s2 = c.add_(vec![
                c.div_(&fun(Func::Sin, &at), &end),
                c.mul_(vec![freq.clone(), t]),
            ]);
            t = c.sub_(&c.div_(&fun(Func::Cos, &at), &end), &c.mul_(vec![freq, s]));
            s = s2;
        }
        let (a, b) = (fun(Func::Sin, &phase), fun(Func::Cos, &phase));
        let sum = if trig == Func::Sin {
            c.add_(vec![c.mul_(vec![b, s]), c.mul_(vec![a, t])])
        } else {
            c.sub_(&c.mul_(vec![b, t]), &c.mul_(vec![a, s]))
        };
        Some(c.mul_(vec![amp, sum]))
    }
}
