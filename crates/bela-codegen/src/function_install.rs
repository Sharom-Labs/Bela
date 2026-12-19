//! Codegen-function rule registration. Kept outside the module root so its
//! calls receive the generated owner prelude during the residual peel.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Once;

use crate::assume::Fact;
use crate::build::simplify_settings::SimplifyOpts;
use crate::ext::codegen_functions::{CodegenFunctions, register};
use crate::rewrite::Target;
use crate::{Context, Expr, Func, Result};

struct Methods;

impl CodegenFunctions for Methods {
    fn eval(&self, cx: &Context, f: Func, args: &[Expr]) -> Option<Expr> {
        cx.eval_codegen_fn(f, args)
    }

    fn fdiff(&self, cx: &Context, e: &Expr, f: Func, args: &[Expr], i: usize) -> Option<Expr> {
        cx.codegen_fdiff(e, f, args, i)
    }

    fn fact(&self, cx: &Context, f: Func, args: &[Expr], fact: Fact) -> Option<Option<bool>> {
        super::codegen_fns::fact(cx, f, args, fact)
    }

    fn expand_func(&self, cx: &Context, f: Func, args: &[Expr]) -> Option<Expr> {
        cx.codegen_expand_func(f, args)
    }

    fn rewrite(
        &self,
        cx: &Context,
        f: Func,
        args: &[Expr],
        target: Target,
    ) -> Result<Option<Expr>> {
        cx.codegen_rewrite(f, args, target)
    }

    fn rewrite_for_evalf(&self, cx: &Context, f: Func, args: &[Expr]) -> Option<Expr> {
        cx.codegen_rewrite_for_evalf(f, args)
    }

    fn simplify(&self, cx: &Context, f: Func, args: &[Expr], opts: SimplifyOpts) -> Result<Expr> {
        cx.codegen_simplify(f, args, opts)
    }
}

/// Install codegen function rules before constructing/evaluating them.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| register(&Methods));
}
