//! Registration of the polys subsystem with the kernel's extension points:
//! the class behaviour of `Poly`/`PurePoly`, `CRootOf` and `RootSum`, the
//! polynomial algorithms SymPy's core imports lazily
//! (`crate::ext::polys`), and the lifecycle of the polys memos.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr};

/// Register the polys subsystem's hooks (idempotent and cheap: the
/// bindings call it at start-up, and the polys constructors call it before
/// building a node).
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::ext::polys::register(&PolysHooks);
        crate::ext::lifecycle::register(&Lifecycle);
    });
}

/// The polys memos, emptied with the kernel's construction memos.
struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn clear_thread_memos(&self) {
        super::polytools::factor::clear_memo();
        super::poly::clear_memo();
        super::options::clear_memo();
    }
}

struct PolysHooks;

impl crate::ext::polys::Polys for PolysHooks {
    fn rebuild(&self, cx: &Context, k: Compound, args: &[Expr]) -> Result<Expr> {
        match k {
            Compound::CRootOf => cx.crootof_rebuild(args),
            Compound::Poly | Compound::PurePoly => cx.poly_rebuild(k == Compound::PurePoly, args),
            Compound::RootSum => cx.rootsum_rebuild(args),
            _ => Err(Error::InvalidArgument(format!(
                "{} is not a polys class",
                k.name()
            ))),
        }
    }

