//! Registration of the solvers with the kernel's extension points: the
//! entry points kernel code calls (`ext::solve`: sets, calculus,
//! summation, `equals`, series, ... call `solve` and `solveset` as SymPy's
//! modules do through function-local imports) and the lifecycle of the
//! solvers' memos.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Context, Expr};
use crate::ext::solve::{Sol, SolveFlags, SolveOutput, Solvers};

/// Register the solvers' hooks (idempotent and cheap: the bindings call it
/// at start-up, before any user code).
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::ext::solve::register(&Installed);
        crate::ext::lifecycle::register(&Lifecycle);
    });
}

/// The solver entry points, each the `Context` method of the same name.
struct Installed;

impl Solvers for Installed {
    fn solve(
        &self,
        cx: &Context,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: SolveFlags,
    ) -> Result<SolveOutput> {
        cx.solve(f, bare_f, symbols, ordered_symbols, flags)
    }

    fn solveset_full(
        &self,
        cx: &Context,
        f: &Expr,
        symbol: Option<&Expr>,
        domain: &Expr,
    ) -> Result<Expr> {
        cx.solveset_full(f, symbol, domain)
    }

    fn solveset_multi(
        &self,
        cx: &Context,
        eqs: &[Expr],
        syms: &[Expr],
        domains: &[Expr],
    ) -> Result<Option<Expr>> {
        cx.solveset_multi(eqs, syms, domains)
    }

    fn solvify_full(
        &self,
        cx: &Context,
        f: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Option<Vec<Expr>>> {
        cx.solvify_full(f, symbol, domain)
    }

    fn invert_dom(
        &self,
        cx: &Context,
        f: &Expr,
        y: &Expr,
        x: &Expr,
        domain: &Expr,
    ) -> Result<(Expr, Expr)> {
        cx.invert_dom(f, y, x, domain)
    }

    fn solve_linear(
        &self,
        cx: &Context,
        lhs: &Expr,
        rhs: &Expr,
        symbols: &[Expr],
        exclude: &[Expr],
    ) -> Result<(Expr, Expr)> {
        cx.solve_linear(lhs, rhs, symbols, exclude)
    }

    fn linsolve_eqs(&self, cx: &Context, eqs: &[Expr], syms: &[Expr]) -> Result<Option<Vec<Expr>>> {
        cx.linsolve_eqs(eqs, syms)
    }

    fn nonlinsolve(&self, cx: &Context, system: &[Expr], symbols: &[Expr]) -> Result<Expr> {
        cx.nonlinsolve(system, symbols)
    }

    fn solve_dicts(
        &self,
        cx: &Context,
        sym1: &[Expr],
        sym2: &[Expr],
        exprs: &[Expr],
    ) -> Result<Vec<Sol>> {
        cx.solve_dicts(sym1, sym2, exprs)
    }

    fn diophantine(
        &self,
        cx: &Context,
        eq: &Expr,
        param: Option<&Expr>,
        syms: Option<&[Expr]>,
        permute: bool,
    ) -> Result<Vec<Vec<Expr>>> {
        cx.diophantine(eq, param, syms, permute)
    }

    fn rsolve(
        &self,
        cx: &Context,
        f: &Expr,
        y: &Expr,
        init: &[(Expr, Expr)],
    ) -> Result<Option<Expr>> {
        cx.rsolve(f, y, init)
    }
}

/// The algebraic solver memos, emptied with the
/// construction memos (SymPy's `clear_cache`).
struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn clear_thread_memos(&self) {
        crate::solve::clear_memo();
    }
}
