//! Integral curves of vector fields: their series and their differential
//! equations.

use super::{Dg, Role, value_error};
use crate::error::Result;
use crate::expr::Expr;

impl Dg<'_> {
    fn check_vector(&self, v: &Expr) -> Result<()> {
        if self.contravariant_order(v, false)? != 1 || self.covariant_order(v, false)? != 0 {
            return Err(value_error("The supplied field was not a vector field."));
        }
        Ok(())
    }

    /// The Taylor terms, per coordinate of `coord_sys` (by default the
    /// system of `start`), of the integral curve `gamma` of `v` with
    /// `gamma(0) = start`, to order `n`: `t**i * v^i(f)(start) / i!`.
    pub fn intcurve_terms(
        &self,
        v: &Expr,
        param: &Expr,
        start: &Expr,
        n: usize,
        coord_sys: Option<&Expr>,
    ) -> Result<Vec<Vec<Expr>>> {
        self.check_vector(v)?;
        let cs = coord_sys.unwrap_or(&start.args()[0]).clone();
        let mut out = vec![];
        for f in self.base_fields(&cs, Role::BaseScalarField)? {
            let mut terms = vec![];
            let mut iterated = f;
            for i in 0..n {
                if i > 0 {
                    iterated = self.rcall(v, &[Some(iterated)])?;
                }
                let at = self.rcall(&iterated, &[Some(start.clone())])?;
                let p = self.c.pow(param, &self.c.integer(i as i64))?;
                let t = self.c.div(&self.mul2(&p, &at)?, &self.factorial(i)?)?;
                terms.push(t);
            }
            out.push(terms);
        }
        Ok(out)
    }

    /// `intcurve_series(v, param, start, n, coord_sys)`: the sum of the
    /// terms of each coordinate.
    pub fn intcurve_series(
        &self,
        v: &Expr,
        param: &Expr,
        start: &Expr,
        n: usize,
        coord_sys: Option<&Expr>,
    ) -> Result<Vec<Expr>> {
        self.intcurve_terms(v, param, start, n, coord_sys)?
            .into_iter()
            .map(|terms| {
                let mut s = self.c.zero();
                for t in terms {
                    s = self.add2(&s, &t)?;
                }
                Ok(s)
            })
            .collect()
    }

    /// `intcurve_diffequ(v, param, start, coord_sys)`: the differential
    /// equations of the integral curve and their initial conditions, in
    /// the coordinates `gammas` (`f_0(param)`, ...) of `coord_sys`.
    pub fn intcurve_diffequ(
        &self,
        v: &Expr,
        param: &Expr,
        start: &Expr,
        coord_sys: Option<&Expr>,
        gammas: &[Expr],
    ) -> Result<(Vec<Expr>, Vec<Expr>)> {
        self.check_vector(v)?;
        let cs = coord_sys.unwrap_or(&start.args()[0]).clone();
        let p = self.point(&cs, gammas)?;
        let fields = self.base_fields(&cs, Role::BaseScalarField)?;
        let (mut equations, mut init) = (vec![], vec![]);
        for f in &fields {
            let at_p = self.rcall(f, &[Some(p.clone())])?;
            let vf = self.rcall(&self.rcall(v, &[Some(f.clone())])?, &[Some(p.clone())])?;
            equations.push(self.simplify(&self.c.sub(&self.diff(&at_p, param)?, &vf)?)?);
        }
        for f in &fields {
            let at_p = self.rcall(f, &[Some(p.clone())])?;
            let at_0 = self.c.subs(&at_p, param, &self.c.zero())?;
            let at_start = self.rcall(f, &[Some(start.clone())])?;
            init.push(self.simplify(&self.c.sub(&at_0, &at_start)?)?);
        }
        Ok((equations, init))
    }
}
