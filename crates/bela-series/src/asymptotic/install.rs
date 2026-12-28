//! Installation of the asymptotic algorithms and their per-thread memo.
use super::*;
use crate::build::asymptotic::{Asymptotic, Lseries as KernelLseries, SeriesTerms};
#[allow(unused_imports)]
use crate::prelude::*;

struct Algorithms;
impl Asymptotic for Algorithms {
    fn taylor_term_of(
        &self,
        cx: &Context,
        name: &str,
        n: i64,
        x: &Expr,
        prev: Option<&Expr>,
    ) -> Result<Expr> {
        cx.asymptotic_taylor_term_of(name, n, x, prev)
    }

    fn gruntz(&self, cx: &Context, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        cx.asymptotic_gruntz(e, z, z0, dir)
    }

    fn gruntz_tractable(&self, cx: &Context, e: &Expr, limitvar: &Expr) -> Result<Expr> {
        cx.asymptotic_gruntz_tractable(e, limitvar)
    }

    fn gruntz_mrv(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<(SubsSetParts, Expr)> {
        cx.asymptotic_gruntz_mrv(e, x)
    }

    fn gruntz_rewrite(
        &self,
        cx: &Context,
        e: &Expr,
        omega: SubsSetParts,
        x: &Expr,
        w: &Expr,
    ) -> Result<(Expr, Expr)> {
        cx.asymptotic_gruntz_rewrite(e, omega, x, w)
    }

    fn gruntz_mrv_leadterm(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        cx.asymptotic_gruntz_mrv_leadterm(e, x)
    }

    fn gruntz_sign(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
        cx.asymptotic_gruntz_sign(e, x)
    }

    fn gruntz_compare(&self, cx: &Context, a: &Expr, b: &Expr, x: &Expr) -> Result<&'static str> {
        cx.asymptotic_gruntz_compare(a, b, x)
    }

    fn gruntz_limitinf(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
        cx.asymptotic_gruntz_limitinf(e, x)
    }

    fn aseries(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: i64,
        bound: i64,
        hir: bool,
    ) -> Result<Expr> {
        cx.asymptotic_aseries(e, x, n, bound, hir)
    }

    fn as_leading_term(
        &self,
        cx: &Context,
        e: &Expr,
        symbols: &[Expr],
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        cx.asymptotic_as_leading_term(e, symbols, logx, cdir)
    }

    fn lt0(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
        cx.asymptotic_lt0(e, x)
    }

