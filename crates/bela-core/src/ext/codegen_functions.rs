//! The class methods of the functions of `sympy.codegen` (C99, NumPy,
//! SciPy and Fortran functions), supplied by `bela-codegen`.
//!
//! Function tags, arities, class identity and numeric evaluation machinery
//! remain in the kernel. Until a provider is installed, class methods answer
//! "no rule", as for an undefined function. The engine installs the provider
//! before construction, assumptions, differentiation or numeric probing.

use std::sync::OnceLock;

use crate::assume::Fact;
use crate::build::simplify_settings::SimplifyOpts;
use crate::rewrite::Target;
use crate::{Context, Expr, Func, Result};

/// Typed function behavior, not a provider for codegen AST/token heads.
pub trait CodegenFunctions: Send + Sync + 'static {
    // prep-leaves: defaults preserve the generic no-class-rule behavior.
    fn eval(&self, _cx: &Context, _f: Func, _args: &[Expr]) -> Option<Expr> {
        None
    }

    /// Zero-based argument index, matching the kernel's fdiff dispatch.
    fn fdiff(&self, _cx: &Context, _e: &Expr, _f: Func, _args: &[Expr], _i: usize) -> Option<Expr> {
        None
    }

    /// None means no handler; Some(None) means a handler answered unknown.
    fn fact(&self, _cx: &Context, _f: Func, _args: &[Expr], _fact: Fact) -> Option<Option<bool>> {
        None
    }

    fn expand_func(&self, _cx: &Context, _f: Func, _args: &[Expr]) -> Option<Expr> {
        None
    }

    fn rewrite(
        &self,
        _cx: &Context,
        _f: Func,
        _args: &[Expr],
        _target: Target,
    ) -> Result<Option<Expr>> {
        Ok(None)
    }

    /// A rewrite to evaluate numerically; precision policy remains in evalf.
    fn rewrite_for_evalf(&self, _cx: &Context, _f: Func, _args: &[Expr]) -> Option<Expr> {
        None
    }

    fn simplify(&self, cx: &Context, f: Func, args: &[Expr], _opts: SimplifyOpts) -> Result<Expr> {
        Ok(cx.func_(f, args.to_vec()))
    }
}

struct Uninstalled;
impl CodegenFunctions for Uninstalled {
    fn rewrite(
        &self,
        _cx: &Context,
        _f: Func,
        _args: &[Expr],
        _target: Target,
    ) -> Result<Option<Expr>> {
        Err(super::required::missing("bela-codegen", "codegen rewrite"))
    }

    fn simplify(
        &self,
        _cx: &Context,
        _f: Func,
        _args: &[Expr],
        _opts: SimplifyOpts,
    ) -> Result<Expr> {
        Err(super::required::missing(
            "bela-codegen",
            "codegen simplify",
        ))
    }
}

static HOOK: OnceLock<&'static dyn CodegenFunctions> = OnceLock::new();
static UNINSTALLED: Uninstalled = Uninstalled;

/// Register the provider once; repeated installation is harmless.
pub fn register(methods: &'static dyn CodegenFunctions) {
    let _ = HOOK.set(methods);
}

#[inline]
pub fn rules() -> &'static dyn CodegenFunctions {
    HOOK.get().copied().unwrap_or_else(|| {
        let _ = super::required::missing("bela-codegen", "codegen function methods");
        &UNINSTALLED
    })
}

/// Assumption-handler facade, also used through build's existing alias.
pub fn fact(cx: &Context, f: Func, args: &[Expr], fact: Fact) -> Option<Option<bool>> {
    rules().fact(cx, f, args, fact)
}
