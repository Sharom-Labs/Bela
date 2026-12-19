//! Registration of the special functions' class methods with the kernel
//! (`crate::ext::special_functions`). The bindings call [`install`] at
//! start-up (the Python module's init, `bela_context_new` and
//! `bela_context_global`); Rust code that builds special functions
//! without a binding calls it first, or they stay unevaluated.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Once;

use crate as payloads;
use crate::assume::Fact;
use crate::error::Result;
use crate::expr::{Context, Expr, Func};
use crate::ext::special_functions::{SpecialFunctions, register};
use bela_core::rewrite::Target;

struct Methods;

impl SpecialFunctions for Methods {
    fn eval(&self, cx: &Context, f: Func, args: &[Expr]) -> Option<Expr> {
        if f.is_orthopoly() {
            cx.eval_orthopoly(f, args)
        } else if f.is_function_payload() {
            payloads::payload_eval(cx, f, args)
        } else {
            cx.eval_special(f, args)
        }
    }

    fn fdiff(&self, cx: &Context, e: &Expr, f: Func, args: &[Expr], i: usize) -> Option<Expr> {
        if f.is_function_payload() {
            payloads::payload_fdiff(cx, e, f, args, i)
        } else {
            cx.special_fdiff(e, f, args, i)
        }
    }

    fn fdiff_checked(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        i: usize,
    ) -> Result<Option<Expr>> {
        if f.is_orthopoly() {
            cx.orthopoly_fdiff(f, args, i)
        } else {
            Ok(self.fdiff(cx, e, f, args, i))
        }
    }

    fn conjugate(&self, cx: &Context, f: Func, args: &[Expr]) -> Option<Expr> {
        if f.is_orthopoly() {
            cx.orthopoly_conjugate(f, args)
        } else if f.is_function_payload() {
            payloads::payload_conjugate(cx, f, args)
        } else {
            cx.special_conjugate(f, args)
        }
    }

    fn expand_func(&self, cx: &Context, e: &Expr, f: Func, args: &[Expr]) -> Option<Expr> {
        if f.is_function_payload() {
            payloads::payload_expand(cx, e, f, args)
        } else {
            cx.special_expand_func(e, f, args)
        }
    }

    fn fact(&self, cx: &Context, f: Func, args: &[Expr], fact: Fact) -> Option<Option<bool>> {
        if f.is_function_payload() {
            payloads::payload_fact(cx, f, args, fact)
        } else {
            super::facts::fact(cx, f, args, fact)
        }
    }

    fn rewrite(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        target: Target,
    ) -> Result<Option<Expr>> {
        if f.is_orthopoly() {
            return cx.orthopoly_rewrite(f, args, target);
        }
        // Preserve the existing special-function rules' priority over F1.
        if let Some(r) = cx.special_rewrite(e, f, args, target)? {
            return Ok(Some(r));
        }
        if f.is_function_payload() {
            payloads::payload_rewrite(cx, e, f, args, target)
        } else {
            Ok(None)
        }
    }

    fn delta_rewrite(&self, cx: &Context, e: &Expr, args: &[Expr]) -> Result<Option<Expr>> {
        cx.delta_as_singularity(e, args)
    }

    fn as_real_imag(&self, cx: &Context, f: Func, args: &[Expr]) -> Option<(Expr, Expr)> {
        match f {
            Func::Airyai | Func::Airybi | Func::Airyaiprime | Func::Airybiprime => {
                Some(cx.airy_as_real_imag(f, &args[0]))
            }
            _ => None,
        }
    }

    fn doit(&self, cx: &Context, f: Func, e: &Expr, args: &[Expr]) -> Option<Result<Expr>> {
        match f {
            Func::Beta => Some(cx.beta_doit(e, &args[0], args.get(1).unwrap_or(&args[0]))),
            Func::LeviCivita => Some(cx.levicivita_doit(e)),
            _ => None,
        }
    }

    fn param_derivative(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        s: &Expr,
    ) -> Result<Option<Expr>> {
        cx.tuple_params_derivative(e, f, args, s)
    }

    fn taylor_term(&self, cx: &Context, f: Func, n: i64, x: &Expr) -> Option<Expr> {
        cx.special_taylor_term(f, n, x)
    }

    fn nseries(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Option<&Expr>,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        cx.sf_nseries(e, f, args, x, n, logx, cdir)
    }

    fn leading_term(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Option<&Expr>,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        cx.sf_leading_term(e, f, args, x, logx, cdir)
    }

    fn aseries(
        &self,
        cx: &Context,
        e: &Expr,
        n: &Expr,
        args0: &[Expr],
        x: &Expr,
        logx: Option<&Expr>,
    ) -> Result<Option<Expr>> {
        cx.sf_aseries(e, n, args0, x, logx)
    }

    fn tractable_limitvar(
        &self,
        cx: &Context,
        e: &Expr,
        new: &[Expr],
        limitvar: &Expr,
    ) -> Result<Option<Expr>> {
        cx.special_tractable_limitvar(e, new, limitvar)
    }

    fn is_meromorphic(
        &self,
        cx: &Context,
        f: Func,
        args: &[Expr],
        x: &Expr,
        a: &Expr,
        z_merom: Option<bool>,
    ) -> Result<Option<bool>> {
        cx.bessel_is_meromorphic(f, args, x, a, z_merom)
    }
    fn modulo(&self, cx: &Context, n: &Expr, d: &Expr) -> Option<Expr> {
        payloads::payload_modulo(cx, n, d)
    }

    fn expand_delta(&self, cx: &Context, d: &Expr, x: &Expr) -> Result<Expr> {
        payloads::payload_delta_expand(cx, d, x)
    }

    fn evalf(&self, cx: &Context, f: Func, args: &[Expr], prec: i64) -> Option<Option<Expr>> {
        payloads::payload_evalf(cx, f, args, prec)
    }

    fn mpmath(
        &self,
        f: Func,
        args: &[bela_mp::context::MpNum],
        prec: i64,
    ) -> Option<bela_mp::context::MpNum> {
        payloads::payload_mpmath(f, args, prec)
    }
}

static METHODS: Methods = Methods;

/// Register the special functions with the kernel (idempotent).
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register(&METHODS);
        bela_core::rewrite::rules::register_subject_rewrite(|cx, expr, args, target| {
            cx.rewrite_subject_payload(expr, args, target)
        });
    });
}