    fn lterm(&self, cx: &Context, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr> {
        cx.asymptotic_lterm(e, x, logx, cdir)
    }

    fn eval_as_leading_term_pub(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        cx.asymptotic_eval_as_leading_term_pub(e, x, logx, cdir)
    }

    fn eval_as_leading_term(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        cx.asymptotic_eval_as_leading_term(e, x, logx, cdir)
    }

    fn leadterm(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<(Expr, Expr)> {
        cx.asymptotic_leadterm(e, x, logx, cdir)
    }

    fn as_coeff_exponent(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        cx.asymptotic_as_coeff_exponent(e, x)
    }

    fn dir(&self, cx: &Context, e: &Expr, x: &Expr, cdir: &Expr) -> Result<Expr> {
        cx.asymptotic_dir(e, x, cdir)
    }

    fn is_meromorphic(&self, cx: &Context, e: &Expr, x: &Expr, a: &Expr) -> Result<Option<bool>> {
        cx.asymptotic_is_meromorphic(e, x, a)
    }

    fn limit(&self, cx: &Context, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        cx.asymptotic_limit(e, z, z0, dir)
    }

    fn limit_doit(&self, cx: &Context, l: &Expr, deep: bool) -> Result<Expr> {
        match cx.asymptotic_limit_doit(l, deep) {
            // An error about a step of the computation, and not about the
            // limit: it wasn't found.
            Err(Error::Attribute(_)) => Ok(l.clone()),
            Err(Error::Unsupported(m) | Error::NotImplemented(m))
                if m.contains("The _eval_nseries method should be added") =>
            {
                Ok(l.clone())
            }
            value => value,
        }
    }

    fn limit_pow_heuristics(
        &self,
        cx: &Context,
        e: &Expr,
        z: &Expr,
        z0: &Expr,
        dir: &str,
    ) -> Result<Option<Expr>> {
        cx.asymptotic_limit_pow_heuristics(e, z, z0, dir)
    }

    fn heuristics(
        &self,
        cx: &Context,
        e: &Expr,
        z: &Expr,
        z0: &Expr,
        dir: &str,
    ) -> Result<Option<Expr>> {
        cx.asymptotic_heuristics(e, z, z0, dir)
    }

    fn lseries(
        &self,
        cx: &Context,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<KernelLseries> {
        cx.asymptotic_lseries(e, x, x0, dir, logx, cdir)
            .map(KernelLseries::new)
    }

    fn series(
        &self,
        cx: &Context,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        n: i64,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        cx.asymptotic_series(e, x, x0, n, dir, logx, cdir)
    }

    fn eval_nseries_direct(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: i64,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        cx.asymptotic_eval_nseries_direct(e, x, n, logx, cdir)
    }

    fn nseries(
        &self,
        cx: &Context,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        n: i64,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        cx.asymptotic_nseries(e, x, x0, n, dir, logx, cdir)
    }

    fn nser(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        cx.asymptotic_nser(e, x, n, logx, cdir)
    }

    fn eval_nseries(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        cx.asymptotic_eval_nseries(e, x, n, logx, cdir)
    }

    fn order_from_args(&self, cx: &Context, args: &[Expr]) -> Result<Expr> {
        cx.asymptotic_order_from_args(args)
    }

    fn order_x(&self, cx: &Context, expr: &Expr, x: &Expr) -> Result<Expr> {
        cx.asymptotic_order_x(expr, x)
    }

    fn order(&self, cx: &Context, expr: &Expr, args: Option<&[(Expr, Expr)]>) -> Result<Expr> {
        cx.asymptotic_order(expr, args)
    }

    fn extract_leading_orders(
        &self,
        cx: &Context,
        terms: Vec<(Expr, Expr)>,
    ) -> Result<Vec<(Expr, Expr)>> {
        cx.asymptotic_extract_leading_orders(terms)
    }

    fn order_contains(&self, cx: &Context, o: &Expr, expr: &Expr) -> Result<Option<bool>> {
        cx.asymptotic_order_contains(o, expr)
    }

    fn order_as_expr_variables_pub(
        &self,
        cx: &Context,
        o: &Expr,
        order_symbols: Option<VarPoints>,
    ) -> Result<(Expr, VarPoints)> {
        cx.asymptotic_order_as_expr_variables_pub(o, order_symbols)
    }

    fn extract_leading_order_pub(
        &self,
        cx: &Context,
        e: &Expr,
        symbols: &[Expr],
        point: Option<&[Expr]>,
    ) -> Result<Vec<(Expr, Expr)>> {
        cx.asymptotic_extract_leading_order_pub(e, symbols, point)
    }

    fn order_eval_power(&self, cx: &Context, b: &Expr, e: &Expr) -> Result<Option<Expr>> {
        cx.asymptotic_order_eval_power(b, e)
    }

    fn mul_with_orders(&self, cx: &Context, args: Vec<Expr>) -> Result<Expr> {
        cx.asymptotic_mul_with_orders(args)
    }

    fn add_absorb_orders(
        &self,
        cx: &Context,
        orders: Vec<Expr>,
        newseq: Vec<Expr>,
        coeff: &Expr,
    ) -> Result<(Vec<Expr>, bool)> {
        cx.asymptotic_add_absorb_orders(orders, newseq, coeff)
    }

    fn getn(&self, cx: &Context, e: &Expr) -> Result<Option<Expr>> {
        cx.asymptotic_getn(e)
    }

    fn order_eval_subs(
        &self,
        cx: &Context,
        o: &Expr,
        old: &Expr,
        new: &Expr,
    ) -> Result<Option<Expr>> {
        cx.asymptotic_order_eval_subs(o, old, new)
    }

    fn order_eval_derivative(&self, cx: &Context, o: &Expr, x: &Expr) -> Result<Expr> {
        cx.asymptotic_order_eval_derivative(o, x)
    }

    fn residue(&self, cx: &Context, expr: &Expr, x: &Expr, x0: &Expr) -> Result<Expr> {
        cx.asymptotic_residue(expr, x, x0)
    }

    fn function_eval_nseries(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Expr> {
        cx.asymptotic_function_eval_nseries(e, x, n, logx)
    }

    fn clear_cache(&self) {
        super::cache::clear_cache();
    }
}

impl SeriesTerms for super::lseries::Lseries {
    fn next_term(&mut self) -> Result<Option<Expr>> {
        super::lseries::Lseries::next_term(self)
    }
}

struct Memo;
impl crate::ext::lifecycle::Subsystem for Memo {
    fn clear_thread_memos(&self) {
        super::cache::clear_thread_memo();
    }
}

pub fn install_asymptotic() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::build::asymptotic::register(&Algorithms);
        crate::ext::lifecycle::register(&Memo);
    });
}
