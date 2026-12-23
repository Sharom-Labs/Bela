//! The equation solvers as the kernel reaches them. Sets (`ImageSet`
//! intersections, `ConditionSet`s, inequalities), calculus (singularities,
//! periodicity domains), summation (`KroneckerDelta` sums, convergence),
//! `Expr.equals`, `nsimplify`'s `nthroot`, `ratsimpmodprime`, series and
//! partial fractions call `solve`/`solveset` and their helpers, as SymPy's
//! modules do through function-local imports. The solvers (`bela-solvers`)
//! register the implementation ([`register`]); the bindings install it at
//! start-up. The argument and result types of `solve` are kernel-owned.

use std::sync::{Arc, Mutex, OnceLock};

use crate::error::Result;
use crate::expr::{Context, Expr};

/// A solution: `{symbol: value}` in insertion order.
pub type Sol = Vec<(Expr, Expr)>;

/// What `solve` returns.
#[derive(Clone, Debug)]
pub enum SolveOutput {
    /// `[v1, v2, ...]`.
    Exprs(Vec<Expr>),
    /// `[{x: v, ...}, ...]`.
    Dicts(Vec<Sol>),
    /// `{x: v, ...}`.
    Dict(Sol),
    /// `[(v1, v2), ...]`.
    Tuples(Vec<Vec<Expr>>),
    /// `(symbols, {(v1, v2), ...})`.
    Set(Vec<Expr>, Vec<Vec<Expr>>),
    /// An expression: `reduce_inequalities`'s result or a truth value.
    Value(Expr),
}

/// The flags of `solve` and the internal ones its helpers pass down:
/// SymPy's `**flags`. Each call gets a copy (as `**flags` does), except
/// `tsolve_saw`, a list shared down the calls.
#[derive(Clone, Debug)]
pub struct SolveFlags {
    pub dict: bool,
    pub set: bool,
    pub check: bool,
    /// `None`: not given (the default depends on the caller).
    pub simplify: Option<bool>,
    /// `None`: not given (Floats are rationalized, then restored).
    pub rational: Option<bool>,
    pub implicit: bool,
    pub manual: bool,
    pub particular: bool,
    pub quick: Option<bool>,
    pub minimal: bool,
    pub force: Option<bool>,
    pub numerical: bool,
    pub cubics: bool,
    pub quartics: bool,
    pub quintics: bool,
    pub incomplete: bool,
    pub exclude: Vec<Expr>,
    // -- internal --
    /// A local change of coordinates may invert on the chart where its Jacobian is nonzero.
    pub generic_affine: bool,
    /// The caller checks the branches of roots by itself.
    pub any_branch: bool,
    /// Ambient assumptions supplied by the caller for scalar affine solves.
    pub affine_assumptions: Vec<Expr>,
    pub unrad: bool,
    pub tsolve: bool,
    pub split: bool,
    pub bivariate: bool,
    pub denominators: Option<Vec<Expr>>,
    pub tsolve_saw: Option<Arc<Mutex<Vec<Expr>>>>,
}

impl Default for SolveFlags {
    fn default() -> Self {
        SolveFlags {
            dict: false,
            set: false,
            check: true,
            simplify: None,
            rational: None,
            implicit: false,
            manual: false,
            particular: false,
            quick: None,
            minimal: false,
            force: None,
            numerical: true,
            cubics: true,
            quartics: true,
            quintics: true,
            incomplete: true,
            exclude: vec![],
            generic_affine: false,
            any_branch: false,
            affine_assumptions: vec![],
            unrad: true,
            tsolve: false,
            split: true,
            bivariate: true,
            denominators: None,
            tsolve_saw: None,
        }
    }
}

impl SolveFlags {
    /// `flags.get('simplify', True)`.
    pub fn simplify_or(&self, default: bool) -> bool {
        self.simplify.unwrap_or(default)
    }

    /// The flags `checksol` reads.
    pub fn check_opts(&self) -> CheckOpts {
        CheckOpts {
            minimal: self.minimal,
            numerical: self.numerical,
            simplify: self.simplify.unwrap_or(true),
            force: self.force.unwrap_or(true),
        }
    }
}

