use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

use bela_core::build::IntegerSubstitution;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SummationsDirectContext {
    /// `eval_sum_direct(expr, (i, a, b))`.
    fn eval_sum_direct(&self, expr: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Expr>;
}

impl SummationsDirectContext for crate::Context {
    fn eval_sum_direct(&self, expr: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
        let dif = self.sub_(b, a);
        if let Some(r) = self.eval_sum_direct_matmul(expr, i, a, b)? {
            return Ok(r);
        }
        if let Node::Mul(_) = expr.node() {
            let (without_i, with_i) = self.as_independent_sym(expr, i);
            if !without_i.is_one() {
                let s = self.eval_sum_direct(&with_i, i, a, b)?;
                if truthy(&s) {
                    let r = self.mul_(vec![without_i, s]);
                    if !is_nan(&r) {
                        return Ok(r);
                    }
                }
            } else {
                let (l, r) = self.as_two_terms(expr);
                if !has(&l, i) {
                    let sr = self.eval_sum_direct(&r, i, a, b)?;
                    if truthy(&sr) {
                        return Ok(self.mul_(vec![l, sr]));
                    }
                }
                if !has(&r, i) {
                    let sl = self.eval_sum_direct(&l, i, a, b)?;
                    if truthy(&sl) {
                        return Ok(self.mul_(vec![sl, r]));
                    }
                }
            }
        }
        let expr = self.apart_or_keep(expr, i)?;
        if let Node::Add(_) = expr.node() {
            let (without_i, with_i) = self.as_independent_sym(&expr, i);
            if !without_i.is_zero() {
                let s = self.eval_sum_direct(&with_i, i, a, b)?;
                if truthy(&s) {
                    let n = self.add_(vec![dif.clone(), self.one()]);
                    let r = self.add_(vec![self.mul_(vec![without_i, n]), s]);
                    if !is_nan(&r) {
                        return Ok(r);
                    }
                }
            } else {
                let (l, r) = self.as_two_terms(&expr);
                let lsum = self.eval_sum_direct(&l, i, a, b)?;
                let rsum = self.eval_sum_direct(&r, i, a, b)?;
                let s = self.add_(vec![lsum, rsum]);
                if !is_nan(&s) {
                    return Ok(s);
                }
            }
        }
        // `range(dif + 1)`: only an Integer count is a Python index, and
        // a count past a machine word would exhaust memory.
        let Some(Number::Integer(d)) = dif.as_number() else {
            let n = self.add_(vec![dif.clone(), self.one()]);
            return Err(Error::Type(format!(
                "'{}' object cannot be interpreted as an integer",
                crate::order::class_name(&n)
            )));
        };
        if d.is_negative() {
            return Ok(self.zero());
        }
        let d = d.to_i64().ok_or(Error::Memory)?;
        let mut terms = Vec::new();
        if d > 0
            && let Some(Number::Integer(start)) = a.as_number()
            && let Some(mut arithmetic) = IntegerSubstitution::compile(&expr, i)
        {
            for j in 0..=d {
                terms.push(arithmetic.at(self, start.add(&crate::Integer::Small(j)))?);
            }
        } else {
            for j in 0..=d {
                let at = self.add_(vec![a.clone(), self.int(j)]);
                terms.push(self.subs_(&expr, i, &at)?);
            }
        }
        Ok(self.add_(terms))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SummationsDirectContextInternal {
    /// `eval_sum_direct`'s linearity for a `MatMul` (a `Mul` subclass in
    /// SymPy): `as_independent` keeps a `MatMul` whole, so a dependent
    /// one sums term by term from `Mul.as_two_terms`, the factor free of
    /// `i` multiplied back with `*`.
    fn eval_sum_direct_matmul(
        &self,
        expr: &Expr,
        i: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Expr>>;
}

impl SummationsDirectContextInternal for crate::Context {
    fn eval_sum_direct_matmul(
        &self,
        expr: &Expr,
        i: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Expr>> {
        use bela_matrices::expressions::MatClass;
        use bela_matrices::expressions::is;
        use bela_matrices::expressions::ops;
        use bela_matrices::expressions::raw;
        if !is(expr, MatClass::MatMul) {
            return Ok(None);
        }
        if !has(expr, i) {
            let s = self.eval_sum_direct(&self.one(), i, a, b)?;
            if truthy(&s) {
                let r = ops::mul(expr, &s)?;
                if !is_nan(&r) {
                    return Ok(Some(r));
                }
            }
            return Ok(None);
        }
        let args = expr.args();
        let (l, r) = match args.len() {
            // `(1, self)`: summing `self` again would not terminate
            0 | 1 => return Ok(None),
            2 => (args[0].clone(), args[1].clone()),
            _ => (
                args[0].clone(),
                raw(self, MatClass::MatMul, args[1..].to_vec()),
            ),
        };
        if !has(&l, i) {
            let sr = self.eval_sum_direct(&r, i, a, b)?;
            if truthy(&sr) {
                return ops::mul(&l, &sr).map(Some);
            }
        }
        if !has(&r, i) {
            let sl = self.eval_sum_direct(&l, i, a, b)?;
            if truthy(&sl) {
                return ops::mul(&sl, &r).map(Some);
            }
        }
        Ok(None)
    }
}
