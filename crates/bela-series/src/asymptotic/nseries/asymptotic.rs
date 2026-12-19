use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticNseriesAsymptoticContextInternal {
    /// `Function._eval_aseries` and its overrides.
    fn eval_aseries(
        &self,
        e: &Expr,
        n: &Expr,
        args0: &[Expr],
        x: &Expr,
        logx: Logx,
    ) -> Result<Expr>;
}

impl AsymptoticNseriesAsymptoticContextInternal for crate::Context {
    fn eval_aseries(
        &self,
        e: &Expr,
        n: &Expr,
        args0: &[Expr],
        x: &Expr,
        logx: Logx,
    ) -> Result<Expr> {
        if matches!(e.node(), Node::Func(f, _) if f.is_special_fn()) {
            if let Some(r) = self.special_fn_aseries(e, n, args0, x, logx)? {
                return Ok(r);
            }
        }
        match e.node() {
            Node::Func(Func::Atan, a) if args0[0] == self.oo() || args0[0] == self.neg_oo() => {
                let pi2 = self.div_r(&self.special(Special::Pi), &self.int(2))?;
                let r = self.sub_r(
                    &pi2,
                    &self.func_r(Func::Atan, vec![self.div_r(&self.one(), &a[0])?])?,
                )?;
                self.asymptotic_eval_nseries(&r, x, n, logx, &self.zero())
            }
            Node::Func(Func::Acot, a) if args0[0] == self.oo() || args0[0] == self.neg_oo() => {
                let r = self.func_r(Func::Atan, vec![self.div_r(&self.one(), &a[0])?])?;
                self.asymptotic_eval_nseries(&r, x, n, logx, &self.zero())
            }
            Node::Func(Func::LogGamma, a) if args0[0] == self.oo() => {
                self.loggamma_aseries(&a[0], n, x, logx)
            }
            Node::Func(Func::Polygamma, a)
                if args0[1] == self.oo()
                    && is_integer_lit(&a[0])
                    && !a[0].as_number().is_some_and(|n| n.is_negative()) =>
            {
                self.polygamma_aseries(&a[0], &a[1], n, x, logx)
            }
            _ => Err(pole(crate::error_text::filldedent(&format!(
                "Asymptotic expansion of {} around {} is not implemented.",
                crate::order::class_name(e),
                list_str(args0)
            )))),
        }
    }
}
