use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_logic::prelude::*;
use bela_polytools::prelude::PolyRationalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// Whether `e` has a `Piecewise` whose last condition isn't `True`. It may
/// have no value somewhere, though it counts as zero where its expressions
/// are.
fn has_open_piecewise(e: &Expr) -> bool {
    has_func(e, &|f| f == Func::Piecewise)
        && crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(|n| {
                matches!(n.node(), Node::Func(Func::Piecewise, _))
                    && n.args().last().is_some_and(|pair| {
                        !matches!(pair.args()[1].node(), Node::Special(Special::True))
                    })
            })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SimplifyPipelineContextInternal {
    fn simplify_guarded(&self, expr: &Expr, opts: SimplifyOpts) -> Result<Expr>;
}

impl SimplifyPipelineContextInternal for crate::Context {
    fn simplify_guarded(&self, expr: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        #[cfg(feature = "profile-stages")]
        let mut profile = crate::profile_stages::Timer::new();
        #[cfg(test)]
        SIMPLIFY_RUNS.set(SIMPLIFY_RUNS.get() + 1);
        self.check_owned(expr)?;
        if Self::is_expr_node(expr) && facts(expr).zero() == Some(true) && !has_open_piecewise(expr)
        {
            return Ok(if expr.as_number().is_some() {
                expr.clone()
            } else {
                self.zero()
            });
        }
        // `_eval_simplify`
        match expr.node() {
            Node::Compound(Compound::Ext(h), _)
                if h.has(crate::ext::flags::SIMPLIFY)
                    && let Some(r) = crate::ext::family(h.family).simplify(self, expr) =>
            {
                return r;
            }
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => return Ok(expr.clone()),
            // `BasisDependent._eval_simplify`: each component.
            Node::Compound(..) if crate::vector_class::has_components(expr) => {
                return crate::vector_class::map_components(self, expr, &|v| {
                    self.simplify(v, opts)
                });
            }
            Node::Compound(
                Compound::Equality
                | Compound::Unequality
                | Compound::StrictLessThan
                | Compound::LessThan
                | Compound::StrictGreaterThan
                | Compound::GreaterThan,
                _,
            ) => return self.simplify_relational(expr, opts),
            Node::Compound(_, _) if crate::boolean_support::is_boolean_function(expr) => {
                return self.simplify_boolean(expr, opts);
            }
            Node::Func(Func::Piecewise, _) => return self.piecewise_simplify(expr, opts),
            // ExprCondPair._eval_simplify runs even though this Tuple
            // subclass is not an Expr. A parent Piecewise's deep walk
            // simplifies both the expression and its condition here.
            Node::Compound(Compound::ExprCondPair, a) => {
                let args = a
                    .iter()
                    .map(|v| self.simplify(v, opts))
                    .collect::<Result<Vec<_>>>()?;
                return self.rebuild(expr.node(), args);
            }
            // FiniteSet._eval_simplify
            Node::Compound(Compound::FiniteSet, a) => {
                let mut new = vec![];
                for x in a.iter() {
                    new.push(self.simplify(x, opts)?);
                }
                return self.finite_set(new, true);
            }
            Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, _) => {
                return self.integral_eval_simplify(expr, opts);
            }
            Node::Compound(Compound::Sum, _) => return self.sum_eval_simplify(expr, opts),
            Node::Compound(Compound::Product, _) => {
                return self.product_eval_simplify(expr, opts);
            }
            Node::Func(f, _) if is_combinatorial(*f) => {
                // CombinatorialFunction._eval_simplify
                let e = self.combsimp(expr)?;
                let ok = match opts.ratio {
                    None => true,
                    Some(r) => !exceeds_ratio(self, &e, expr, r)?,
                };
                return Ok(if ok { e } else { expr.clone() });
            }
            // BesselBase._eval_simplify
            Node::Func(f, _) if f.is_bessel() => return self.besselsimp(expr),
            // hyper._eval_simplify
            Node::Func(Func::Hyper, _) => return self.hyperexpand(expr),
            Node::Func(f @ (Func::Logaddexp | Func::Logaddexp2 | Func::Cosm1 | Func::Powm1), a) => {
                return crate::ext::codegen_functions::rules().simplify(self, *f, a, opts);
            }
            Node::Func(Func::Sign, a) => {
                return Ok(self.func_(
                    Func::Sign,
                    vec![self.factor_terms(&a[0], false, false, true)],
                ));
            }
            Node::Func(Func::Log, a) if a.len() == 2 => {
                // `log(x, b, evaluate=False)`: simplify's first
                // `bottom_up(expr, normal)` rebuilds it, evaluated.
                return self.simplify(&self.eval_log_base(&a[0], &a[1]), opts);
            }
            Node::Func(Func::Log, a) => {
                // log._eval_simplify
                let inner = self.simplify(&a[0], opts)?;
                let mut e = self.func_(Func::Log, vec![inner]);
                if opts.inverse {
                    e = self.inversecombine(&e)?;
                }
                let e = self.expand_log_only(&e);
                return Ok(
                    if self.simplify_measure(&e) <= self.simplify_measure(expr) {
                        e
                    } else {
                        expr.clone()
                    },
                );
            }
            _ => {}
        }
        #[cfg(feature = "profile-stages")]
        profile.next("sign_collect");
        let signed = self.signsimp(expr, true);
        let original = self.collect_abs(&signed);
        let mut e = original.clone();
        // A Tuple (the limits of a Sum) isn't an Expr, but its elements are
        // simplified (when they aren't sums, products or powers).
        let tuple = matches!(e.node(), Node::Compound(Compound::Tuple, _))
            || matches!(e.node(), Node::Compound(Compound::Ext(h), _)
                if crate::ext::family(h.family).simplify_args(*h));
        if matches!(e.node(), Node::Compound(Compound::Lambda, _))
            || matches!(e.node(), Node::Compound(Compound::Ext(h), _)
                if h.has(crate::ext::flags::NOT_EXPR))
            || matches!(e.node(), Node::Compound(k, a) if k.is_set() && !a.is_empty())
        {
            // Non-Expr Basic objects (the sets) still reach simplify's deep
            // expression walk and done(), which evaluates interconnections
            // and sets by default. (A Lambda is an Expr whose walk only
            // rebuilds it with its arguments simplified.)
            let rebuilt = self.replace_bottom_up(&e, &mut |x| {
                if (Self::is_expr_node(x)
                    || matches!(x.node(), Node::Compound(Compound::Lambda, _)))
                    && !x.args().is_empty()
                    && !matches!(
                        x.node(),
                        Node::Add(_)
                            | Node::Mul(_)
                            | Node::Pow(_)
                            | Node::Func(Func::Exp | Func::ExpPolar, _)
                    )
                {
                    let args = x
                        .args()
                        .iter()
                        .map(|v| self.simplify(v, opts))
                        .collect::<Result<Vec<_>>>()?;
                    return self.rebuild(x.node(), args).map(Some);
                }
                Ok(None)
            })?;
            return self.simplify_done(&rebuilt, opts);
        }
        if e.args().is_empty() || !(Self::is_expr_node(&e) || tuple) {
            return Ok(e);
        }
        if opts.inverse && has_where(&e, |n| matches!(n.node(), Node::Func(..) | Node::Apply(..))) {
            e = self.inversecombine(&e)?;
            if e.args().is_empty() {
                return Ok(e);
            }
        }
        let handled = |x: &Expr| {
            matches!(
                x.node(),
                Node::Add(_)
                    | Node::Mul(_)
                    | Node::Pow(_)
                    | Node::Func(Func::Exp | Func::ExpPolar, _)
            )
        };
        #[cfg(feature = "profile-stages")]
        profile.next("deep_args");
        // Simplify the arguments of everything else.
        e = if let Some(image) = super::subexpr::deep_args(self, &e, opts)? {
            image
        } else {
            self.replace_bottom_up(&e, &mut |x| {
                if Self::is_expr_node(x) && !x.args().is_empty() && !handled(x) {
                    let mut new = vec![];
                    for a in sympy_args(x) {
                        new.push(self.simplify(&a, opts)?);
                    }
                    return Ok(Some(self.rebuild(x.node(), new)?));
                }
                Ok(None)
            })?
        };
        if !handled(&e) {
            return self.simplify_done(&e, opts);
        }
        if !crate::assume::commutes(&e) {
            e = self.nc_simplify(&e, true)?;
        }
        #[cfg(feature = "profile-stages")]
        profile.next("floats");
        // rationalize Floats
        let has_float = |x: &Expr| {
            post_order(std::slice::from_ref(x))
                .iter()
                .any(|n| matches!(n.as_number(), Some(crate::number::Number::Float(_))))
        };
        let floats = opts.rational != Some(false) && has_float(&e);
        if floats {
            let o = crate::build::simplification_options::NsimplifyOpts {
                rational: Some(true),
                ..Default::default()
            };
            e = self.nsimplify(&e, &o)?;
        }
        #[cfg(feature = "profile-stages")]
        profile.next("normal");
        // `_bottom_up(expr, lambda w: w.normal())`
        e = self.bottom_up(&e, &mut |w| {
            if Self::is_expr_node(w) {
                self.normal(w)
            } else {
                w.clone()
            }
        });
        #[cfg(feature = "profile-stages")]
        profile.next("powsimp_content");
        let ps = self.powsimp(&e, false, Combine::All, false);
        let (c, p) = self.as_content_primitive(&ps, true);
        e = self.mul_(vec![c, p]);
        #[cfg(feature = "profile-stages")]
        profile.next("cancel");
        let ce = self.cancel(&e, &[])?;
        #[cfg(feature = "profile-stages")]
        profile.next("expand_cancel");
        let expanded = self.mexpand_(&ce);
        // Numeric native expressions have no Python callbacks. If a candidate
        // is the very same input, reuse this invocation's result rather than
        // rerunning the same polynomial transform. No cross-call memo or
        // idempotence assumption is needed; differing inputs still run fully.
        let pure_numeric = e.is_constant() && !e.has_opaque();
        let expanded_cancelled = if pure_numeric && expanded == e {
            ce.clone()
        } else {
            self.cancel(&expanded, &[])?
        };
        let expr1 = self.shorter(&[ce, expanded_cancelled]);
        #[cfg(feature = "profile-stages")]
        profile.next("together");
        let together = self.together_deep(&e, true);
        let together1 = if pure_numeric && expr1 == e {
            together.clone()
        } else {
            self.together_deep(&expr1, true)
        };
        let expr2 = self.shorter(&[together, together1]);
        e = match opts.ratio {
            None => expr2,
            Some(_) => self.shorter(&[expr2, expr1, e]),
        };
        #[cfg(feature = "profile-stages")]
        profile.next("factor_terms");
        e = self.factor_terms(&e, false, false, false);
        #[cfg(feature = "profile-stages")]
        profile.next("special");
        if has_func(&e, &|f| f == Func::Sign) {
            e = self.rewrite(&e, crate::rewrite::Target::Abs)?;
        }
        let has_pw = |x: &Expr| has_func(x, &|f| f == Func::Piecewise);
        if has_pw(&e) {
            e = self.piecewise_fold(&e, Some(true))?;
            e = self.simplify_done(&e, opts)?;
            if has_pw(&e) {
                e = self.piecewise_fold(&e, Some(true))?;
                // kroneckersimp also affects Piecewise
                if has_func(&e, &|f| f == Func::KroneckerDelta) {
                    e = self.kroneckersimp(&e)?;
                }
                if has_pw(&e) {
                    let no_doit = SimplifyOpts {
                        doit: false,
                        ..opts
                    };
                    // It can also be inside, such as in an integral.
                    if matches!(e.node(), Node::Func(Func::Piecewise, _)) {
                        e = self.piecewise_simplify(&e, no_doit)?;
                    }
                    if has_pw(&e) {
                        return Ok(
                            self.shorter(&[e.clone(), self.factor_terms(&e, false, false, true)])
                        );
                    }
                }
            }
        }
        // hyperexpand automatically only works on hypergeometric terms
        if has_func(&e, &|f| matches!(f, Func::Hyper | Func::Meijerg)) {
            e = self.hyperexpand(&e)?;
        }
        if has_func(&e, &|f| f == Func::KroneckerDelta) {
            e = self.kroneckersimp(&e)?;
        }
        if has_func(&e, &|f| f.is_bessel()) {
            e = self.besselsimp(&e)?;
        }
        #[cfg(feature = "profile-stages")]
        profile.next("trigsimp");
        if has_func(&e, &is_trig_or_hyp) {
            e = self.trigsimp_for_simplify(&e)?;
        }
        #[cfg(feature = "profile-stages")]
        profile.next("log_combsimp");
        if has_func(&e, &|f| f == Func::Log) {
            let expanded = self.expand_log_full(&e, true, false, false)?;
            let combined = self.logcombine(&e, false);
            if let Some(error) = crate::build::take_deferred_error() {
                return Err(error);
            }
            e = self.shorter(&[expanded, combined]);
        }
        if has_func(&e, &|f| is_combinatorial(f) || f == Func::Gamma) {
            e = self.combsimp(&e)?;
        }
        if post_order(std::slice::from_ref(&e))
            .iter()
            .any(crate::build::concrete::is_sum)
        {
            e = self.sum_simplify(&e, opts)?;
        }
        // `expr.xreplace({i: factor_terms(i) for i in expr.atoms(Integral)})`
        let integrals: Vec<Expr> = post_order(std::slice::from_ref(&e))
            .into_iter()
            .filter(|n| {
                matches!(
                    n.node(),
                    Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, _)
                )
            })
            .collect();
        if !integrals.is_empty() {
            let map: crate::hash::ExprMap<Expr> = integrals
                .iter()
                .map(|i| (i.clone(), self.factor_terms(i, false, false, true)))
                .collect();
            e = self.xreplace_one(&e, &map);
        }
        if post_order(std::slice::from_ref(&e))
            .iter()
            .any(crate::build::concrete::is_product)
        {
            e = self.product_simplify(&e, opts)?;
        }
        // No registry callback is installed for pure-engine callers. Avoid a
        // whole-DAG quantity scan when there is no stage to invoke anyway.
        if let Some(callback) = quantity_simplifier() {
            if post_order(std::slice::from_ref(&e)).iter().any(|n| {
                matches!(n.node(), Node::Compound(Compound::Ext(h), _)
                        if h.has(crate::ext::flags::SIMPLIFY_STAGE))
            }) {
                QUANTITY_CALLS.set(QUANTITY_CALLS.get() + 1);
                e = callback(&e);
            }
        }
        #[cfg(feature = "profile-stages")]
        profile.next("powsimp_final");
        let mut short = self.shorter(&[
            self.powsimp(&e, true, Combine::Exp, false),
            self.powsimp(&e, false, Combine::All, false),
            e.clone(),
        ]);
        short = self.shorter(&[short.clone(), self.cancel(&short, &[])?]);
        let only = |h: Hints| h;
        let mul_only = only(Hints {
            deep: true,
            power_base: false,
            power_exp: false,
            mul: true,
            log: false,
            multinomial: false,
            basic: false,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        });
        let pexp_only = Hints {
            mul: false,
            power_exp: true,
            ..mul_only
        };
        #[cfg(feature = "profile-stages")]
        profile.next("expand_factor_final");
        let epe = self.expand_with(&self.expand_with(&short, &mul_only), &pexp_only);
        short = self.shorter(&[
            short.clone(),
            self.factor_terms(&short, false, false, true),
            epe,
        ]);
        #[cfg(feature = "profile-stages")]
        profile.next("exptrigsimp");
        // `ExpBase` covers exp_polar too.
        if has_func(&short, &|f| {
            matches!(f, Func::Exp | Func::ExpPolar) || is_trig_or_hyp(f)
        })
            || post_order(std::slice::from_ref(&short))
                .iter()
                .any(|n| matches!(n.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(Special::E))))
        {
            short = self.exptrigsimp_(&short)?;
        }
        #[cfg(feature = "profile-stages")]
        profile.next("finish");
        // `hollow_mul`: Mul(Number, Add) re-evaluated.
        e = self.xreplace_transform(
            &short,
            &|x| {
                matches!(x.node(), Node::Mul(_)) && {
                    let a = sympy_args(x);
                    a.len() == 2
                        && a[0].as_number().is_some()
                        && matches!(a[1].node(), Node::Add(_))
                        && crate::assume::commutes(x)
                }
            },
            &|x| self.mul_(sympy_args(x)),
        );
        let (numer, denom) = self.as_numer_denom(&e);
        if let Node::Add(_) = denom.node() {
            let r = self.radsimp(&self.pow_(&denom, &self.int(-1)), false, 1)?;
            let (n, d) = self.fraction(&r, false);
            if !n.is_one() {
                let num = self.expand_(&self.mul_(vec![numer, n]));
                e = self.div_(&num, &d);
            }
        }
        if self.could_extract_minus_sign(&e) {
            let (n, d) = self.fraction(&e, false);
            if !d.is_zero() {
                e = self.signsimp(&self.div_(&self.neg_(&n), &self.neg_(&d)), true);
            }
        }
        if let Some(r) = opts.ratio {
            if exceeds_ratio(self, &e, &original, r)? {
                e = original;
            }
        }
        if floats && opts.rational.is_none() {
            e = self.nfloat(&e, 15)?;
        }
        self.simplify_done(&e, opts)
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_12.rs"));
