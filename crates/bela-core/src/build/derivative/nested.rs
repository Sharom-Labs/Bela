use super::*;

impl Context {
    /// `Derivative._eval_derivative`.
    pub(super) fn derivative_eval_derivative(&self, d: &Expr, v: &Expr) -> Result<Expr> {
        let vc = Self::variable_count(d);
        if !vc.iter().any(|(w, _)| w == v) {
            let dedv = self.diff1(&d.args()[0], v)?;
            if is_derivative(&dedv) {
                let mut all = vc;
                all.extend(Self::variable_count(&dedv));
                return self.derivative_(&dedv.args()[0], all, false);
            }
            // self.func(dedv, *self.variables, evaluate=True): the
            // variables written out one by one.
            let mut vars = Vec::new();
            for (w, c) in vc {
                let Some(Number::Integer(k)) = c.as_number() else {
                    return Err(Error::Unsupported("a symbolic derivative count".into()));
                };
                for _ in 0..k.to_i64().unwrap_or(0) {
                    vars.push((w.clone(), self.one()));
                }
            }
            return self.derivative_(&dedv, vars, true);
        }
        let mut all = vc;
        all.push((v.clone(), self.one()));
        self.derivative_(&d.args()[0], all, false)
    }

    /// `d._eval_derivative(v)` of a Derivative `d`: its derivative by `v`,
    /// `v` appended unevaluated when `d` is already by `v`.
    pub fn derivative_eval_derivative_by(&self, d: &Expr, v: &Expr) -> Result<Expr> {
        self.check_all([d, v])?;
        if !is_derivative(d) {
            return Err(Error::Type("not a Derivative".into()));
        }
        self.derivative_eval_derivative(d, v)
    }

    /// `Derivative.doit(deep=False)`: the derivative evaluated without
    /// doing its expression first.
    pub fn derivative_doit_shallow(&self, d: &Expr) -> Result<Expr> {
        self.check(d)?;
        if !is_derivative(d) {
            return Ok(d.clone());
        }
        let rv = self.derivative_(&d.args()[0], Self::variable_count(d), true)?;
        if rv != *d && is_derivative(&rv) {
            return self.derivative_doit_shallow(&rv);
        }
        Ok(rv)
    }

    /// `Derivative.doit()`.
    pub(crate) fn derivative_doit(&self, d: &Expr) -> Result<Expr> {
        let expr = self.doit(&d.args()[0])?;
        let rv = self.derivative_(&expr, Self::variable_count(d), true)?;
        if rv != *d
            && post_order(std::slice::from_ref(&rv))
                .iter()
                .any(is_derivative)
        {
            return self.doit(&rv);
        }
        Ok(rv)
    }
}