/// Options of `checksol` (`minimal`, `numerical`, `simplify`, `force`).
#[derive(Clone, Copy, Debug)]
pub struct CheckOpts {
    pub minimal: bool,
    pub numerical: bool,
    pub simplify: bool,
    pub force: bool,
}

impl Default for CheckOpts {
    fn default() -> Self {
        CheckOpts {
            minimal: false,
            numerical: true,
            simplify: true,
            force: true,
        }
    }
}

/// The solver entry points kernel code calls; each is the `Context` method
/// of the same name in the solvers.
pub trait Solvers: Send + Sync + 'static {
    /// `solve(f, *symbols, **flags)`.
    fn solve(
        &self,
        cx: &Context,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: SolveFlags,
    ) -> Result<SolveOutput>;

    /// `solveset(f, symbol, domain)`; `symbol` `None` when it isn't given.
    fn solveset_full(
        &self,
        cx: &Context,
        f: &Expr,
        symbol: Option<&Expr>,
        domain: &Expr,
    ) -> Result<Expr>;

    /// `_solveset_multi(eqs, syms, domains)`.
    fn solveset_multi(
        &self,
        cx: &Context,
        eqs: &[Expr],
        syms: &[Expr],
        domains: &[Expr],
    ) -> Result<Option<Expr>>;

    /// `solvify(f, symbol, domain)`.
    fn solvify_full(
        &self,
        cx: &Context,
        f: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Option<Vec<Expr>>>;

    /// `_invert(f_x, y, x, domain)`.
    fn invert_dom(
        &self,
        cx: &Context,
        f: &Expr,
        y: &Expr,
        x: &Expr,
        domain: &Expr,
    ) -> Result<(Expr, Expr)>;

    /// `solve_linear(lhs, rhs, symbols, exclude)`.
    fn solve_linear(
        &self,
        cx: &Context,
        lhs: &Expr,
        rhs: &Expr,
        symbols: &[Expr],
        exclude: &[Expr],
    ) -> Result<(Expr, Expr)>;

    /// `_linsolve(eqs, syms)`.
    fn linsolve_eqs(&self, cx: &Context, eqs: &[Expr], syms: &[Expr]) -> Result<Option<Vec<Expr>>>;

    /// `nonlinsolve(system, *symbols)`.
    fn nonlinsolve(&self, cx: &Context, system: &[Expr], symbols: &[Expr]) -> Result<Expr>;

    /// `solve(..., dict=True)` of `sym2 - exprs` for `sym1`.
    fn solve_dicts(
        &self,
        cx: &Context,
        sym1: &[Expr],
        sym2: &[Expr],
        exprs: &[Expr],
    ) -> Result<Vec<Sol>>;

    /// `diophantine(eq, param, syms, permute)`.
    fn diophantine(
        &self,
        cx: &Context,
        eq: &Expr,
        param: Option<&Expr>,
        syms: Option<&[Expr]>,
        permute: bool,
    ) -> Result<Vec<Vec<Expr>>>;

    /// `rsolve(f, y, init)`.
    fn rsolve(
        &self,
        cx: &Context,
        f: &Expr,
        y: &Expr,
        init: &[(Expr, Expr)],
    ) -> Result<Option<Expr>>;
}

static SOLVERS: OnceLock<&'static dyn Solvers> = OnceLock::new();

/// Register the solvers (the first registration wins).
pub fn register(s: &'static dyn Solvers) {
    let _ = SOLVERS.set(s);
}

fn solvers(name: &str) -> Result<&'static dyn Solvers> {
    match SOLVERS.get() {
        Some(s) => Ok(*s),
        None => Err(crate::ext::required::missing(
            "bela-solvers",
            &format!("{name}(...): the solvers are not installed"),
        )),
    }
}

/// `solve(f, *symbols, **flags)`.
pub fn solve(
    cx: &Context,
    f: Vec<Expr>,
    bare_f: bool,
    symbols: Vec<Expr>,
    ordered_symbols: bool,
    flags: SolveFlags,
) -> Result<SolveOutput> {
    solvers("solve")?.solve(cx, f, bare_f, symbols, ordered_symbols, flags)
}

