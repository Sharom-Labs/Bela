//! Expression-only asymptotic services; algorithms install from bela-series.
#![allow(clippy::too_many_arguments)]

use std::sync::OnceLock;

use crate::{Context, Error, Expr, Result};

pub use crate::build::expr_series_support::*;
pub type Logx<'a> = Option<&'a Expr>;
pub type SubsSetParts = (Vec<(Expr, Expr)>, Vec<(Expr, Expr)>);

/// State of a lazy expansion, owned by the installed series subsystem.
pub trait SeriesTerms: Send {
    fn next_term(&mut self) -> Result<Option<Expr>>;
}

/// A lazy expansion whose algorithm state belongs to the series subsystem.
pub struct Lseries {
    inner: Box<dyn SeriesTerms>,
}

impl Lseries {
    pub fn new(inner: impl SeriesTerms + 'static) -> Self {
        Self {
            inner: Box::new(inner),
        }
    }

    pub fn next_term(&mut self) -> Result<Option<Expr>> {
        self.inner.next_term()
    }
}

/// The kernel's series entry points. No subsystem-specific types cross here.
pub trait Asymptotic: Send + Sync + 'static {
    #[allow(unused_variables)]
    fn taylor_term_of(
        &self,
        cx: &Context,
        name: &str,
        n: i64,
        x: &Expr,
        prev: Option<&Expr>,
    ) -> Result<Expr> {
        Err(Error::Unsupported(
            "taylor_term_of: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn gruntz(&self, cx: &Context, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        Err(Error::Unsupported(
            "gruntz: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn gruntz_tractable(&self, cx: &Context, e: &Expr, limitvar: &Expr) -> Result<Expr> {
        Err(Error::Unsupported(
            "gruntz_tractable: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn gruntz_mrv(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<(SubsSetParts, Expr)> {
        Err(Error::Unsupported(
            "gruntz_mrv: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn gruntz_rewrite(
        &self,
        cx: &Context,
        e: &Expr,
        omega: SubsSetParts,
        x: &Expr,
        w: &Expr,
    ) -> Result<(Expr, Expr)> {
        Err(Error::Unsupported(
            "gruntz_rewrite: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn gruntz_mrv_leadterm(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        Err(Error::Unsupported(
            "gruntz_mrv_leadterm: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn gruntz_sign(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
        Err(Error::Unsupported(
            "gruntz_sign: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn gruntz_compare(&self, cx: &Context, a: &Expr, b: &Expr, x: &Expr) -> Result<&'static str> {
        Err(Error::Unsupported(
            "gruntz_compare: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn gruntz_limitinf(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
        Err(Error::Unsupported(
            "gruntz_limitinf: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn aseries(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: i64,
        bound: i64,
        hir: bool,
    ) -> Result<Expr> {
        Err(Error::Unsupported(
            "aseries: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn as_leading_term(
        &self,
        cx: &Context,
        e: &Expr,
        symbols: &[Expr],
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        Err(Error::Unsupported(
            "as_leading_term: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn lt0(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
        Err(Error::Unsupported(
            "lt0: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn lterm(&self, cx: &Context, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr> {
        Err(Error::Unsupported(
            "lterm: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn eval_as_leading_term_pub(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        Err(Error::Unsupported(
            "eval_as_leading_term_pub: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn eval_as_leading_term(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        Err(Error::Unsupported(
            "eval_as_leading_term: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn leadterm(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<(Expr, Expr)> {
        Err(Error::Unsupported(
            "leadterm: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn as_coeff_exponent(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        Err(Error::Unsupported(
            "as_coeff_exponent: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn dir(&self, cx: &Context, e: &Expr, x: &Expr, cdir: &Expr) -> Result<Expr> {
        Err(Error::Unsupported(
            "dir: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn is_meromorphic(&self, cx: &Context, e: &Expr, x: &Expr, a: &Expr) -> Result<Option<bool>> {
        Err(Error::Unsupported(
            "is_meromorphic: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn limit(&self, cx: &Context, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        Err(Error::Unsupported(
            "limit: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn limit_doit(&self, cx: &Context, l: &Expr, deep: bool) -> Result<Expr> {
        Err(Error::Unsupported(
            "limit_doit: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn limit_pow_heuristics(
        &self,
        cx: &Context,
        e: &Expr,
        z: &Expr,
        z0: &Expr,
        dir: &str,
    ) -> Result<Option<Expr>> {
        Err(Error::Unsupported(
            "limit_pow_heuristics: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn heuristics(
        &self,
        cx: &Context,
        e: &Expr,
        z: &Expr,
        z0: &Expr,
        dir: &str,
    ) -> Result<Option<Expr>> {
        Err(Error::Unsupported(
            "heuristics: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn lseries(
        &self,
        cx: &Context,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Lseries> {
        Err(Error::Unsupported(
            "lseries: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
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
        Err(Error::Unsupported(
            "series: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn eval_nseries_direct(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: i64,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        Err(Error::Unsupported(
            "eval_nseries_direct: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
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
        Err(Error::Unsupported(
            "nseries: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn nser(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        Err(Error::Unsupported(
            "nser: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn eval_nseries(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        Err(Error::Unsupported(
            "eval_nseries: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn order_from_args(&self, cx: &Context, args: &[Expr]) -> Result<Expr> {
        Err(Error::Unsupported(
            "order_from_args: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn order_x(&self, cx: &Context, expr: &Expr, x: &Expr) -> Result<Expr> {
        Err(Error::Unsupported(
            "order_x: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn order(&self, cx: &Context, expr: &Expr, args: Option<&[(Expr, Expr)]>) -> Result<Expr> {
        Err(Error::Unsupported(
            "order: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn extract_leading_orders(
        &self,
        cx: &Context,
        terms: Vec<(Expr, Expr)>,
    ) -> Result<Vec<(Expr, Expr)>> {
        Err(Error::Unsupported(
            "extract_leading_orders: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn order_contains(&self, cx: &Context, o: &Expr, expr: &Expr) -> Result<Option<bool>> {
        Err(Error::Unsupported(
            "order_contains: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn order_as_expr_variables_pub(
        &self,
        cx: &Context,
        o: &Expr,
        order_symbols: Option<VarPoints>,
    ) -> Result<(Expr, VarPoints)> {
        Err(Error::Unsupported(
            "order_as_expr_variables_pub: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn extract_leading_order_pub(
        &self,
        cx: &Context,
        e: &Expr,
        symbols: &[Expr],
        point: Option<&[Expr]>,
    ) -> Result<Vec<(Expr, Expr)>> {
        Err(Error::Unsupported(
            "extract_leading_order_pub: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn order_eval_power(&self, cx: &Context, b: &Expr, e: &Expr) -> Result<Option<Expr>> {
        Err(Error::Unsupported(
            "order_eval_power: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn mul_with_orders(&self, cx: &Context, args: Vec<Expr>) -> Result<Expr> {
        Err(Error::Unsupported(
            "mul_with_orders: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn add_absorb_orders(
        &self,
        cx: &Context,
        orders: Vec<Expr>,
        newseq: Vec<Expr>,
        coeff: &Expr,
    ) -> Result<(Vec<Expr>, bool)> {
        Err(Error::Unsupported(
            "add_absorb_orders: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn getn(&self, cx: &Context, e: &Expr) -> Result<Option<Expr>> {
        Err(Error::Unsupported(
            "getn: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn order_eval_subs(
        &self,
        cx: &Context,
        o: &Expr,
        old: &Expr,
        new: &Expr,
    ) -> Result<Option<Expr>> {
        Err(Error::Unsupported(
            "order_eval_subs: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn order_eval_derivative(&self, cx: &Context, o: &Expr, x: &Expr) -> Result<Expr> {
        Err(Error::Unsupported(
            "order_eval_derivative: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn residue(&self, cx: &Context, expr: &Expr, x: &Expr, x0: &Expr) -> Result<Expr> {
        Err(Error::Unsupported(
            "residue: the series subsystem is not installed".into(),
        ))
    }

    #[allow(unused_variables)]
    fn function_eval_nseries(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Expr> {
        Err(Error::Unsupported(
            "function_eval_nseries: the series subsystem is not installed".into(),
        ))
    }

    fn clear_cache(&self) {
        crate::build::clear_memos();
    }
}

struct Uninstalled;
impl Asymptotic for Uninstalled {}
static SERVICE: OnceLock<&'static dyn Asymptotic> = OnceLock::new();

pub fn register(service: &'static dyn Asymptotic) {
    let _ = SERVICE.set(service);
}

fn service() -> &'static dyn Asymptotic {
    SERVICE.get().copied().unwrap_or_else(|| {
        let _ = crate::ext::required::missing("bela-series", "asymptotic operations");
        &Uninstalled
    })
}

/// Optional cleanup: an absent series owner has no series caches. Preserve
/// the kernel memo clear previously supplied by the uninstalled stub.
pub fn clear_cache() {
    match SERVICE.get() {
        Some(service) => service.clear_cache(),
        None => crate::build::clear_memos(),
    }
}

impl Context {
    pub fn taylor_term_of(
        &self,
        name: &str,
        n: i64,
        x: &Expr,
        prev: Option<&Expr>,
    ) -> Result<Expr> {
        service().taylor_term_of(self, name, n, x, prev)
    }

    pub fn gruntz(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        service().gruntz(self, e, z, z0, dir)
    }

    pub fn gruntz_tractable(&self, e: &Expr, limitvar: &Expr) -> Result<Expr> {
        service().gruntz_tractable(self, e, limitvar)
    }

    pub fn gruntz_mrv(&self, e: &Expr, x: &Expr) -> Result<(SubsSetParts, Expr)> {
        service().gruntz_mrv(self, e, x)
    }

    pub fn gruntz_rewrite(
        &self,
        e: &Expr,
        omega: SubsSetParts,
        x: &Expr,
        w: &Expr,
    ) -> Result<(Expr, Expr)> {
        service().gruntz_rewrite(self, e, omega, x, w)
    }

    pub fn gruntz_mrv_leadterm(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        service().gruntz_mrv_leadterm(self, e, x)
    }

    pub fn gruntz_sign(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        service().gruntz_sign(self, e, x)
    }

    pub fn gruntz_compare(&self, a: &Expr, b: &Expr, x: &Expr) -> Result<&'static str> {
        service().gruntz_compare(self, a, b, x)
    }

    pub fn gruntz_limitinf(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        service().gruntz_limitinf(self, e, x)
    }

    pub fn aseries(&self, e: &Expr, x: &Expr, n: i64, bound: i64, hir: bool) -> Result<Expr> {
        service().aseries(self, e, x, n, bound, hir)
    }

    pub fn as_leading_term(
        &self,
        e: &Expr,
        symbols: &[Expr],
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        service().as_leading_term(self, e, symbols, logx, cdir)
    }

    pub fn lt0(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        service().lt0(self, e, x)
    }

    pub fn lterm(&self, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr> {
        service().lterm(self, e, x, logx, cdir)
    }

    pub fn eval_as_leading_term_pub(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        service().eval_as_leading_term_pub(self, e, x, logx, cdir)
    }

    pub fn eval_as_leading_term(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        service().eval_as_leading_term(self, e, x, logx, cdir)
    }

    pub fn leadterm(&self, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<(Expr, Expr)> {
        service().leadterm(self, e, x, logx, cdir)
    }

    pub fn as_coeff_exponent(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        service().as_coeff_exponent(self, e, x)
    }

    pub fn dir(&self, e: &Expr, x: &Expr, cdir: &Expr) -> Result<Expr> {
        service().dir(self, e, x, cdir)
    }

    pub fn is_meromorphic(&self, e: &Expr, x: &Expr, a: &Expr) -> Result<Option<bool>> {
        service().is_meromorphic(self, e, x, a)
    }

    pub fn limit(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        let e = &self.unfold_all_definitions(e)?;
        service().limit(self, e, z, z0, dir)
    }

    pub fn limit_doit(&self, l: &Expr, deep: bool) -> Result<Expr> {
        service().limit_doit(self, l, deep)
    }

    pub fn limit_pow_heuristics(
        &self,
        e: &Expr,
        z: &Expr,
        z0: &Expr,
        dir: &str,
    ) -> Result<Option<Expr>> {
        service().limit_pow_heuristics(self, e, z, z0, dir)
    }

    pub fn heuristics(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Option<Expr>> {
        service().heuristics(self, e, z, z0, dir)
    }

    pub fn lseries(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Lseries> {
        service().lseries(self, e, x, x0, dir, logx, cdir)
    }

    pub fn series(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        n: i64,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let e = &self.unfold_all_definitions(e)?;
        service().series(self, e, x, x0, n, dir, logx, cdir)
    }

    pub fn eval_nseries_direct(
        &self,
        e: &Expr,
        x: &Expr,
        n: i64,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        service().eval_nseries_direct(self, e, x, n, logx, cdir)
    }

    pub fn nseries(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        x0: &Expr,
        n: i64,
        dir: &str,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let e = &self.unfold_all_definitions(e)?;
        service().nseries(self, e, x, x0, n, dir, logx, cdir)
    }

    pub fn nser(&self, e: &Expr, x: &Expr, n: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr> {
        service().nser(self, e, x, n, logx, cdir)
    }

    pub fn eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        service().eval_nseries(self, e, x, n, logx, cdir)
    }

    pub fn order_from_args(&self, args: &[Expr]) -> Result<Expr> {
        service().order_from_args(self, args)
    }

    pub fn order_x(&self, expr: &Expr, x: &Expr) -> Result<Expr> {
        service().order_x(self, expr, x)
    }

    pub fn order(&self, expr: &Expr, args: Option<&[(Expr, Expr)]>) -> Result<Expr> {
        service().order(self, expr, args)
    }

    pub fn extract_leading_orders(&self, terms: Vec<(Expr, Expr)>) -> Result<Vec<(Expr, Expr)>> {
        service().extract_leading_orders(self, terms)
    }

    pub fn order_contains(&self, o: &Expr, expr: &Expr) -> Result<Option<bool>> {
        service().order_contains(self, o, expr)
    }

    pub fn order_as_expr_variables_pub(
        &self,
        o: &Expr,
        order_symbols: Option<VarPoints>,
    ) -> Result<(Expr, VarPoints)> {
        service().order_as_expr_variables_pub(self, o, order_symbols)
    }

    pub fn extract_leading_order_pub(
        &self,
        e: &Expr,
        symbols: &[Expr],
        point: Option<&[Expr]>,
    ) -> Result<Vec<(Expr, Expr)>> {
        service().extract_leading_order_pub(self, e, symbols, point)
    }

    pub fn order_eval_power(&self, b: &Expr, e: &Expr) -> Result<Option<Expr>> {
        service().order_eval_power(self, b, e)
    }

    pub fn mul_with_orders(&self, args: Vec<Expr>) -> Result<Expr> {
        service().mul_with_orders(self, args)
    }

    pub fn add_absorb_orders(
        &self,
        orders: Vec<Expr>,
        newseq: Vec<Expr>,
        coeff: &Expr,
    ) -> Result<(Vec<Expr>, bool)> {
        service().add_absorb_orders(self, orders, newseq, coeff)
    }

    pub fn getn(&self, e: &Expr) -> Result<Option<Expr>> {
        service().getn(self, e)
    }

    pub fn order_eval_subs(&self, o: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>> {
        service().order_eval_subs(self, o, old, new)
    }

    pub fn order_eval_derivative(&self, o: &Expr, x: &Expr) -> Result<Expr> {
        service().order_eval_derivative(self, o, x)
    }

    pub fn residue(&self, expr: &Expr, x: &Expr, x0: &Expr) -> Result<Expr> {
        service().residue(self, expr, x, x0)
    }

    pub fn function_eval_nseries(&self, e: &Expr, x: &Expr, n: &Expr, logx: Logx) -> Result<Expr> {
        service().function_eval_nseries(self, e, x, n, logx)
    }
}
