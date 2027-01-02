use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// Recognize a removable exponential-scale quotient before the ordinary
/// factor expansions lose the flat numerator. For u = -a/x^p on the
/// positive real ray, (exp(exp(u))-1)/exp(u) = 1 + O(exp(u)); the error
/// is smaller than every ordinary power. No conclusion on other rays.
fn flat_exp_quotient(c: &Context, args: &[Expr], x: &Expr, cdir: &Expr) -> Result<bool> {
    if args.len() != 2 || !is_symbol(x) || !(cdir.is_zero() || cdir.is_one()) {
        return Ok(false);
    }
    for (growth, shifted) in [(&args[0], &args[1]), (&args[1], &args[0])] {
        let Node::Func(Func::Exp, v) = growth.node() else {
            continue;
        };
        let Node::Add(terms) = shifted.node() else {
            continue;
        };
        if terms.len() != 2 || !terms.contains(&c.int(-1)) {
            continue;
        }
        let (a, pole) = c.as_coeff_mul(&v[0]);
        if !a.is_rational() || a.is_negative() || a.is_zero() {
            continue;
        }
        if !matches!(pole.node(), Node::Pow([base, p]) if base == x
            && matches!(p.as_number(), Some(Number::Integer(_))) && negative(p) == Some(true))
        {
            continue;
        }
        let decay = c.func_r(Func::Exp, vec![c.neg_(&v[0])])?;
        let outer = c.func_r(Func::Exp, vec![decay])?;
        if terms.contains(&outer) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The power of `|x|` that `x**power` grows like: an imaginary part of a number
/// only turns the value.
fn size(c: &Context, power: &Expr) -> Expr {
    if crate::assume::is_number(power) && facts(power).real() == Some(false) {
        c.re_(power)
    } else {
        power.clone()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticNseriesMultiplicationContextInternal {
    /// `Mul._eval_nseries`.
    fn mul_eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
}

impl AsymptoticNseriesMultiplicationContextInternal for crate::Context {
    fn mul_eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let args = sympy_args(e);
        if matches!(n.as_number(), Some(Number::Integer(_)))
            && positive(n) == Some(true)
            && logx.is_none()
            && flat_exp_quotient(self, &args, x, cdir)?
        {
            return self.add_r(vec![
                self.one(),
                self.asymptotic_order_x(&self.pow_r(x, n)?, x)?,
            ]);
        }
        let mut n = n.clone();
        let mut ords: Vec<(Expr, Expr)> = vec![];
        let sum_n0 = |ords: &[(Expr, Expr)]| -> Result<Expr> {
            let terms: Vec<Expr> = ords
                .iter()
                .filter(|(_, m)| crate::assume::is_number(m))
                .map(|(_, m)| size(self, m))
                .collect();
            self.add_r(terms)
        };
        let attempt: Result<Vec<Expr>> = (|| {
            for t in &args {
                let (coeff, ex) = self.asymptotic_leadterm(t, x, None, &self.zero())?;
                if !has(&coeff, x) {
                    ords.push((t.clone(), ex));
                } else {
                    return Err(value_err(""));
                }
            }
            let n0 = sum_n0(&ords)?;
            let mut facs = vec![];
            for (t, m) in ords.clone() {
                let mm = if crate::assume::is_number(&m) {
                    size(self, &m)
                } else {
                    self.zero()
                };
                let n1 = self.ceiling_(&self.add_r(vec![self.sub_r(&n, &n0)?, mm])?)?;
                let s = self.asymptotic_nser(&t, x, &n1, logx, cdir)?;
                if let Some(ns) = self.asymptotic_getn(&s)? {
                    if self.py_lt(&ns, &n1)? {
                        n = self.sub_r(&n, &self.sub_r(&n1, &ns)?)?;
                    }
                }
                facs.push(s);
            }
            Ok(facs)
        })();
        let facs = match attempt {
            Ok(f) => f,
            Err(err) if matches!(exc(&err), Exc::Value | Exc::NotImpl | Exc::Type | Exc::Pole) => {
                let mut n0 = sum_n0(&ords)?;
                if facts(&n0).nonnegative() == Some(true) {
                    n0 = self.zero();
                }
                let k = self.ceiling_(&self.sub_r(&n, &n0)?)?;
                let facs = args
                    .iter()
                    .map(|t| self.asymptotic_nser(t, x, &k, logx, cdir))
                    .collect::<Result<Vec<_>>>()?;
                let prod = self.mul_r(facs)?;
                let mut res = self.powsimp_e(&self.expand_r(&prod)?);
                if has_order(&res) {
                    res = self.py_add(&res, &self.asymptotic_order_x(&self.pow_r(x, &n)?, x)?)?;
                }
                return Ok(res);
            }
            Err(err) => return Err(err),
        };
        let coeff_exp = |term: &Expr| -> Result<(Expr, Expr)> {
            let lt = self.asymptotic_as_coeff_exponent(term, x)?;
            if has(&lt.0, x) {
                return match self.asymptotic_leadterm(term, x, None, &self.zero()) {
                    Ok(l) => Ok(l),
                    Err(err) if exc(&err) == Exc::Value => Ok((term.clone(), self.zero())),
                    Err(err) => Err(err),
                };
            }
            Ok(lt)
        };
        let mut res = self.zero();
        let ords2: Vec<Vec<Expr>> = facs.iter().map(|f| self.make_add_args(f)).collect();
        let mut idx = vec![0usize; ords2.len()];
        if ords2.iter().all(|v| !v.is_empty()) {
            'outer: loop {
                let fac: Vec<&Expr> = idx.iter().enumerate().map(|(i, &j)| &ords2[i][j]).collect();
                let mut coeffs = vec![];
                let mut powers = vec![];
                for term in fac {
                    let (c, p) = coeff_exp(term)?;
                    coeffs.push(c);
                    powers.push(p);
                }
                let power = self.add_r(powers)?;
                // Drop a product term only when power >= n is proved. With a
                // symbolic exponent of unknown sign (x**a*exp(x)) the term
                // stays, and the remainder below either absorbs it or
                // declines; dropping it returned a bare O(x**n).
                if negative(&self.sub_r(&size(self, &power), &n)?) != Some(false) {
                    // Mul(*coeffs) is an explicit constructor; multiplying
                    // it by x**power and accumulating it are operators.
                    let t = self.py_mul(&self.mul_r(coeffs)?, &self.pow_r(x, &power)?)?;
                    res = self.py_add(&res, &t)?;
                }
                // itertools.product order: the last index varies fastest.
                let mut k = idx.len();
                loop {
                    if k == 0 {
                        break 'outer;
                    }
                    k -= 1;
                    idx[k] += 1;
                    if idx[k] < ords2[k].len() {
                        break;
                    }
                    idx[k] = 0;
                }
            }
        }
        if self.is_polynomial(e, x) {
            let md = self.max_degree(e, x)?;
            let r = (|| -> Result<bool> {
                Ok(self.py_ge(&md, &n)? || self.degree_in(e, x)? != self.degree_in(&res, x)?)
            })();
            match r {
                Ok(true) => {
                    res = self.py_add(&res, &self.asymptotic_order_x(&self.pow_r(x, &n)?, x)?)?;
                    return Ok(res);
                }
                Ok(false) => return Ok(res),
                Err(Error::Polynomial(_)) => {}
                Err(err) => return Err(err),
            }
        }
        if res != *e {
            // `(self - res).subs(x, 0)`: the operator, so bounds in `res`
            // absorb `self` (`AccumBounds.__rsub__`) before the subs.
            let d = self.subs1(&self.py_sub(e, &res)?, x, &self.zero())?;
            if d == self.zero() && self.py_gt(&n, &self.zero())? {
                let lt = self.asymptotic_eval_as_leading_term(e, x, logx, cdir)?;
                if lt == self.zero() {
                    return Ok(res);
                }
            }
            res = self.py_add(&res, &self.asymptotic_order_x(&self.pow_r(x, &n)?, x)?)?;
        }
        Ok(res)
    }
}