/// `solveset(f, symbol, domain)`.
pub fn solveset(cx: &Context, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
    solvers("solveset")?.solveset_full(cx, f, Some(symbol), domain)
}

/// `solveset(f, symbol, domain)`; `symbol` `None` when it isn't given.
pub fn solveset_full(cx: &Context, f: &Expr, symbol: Option<&Expr>, domain: &Expr) -> Result<Expr> {
    solvers("solveset")?.solveset_full(cx, f, symbol, domain)
}

/// `solveset_complex(f, symbol)`.
pub fn solveset_complex(cx: &Context, f: &Expr, symbol: &Expr) -> Result<Expr> {
    solveset(cx, f, symbol, &cx.complexes())
}

/// `_solveset_multi(eqs, syms, domains)`; `None` when some equation can't
/// be solved to a finite set.
pub fn solveset_multi(
    cx: &Context,
    eqs: &[Expr],
    syms: &[Expr],
    domains: &[Expr],
) -> Result<Option<Expr>> {
    solvers("_solveset_multi")?.solveset_multi(cx, eqs, syms, domains)
}

/// `solvify(f, symbol, domain)`: `None` when SymPy gives `None`.
pub fn solvify_full(
    cx: &Context,
    f: &Expr,
    symbol: &Expr,
    domain: &Expr,
) -> Result<Option<Vec<Expr>>> {
    solvers("solvify")?.solvify_full(cx, f, symbol, domain)
}

/// `invert_real(f_x, y, x)`.
pub fn invert_real(cx: &Context, f: &Expr, y: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
    solvers("invert_real")?.invert_dom(cx, f, y, x, &cx.reals())
}

/// `invert_complex(f_x, y, x, domain)`.
pub fn invert_complex(
    cx: &Context,
    f: &Expr,
    y: &Expr,
    x: &Expr,
    domain: &Expr,
) -> Result<(Expr, Expr)> {
    solvers("invert_complex")?.invert_dom(cx, f, y, x, domain)
}

/// `solve_linear(lhs, rhs, symbols, exclude)`.
pub fn solve_linear(
    cx: &Context,
    lhs: &Expr,
    rhs: &Expr,
    symbols: &[Expr],
    exclude: &[Expr],
) -> Result<(Expr, Expr)> {
    solvers("solve_linear")?.solve_linear(cx, lhs, rhs, symbols, exclude)
}

/// `_linsolve(eqs, syms)`: the value of each symbol (the free ones as
/// themselves), or `None` when the system is inconsistent.
pub fn linsolve_eqs(cx: &Context, eqs: &[Expr], syms: &[Expr]) -> Result<Option<Vec<Expr>>> {
    solvers("linsolve")?.linsolve_eqs(cx, eqs, syms)
}

/// `nonlinsolve(system, *symbols)`.
pub fn nonlinsolve(cx: &Context, system: &[Expr], symbols: &[Expr]) -> Result<Expr> {
    solvers("nonlinsolve")?.nonlinsolve(cx, system, symbols)
}

/// `solve([s - e for s, e in zip(sym2, exprs)], list(sym1), dict=True)`.
pub fn solve_dicts(cx: &Context, sym1: &[Expr], sym2: &[Expr], exprs: &[Expr]) -> Result<Vec<Sol>> {
    solvers("solve")?.solve_dicts(cx, sym1, sym2, exprs)
}

/// `diophantine(eq, param, syms, permute)`: the solutions as tuples in the
/// sorted free symbols of `eq`.
pub fn diophantine(
    cx: &Context,
    eq: &Expr,
    param: Option<&Expr>,
    syms: Option<&[Expr]>,
    permute: bool,
) -> Result<Vec<Vec<Expr>>> {
    solvers("diophantine")?.diophantine(cx, eq, param, syms, permute)
}

/// `rsolve(f, y, init)`.
pub fn rsolve(cx: &Context, f: &Expr, y: &Expr, init: &[(Expr, Expr)]) -> Result<Option<Expr>> {
    solvers("rsolve")?.rsolve(cx, f, y, init)
}