    fn eval_subs(&self, cx: &Context, e: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>> {
        if super::rootof::is_rootof(e) {
            Ok(Some(cx.crootof_eval_subs(e, old, new)))
        } else {
            cx.poly_node_eval_subs(e, old, new).map(Some)
        }
    }

    fn poly_derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Result<Option<Expr>> {
        cx.poly_node_derivative(e, s)
    }

    fn rootsum_derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Result<Expr> {
        cx.rootsum_eval_derivative(e, s)
    }

    fn rootsum_doit(&self, cx: &Context, e: &Expr) -> Result<Expr> {
        cx.rootsum_doit(e)
    }

    fn evalf(&self, cx: &Context, e: &Expr, prec: i64) -> Option<Expr> {
        if super::rootof::is_rootof(e) {
            cx.crootof_evalf(e, prec).ok()
        } else {
            cx.rootsum_evalf(e, prec)
        }
    }

    fn crootof_is_eq(&self, cx: &Context, lhs: &Expr, rhs: &Expr) -> Option<Option<bool>> {
        cx.crootof_is_eq(lhs, rhs)
    }

    fn crootof_conjugate(&self, cx: &Context, e: &Expr) -> Result<Expr> {
        cx.crootof_conjugate(e)
    }

    fn crootof_is_real(&self, cx: &Context, e: &Expr) -> Result<bool> {
        cx.crootof_is_real(e)
    }

    fn crootof_is_imaginary(&self, cx: &Context, e: &Expr) -> Result<bool> {
        cx.crootof_is_imaginary(e)
    }

    fn poly_binop(&self, cx: &Context, op: char, a: &Expr, b: &Expr) -> Result<Expr> {
        cx.poly_node_binop(op, a, b)
    }

    fn rootsum_new(
        &self,
        cx: &Context,
        expr: &Expr,
        func: Option<&Expr>,
        x: Option<&Expr>,
        auto: bool,
        quadratic: bool,
    ) -> Result<Expr> {
        cx.rootsum_new(expr, func, x, auto, quadratic, false)
    }

    fn clear_caches(&self) {
        super::rootof::cache::clear();
    }

    fn gcd(&self, cx: &Context, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr> {
        cx.poly_gcd(f, g, gens)
    }

    fn cancel(&self, cx: &Context, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        cx.polytools_cancel(e, gens)
    }

    fn ratsimp(&self, cx: &Context, e: &Expr) -> Result<Expr> {
        cx.polytools_ratsimp(e)
    }

    fn factor(&self, cx: &Context, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        cx.polytools_factor(e, gens)
    }

    fn minimal_polynomial(&self, cx: &Context, ex: &Expr) -> Result<(Expr, Expr)> {
        cx.minimal_polynomial(ex, None, true, None)
    }

    fn minpoly_is_zero(&self, cx: &Context, e: &Expr) -> Option<bool> {
        cx.minpoly_is_zero(e)
    }

    fn univariate_roots(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
    ) -> Option<std::result::Result<Vec<Expr>, Vec<Expr>>> {
        let gens = std::slice::from_ref(x);
        let p = cx.poly_from_expr(e, gens).ok()?.ok()?;
        match cx.poly_real_roots(&p) {
            Ok(rs) => Some(Ok(rs.into_iter().map(|(r, _)| r).collect())),
            Err(_) => {
                let opts = super::roots::RootsOpts::default();
                let raw = cx.roots_expr(e, gens, opts).ok()??;
                Some(Err(cx
                    .roots_merge(raw)
                    .into_iter()
                    .map(|(r, _)| r)
                    .collect()))
            }
        }
    }

    fn all_coeffs(&self, cx: &Context, e: &Expr, gens: &[Expr]) -> Result<Vec<Expr>> {
        let p = cx.poly_new(e, gens, None)?;
        cx.poly_all_coeffs(&p)
    }

    fn hypersimp(&self, cx: &Context, f: &Expr, k: &Expr) -> Result<Option<Expr>> {
        cx.poly_hypersimp(f, k)
    }

    fn hypersimilar(&self, cx: &Context, f: &Expr, g: &Expr, k: &Expr) -> Result<bool> {
        cx.poly_hypersimilar(f, g, k)
    }

    fn sqrtdenest(&self, cx: &Context, e: &Expr, max_iter: usize) -> Result<Expr> {
        cx.poly_sqrtdenest(e, max_iter)
    }

    fn sqrt_match(&self, cx: &Context, e: &Expr) -> Result<Vec<Expr>> {
        cx.poly_sqrt_match(e)
    }

    fn sqrt_numeric_denest(
        &self,
        cx: &Context,
        a: &Expr,
        b: &Expr,
        r: &Expr,
        d2: &Expr,
    ) -> Option<Expr> {
        cx.poly_sqrt_numeric_denest(a, b, r, d2)
    }

    fn sqrt_biquadratic_denest(
        &self,
        cx: &Context,
        e: &Expr,
        a: &Expr,
        b: &Expr,
        r: &Expr,
        d2: &Expr,
    ) -> Result<Option<Expr>> {
        cx.poly_sqrt_biquadratic_denest(e, a, b, r, d2)
    }

    fn nthroot(&self, cx: &Context, e: &Expr, n: &Expr, max_len: usize, prec: i64) -> Result<Expr> {
        cx.poly_nthroot(e, n, max_len, prec)
    }

    fn together(&self, cx: &Context, e: &Expr) -> Expr {
        cx.polytools_together_(e)
    }

    fn polynomial_expr(&self, cx: &Context, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        let p = cx.poly_new(e, gens, None)?;
        Ok(cx.poly_as_expr(&p))
    }

    fn polynomial_terms(
        &self,
        cx: &Context,
        e: &Expr,
        gens: &[Expr],
    ) -> Result<Vec<(Vec<usize>, Expr)>> {
        let p = cx.poly_new(e, gens, None)?;
        Ok(cx.poly_terms(&p))
    }

    fn polynomial_cancel(
        &self,
        cx: &Context,
        n: &Expr,
        d: &Expr,
        gens: &[Expr],
    ) -> Result<(Expr, Expr, Expr)> {
        let pn = cx.poly_new(n, gens, None)?;
        let pd = cx.poly_new(d, gens, None)?;
        let (c, n, d) = cx.poly_cancel_pair(&pn, &pd)?;
        Ok((c, cx.poly_as_expr(&n), cx.poly_as_expr(&d)))
    }

    fn apart(&self, cx: &Context, e: &Expr, x: Option<&Expr>, full: bool) -> Result<Expr> {
        cx.apart(e, x, full)
    }

    fn gcd_list(&self, cx: &Context, seq: &[Expr]) -> Result<Expr> {
        cx.polytools_gcd_seq(seq)
    }

    fn efficient_coeffs(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Option<Vec<Expr>>> {
        let opts = super::options::PolyOpts {
            gens: vec![x.clone()],
            expand: false,
            ..Default::default()
        };
        match cx.poly_efficient(e, &opts) {
            Ok(p) => cx.poly_all_coeffs(&p).map(Some),
            Err(_) => Ok(None),
        }
    }

    fn sparse_dicts(
        &self,
        cx: &Context,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<Vec<Vec<(Vec<crate::Integer>, Expr)>>> {
        cx.parallel_dict_if_gens(exprs, gens)
    }

    fn decompogen(&self, cx: &Context, f: &Expr, symbol: &Expr) -> Result<Vec<Expr>> {
        cx.polytools_decompogen(f, symbol)
    }

    fn delta_expand_rule(&self, cx: &Context, d: &Expr, x: &Expr) -> Result<Expr> {
        cx.polytools_delta_expand_rule(d, x)
    }

    fn algebraic_number_value(&self, e: &Expr) -> Option<Expr> {
        super::display_value::algebraic_number_value(e)
    }

    fn algebraic_coeffs(&self, cx: &Context, root: &Expr, coeffs: &[Expr]) -> Option<Vec<Expr>> {
        cx.algnum_coeffs_of_args(root, coeffs)
    }

    fn poly_str(&self, cx: &Context, e: &Expr) -> Result<String> {
        let p = cx.poly_of_node(e)?;
        Ok(cx.poly_str(&p))
    }

    fn rational_polynomial(&self, _cx: &Context, e: &Expr, variables: &[Expr]) -> bool {
        let ring = bela_polys::rings::PolyRing::new(
            variables.iter().map(super::bridge::expr_gen).collect(),
            bela_polys::domain::Dom::QQ,
        );
        super::bridge::ring_from_expr(e, &ring).is_ok()
    }

    fn named_poly_expr(
        &self,
        cx: &Context,
        kind: crate::orthopoly_data::OrthoKind,
        n: &Expr,
        x: Option<&Expr>,
        params: &[Expr],
    ) -> Result<Expr> {
        let p = cx.named_poly(kind, n, x, params)?;
        Ok(cx.poly_as_expr(&p))
    }

    fn named_poly_derivative(
        &self,
        cx: &Context,
        kind: crate::orthopoly_data::OrthoKind,
        n: &Expr,
        x: &Expr,
        params: &[Expr],
        order: usize,
    ) -> Result<Expr> {
        let p = cx.named_poly(kind, n, Some(x), params)?;
        let rep = bela_polys::densetools::dup_diff(p.rep.leaf(), order, &p.dom);
        let dp = super::poly::Poly {
            rep: bela_polys::densebasic::Dmp::L(rep),
            gens: p.gens.clone(),
            dom: p.dom.clone(),
        };
        Ok(cx.poly_as_expr(&dp))
    }

    fn solve_inequality(&self, cx: &Context, ie: &Expr, s: &Expr, linear: bool) -> Result<Expr> {
        cx.polytools_solve_inequality_(ie, s, linear)
    }

    fn reduce_rational_inequalities(
        &self,
        cx: &Context,
        exprs: &[Vec<crate::build::inequality_types::RatItem>],
        gv: &Expr,
        relational: bool,
    ) -> Result<Expr> {
        cx.polytools_reduce_rational_inequalities(exprs, gv, relational)
    }

    fn degree_in(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
        cx.poly_degree_in(e, x)
    }
}
