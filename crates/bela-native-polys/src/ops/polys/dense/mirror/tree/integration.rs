//! Integration preserves trusted storage for unchanged/zero polynomials and
//! the reference's exact univariate versus floor multivariate ZZ quotients.
use super::{Ring, Seq, child, plain, strip, zero, zero_p};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::ops::polys::dense::{coef_in, perr, poly_error};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_bigint::BigInt;
use bela_polys::domain::{Dom, PolyError};

impl Ring<'_, '_> {
    fn integral_quotient(
        &self,
        coefficient: &Value,
        denominator: &BigInt,
        exact: bool,
    ) -> Result<Value> {
        let numerator = coef_in(self.ctx, coefficient, &self.k)?;
        let divisor = self.k.from_int(denominator.clone());
        let result = if exact {
            self.k.exquo(&numerator, &divisor)
        } else {
            self.k.quo(&numerator, &divisor)
        };
        match result {
            Ok(value) => Ok(Value::element(&self.k, value)),
            Err(PolyError::ExactQuotientFailed) => Err(poly_error(
                "ExactQuotientFailed",
                format!(
                    "{denominator} does not divide {} in {}",
                    coefficient.py_repr()?,
                    self.k.name()
                ),
            )),
            Err(error) => Err(perr(error)),
        }
    }
    fn integral_ground_quotient(&self, f: Seq, denominator: &BigInt, u: usize) -> Result<Seq> {
        let values = f
            .items
            .iter()
            .map(|c| {
                if u == 0 {
                    self.integral_quotient(c, denominator, false)
                } else {
                    self.integral_ground_quotient(child(c), denominator, u - 1)
                        .map(Seq::value)
                }
            })
            .collect::<Result<_>>()?;
        Ok(Seq::list(values))
    }
    fn tree_integrate(&self, f: Seq, m: usize, j: usize, u: usize) -> Result<Seq> {
        if j > 0 {
            let result = Seq::list(
                f.items
                    .iter()
                    .map(|c| {
                        self.tree_integrate(child(c), m, j - 1, u - 1)
                            .map(Seq::value)
                    })
                    .collect::<Result<_>>()?,
            );
            return Ok(strip(result, u));
        }
        if m == 0 || zero_p(&f, u) {
            return Ok(f);
        }
        let mut output = Vec::with_capacity(f.items.len() + m);
        for (index, c) in f.items.iter().rev().enumerate() {
            let exponent = index + 1;
            let denominator = (0..m).fold(BigInt::from(1), |product, i| product * (exponent + i));
            output.push(if u == 0 {
                self.integral_quotient(c, &denominator, true)?
            } else {
                self.integral_ground_quotient(child(c), &denominator, u - 1)?
                    .value()
            });
        }
        output.reverse();
        output.extend((0..m).map(|_| {
            if u == 0 {
                self.zero()
            } else {
                zero(u - 1).value()
            }
        }));
        Ok(Seq::list(output))
    }
}

pub fn run(
    ctx: &Ctx<'_>,
    k: &Dom,
    f: &Value,
    m: usize,
    j: usize,
    u: usize,
) -> Option<Result<Value>> {
    if !plain(k, &[f], &[], u) {
        return None;
    }
    Some(
        Ring::new(ctx, k)
            .tree_integrate(child(f), m, j, u)
            .map(Seq::value),
    )
}
