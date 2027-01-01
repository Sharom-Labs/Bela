//! The Gruntz algorithm (`sympy/series/gruntz.py`): limits at infinity
//! through the most rapidly varying subexpressions.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::text::Excerpt;

use super::auxiliary::{Auxiliary, auxiliary, inner_variable};
use super::*;
use crate::per_node::PerNode;
use std::rc::Rc;

/// Heads whose value at an infinite argument `g` has an expansion in the
/// comparability class of `g` (powers and logs of `g`, possibly times a
/// bounded oscillation), so that gruntz may take `mrv(f(g)) = mrv(g)`.
/// Exponentially growing or decaying heads are not here: either `tractable`
/// rewrites them first (`exp`, `gamma`, `erf`, `Ei`, `Shi`, `sinh`, ...) or
/// gruntz declines.
fn mrv_tame_at_infinity(e: &Expr, x: &Expr) -> bool {
    let Node::Func(f, args) = e.node() else {
        return false;
    };
    // lowergamma(s, z) with x-free z has an asymptotic series in s
    // (`sf_aseries`), which the series step after the rewrite uses.
    if *f == Func::Lowergamma && args.len() == 2 && !has(&args[1], x) {
        return true;
    }
    matches!(
        f,
        Func::Sin
            | Func::Cos
            | Func::Tan
            | Func::Cot
            | Func::Sec
            | Func::Csc
            | Func::Sinc
            | Func::Asin
            | Func::Acos
            | Func::Atan
            | Func::Atan2
            | Func::Acot
            | Func::Asec
            | Func::Acsc
            | Func::Asinh
            | Func::Acosh
            | Func::Atanh
            | Func::Acoth
            | Func::Asech
            | Func::Acsch
            | Func::Abs
            | Func::Sign
            | Func::Re
            | Func::Im
            | Func::Conjugate
            | Func::Arg
            | Func::Floor
            | Func::Ceiling
            | Func::Frac
            | Func::Heaviside
            | Func::DiracDelta
            | Func::Piecewise
            | Func::LambertW
            | Func::LogGamma
            | Func::Digamma
            | Func::Trigamma
            | Func::Polygamma
            | Func::Besselj
            | Func::Bessely
            | Func::Jn
            | Func::Yn
            | Func::Hankel1
            | Func::Hankel2
            | Func::Hn1
            | Func::Hn2
            | Func::BesseliTractable
            | Func::BesselkTractable
            | Func::Erfs
            | Func::Eis
            | Func::Si
            | Func::Ci
            | Func::Fresnels
            | Func::Fresnelc
    )
}

/// `SubsSet`: expressions and the dummies standing for them (a dict in
/// insertion order), and the rewrites of those dummies.
#[derive(Clone, Default, Debug)]
pub(crate) struct SubsSet {
    items: Vec<(Expr, Expr)>,
    rewrites: Vec<(Expr, Expr)>,
    /// The dummies that [`Self::index`] created.
    held: Vec<Rc<Auxiliary>>,
}

impl SubsSet {
    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn contains(&self, e: &Expr) -> bool {
        self.items.iter().any(|(k, _)| k == e)
    }

    fn get(&self, e: &Expr) -> Option<&Expr> {
        self.items.iter().find(|(k, _)| k == e).map(|(_, v)| v)
    }

    /// `self[key]`: the dummy for `key`, created if missing.
    fn index(&mut self, c: &Context, key: &Expr) -> Expr {
        if let Some(v) = self.get(key) {
            return v.clone();
        }
        let d = auxiliary(c, None, &[], &[key]);
        let var = d.clone();
        self.items.push((key.clone(), var.clone()));
        self.held.push(Rc::new(d));
        var
    }

    fn set(&mut self, key: Expr, var: Expr) {
        match self.items.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = var,
            None => self.items.push((key, var)),
        }
    }

    fn set_rewrite(&mut self, var: Expr, e: Expr) {
        match self.rewrites.iter_mut().find(|(k, _)| *k == var) {
            Some(slot) => slot.1 = e,
            None => self.rewrites.push((var, e)),
        }
    }

    fn rewrite_of(&self, var: &Expr) -> Option<&Expr> {
        self.rewrites.iter().find(|(k, _)| k == var).map(|(_, v)| v)
    }

    /// `do_subs(e)`: the dummies replaced by their expressions.
    fn do_subs(&self, c: &Context, e: &Expr) -> Result<Expr> {
        let mut e = e.clone();
        for (expr, var) in &self.items {
            e = c.series_xreplace1(&e, var, expr)?;
        }
        Ok(e)
    }

    fn meets(&self, o: &SubsSet) -> bool {
        self.items.iter().any(|(k, _)| o.contains(k))
    }

    /// `union(s2, exps)`.
    fn union(
        &self,
        c: &Context,
        s2: &SubsSet,
        exps: Option<Expr>,
    ) -> Result<(SubsSet, Option<Expr>)> {
        let mut res = self.clone();
        for d in &s2.held {
            if !res.held.iter().any(|h| Rc::ptr_eq(h, d)) {
                res.held.push(d.clone());
            }
        }
        let mut tr: Vec<(Expr, Expr)> = vec![];
        let mut exps = exps;
        for (expr, var) in &s2.items {
            if self.contains(expr) {
                let r = res.get(expr).cloned().expect("present");
                if let Some(ex) = &exps
                    && truthy(ex)
                {
                    exps = Some(c.series_xreplace1(ex, var, &r)?);
                }
                tr.push((var.clone(), r));
            } else {
                res.set(expr.clone(), var.clone());
            }
        }
        let map: crate::hash::ExprMap<Expr> = tr.into_iter().collect();
        for (var, rewr) in &s2.rewrites {
            let r = c.xreplace_one(rewr, &map);
            res.set_rewrite(var.clone(), r);
        }
        Ok((res, exps))
    }
}

/// The most rapidly varying sets of subexpressions, and those rewritten.
type Sets = PerNode<(SubsSet, Expr)>;

/// `isinstance(e, exp)`.
fn is_exp(e: &Expr) -> bool {
    is_func(e, Func::Exp)
}

/// `e.exp` of an `exp`.
fn exp_arg(e: &Expr) -> &Expr {
    &e.args()[0]
}

/// The parts of a `SubsSet`: its `(expression, dummy)` items and the
/// `(dummy, rewrite)` pairs.
pub use crate::build::asymptotic::SubsSetParts;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticGruntzContext {
    /// `gruntz(e, z, z0, dir)`.
    fn asymptotic_gruntz(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr>;
    /// `e.rewrite('tractable', deep=True, limitvar=x)`, for the special
    /// functions.
    fn asymptotic_gruntz_tractable(&self, e: &Expr, limitvar: &Expr) -> Result<Expr>;
    /// `mrv(e, x)` of `sympy/series/gruntz.py`.
    fn asymptotic_gruntz_mrv(&self, e: &Expr, x: &Expr) -> Result<(SubsSetParts, Expr)>;
    /// `rewrite(e, Omega, x, wsym)` of `sympy/series/gruntz.py`.
    fn asymptotic_gruntz_rewrite(
        &self,
        e: &Expr,
        omega: SubsSetParts,
        x: &Expr,
        w: &Expr,
    ) -> Result<(Expr, Expr)>;
    /// `mrv_leadterm(e, x)` of `sympy/series/gruntz.py`.
    fn asymptotic_gruntz_mrv_leadterm(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)>;
    /// `sign(e, x)` of `sympy/series/gruntz.py`.
    fn asymptotic_gruntz_sign(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `compare(a, b, x)` of `sympy/series/gruntz.py`: `"<"`, `">"` or
    /// `"="`.
    fn asymptotic_gruntz_compare(&self, a: &Expr, b: &Expr, x: &Expr) -> Result<&'static str>;
    /// `limitinf(e, x)` of `sympy/series/gruntz.py`.
    fn asymptotic_gruntz_limitinf(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `e.asymptotic_aseries(x, n, bound, hir)`: the asymptotic series at `oo`, in
    /// the most rapidly varying subexpressions.
    fn asymptotic_aseries(&self, e: &Expr, x: &Expr, n: i64, bound: i64, hir: bool)
    -> Result<Expr>;
}

impl AsymptoticGruntzContext for crate::Context {
    fn asymptotic_gruntz(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        if !is_symbol(z) {
            return Err(not_impl("Second argument must be a Symbol"));
        }
        // PR #30569: rewrite only Min/Max here, not every function with an
        // Abs rule. Their exact Abs identities expose the relevant branch.
        let rewritten = if has_func(e, Func::Min) || has_func(e, Func::Max) {
            self.replace_walk(e, false, &mut |node| {
                if matches!(node.node(), Node::Func(Func::Min | Func::Max, _)) {
                    self.rewrite_node(node, &sympy_args(node), crate::rewrite::Target::Abs)
                } else {
                    Ok(None)
                }
            })?
        } else {
            e.clone()
        };
        let e = &rewritten;
        if *z0 != self.oo()
            && let Some(free) = super::limits::variable_to_infinity(self, z)?
        {
            let e = self.subs1(e, z, &free)?;
            return self.asymptotic_gruntz(&e, &free, z0, dir);
        }
        let i_oo = self.mul_(vec![self.imaginary_unit(), self.oo()]);
        let i_noo = self.mul_(vec![self.imaginary_unit(), self.neg_oo()]);
        let e0 = if *z0 == self.oo() || *z0 == i_oo {
            e.clone()
        } else if *z0 == self.neg_oo() || *z0 == i_noo {
            self.subs1(e, z, &self.neg_(z))?
        } else if dir == "-" {
            self.subs1(e, z, &self.sub_r(z0, &self.div_r(&self.one(), z)?)?)?
        } else if dir == "+" {
            self.subs1(
                e,
                z,
                &self.add_r(vec![z0.clone(), self.div_r(&self.one(), z)?])?,
            )?
        } else {
            return Err(not_impl("dir must be '+' or '-'"));
        };
        let r = self.limitinf(&e0, z)?;
        // r.rewrite('intractable', deep=True): loggamma(z) -> log(gamma(z)),
        // _besseli(nu, z) -> exp(-z)*besseli(nu, z), ...
        self.rewrite(&r, crate::rewrite::Target::Intractable)
    }
    fn asymptotic_gruntz_tractable(&self, e: &Expr, limitvar: &Expr) -> Result<Expr> {
        self.tractable(e, limitvar)
    }
    fn asymptotic_gruntz_mrv(&self, e: &Expr, x: &Expr) -> Result<(SubsSetParts, Expr)> {
        let (s, ex) = self.mrv(e, x)?;
        s.held.iter().for_each(|d| d.retire());
        Ok(((s.items, s.rewrites), ex))
    }
    fn asymptotic_gruntz_rewrite(
        &self,
        e: &Expr,
        omega: SubsSetParts,
        x: &Expr,
        w: &Expr,
    ) -> Result<(Expr, Expr)> {
        let s = SubsSet {
            items: omega.0,
            rewrites: omega.1,
            held: vec![],
        };
        self.gz_rewrite(e, &s, x, w)
    }
    fn asymptotic_gruntz_mrv_leadterm(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        self.mrv_leadterm(e, x)
    }
    fn asymptotic_gruntz_sign(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        self.gz_sign(e, x)
    }
    fn asymptotic_gruntz_compare(&self, a: &Expr, b: &Expr, x: &Expr) -> Result<&'static str> {
        Ok(match self.gz_compare(a, b, x)? {
            std::cmp::Ordering::Less => "<",
            std::cmp::Ordering::Greater => ">",
            std::cmp::Ordering::Equal => "=",
        })
    }
    fn asymptotic_gruntz_limitinf(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        self.limitinf(e, x)
    }
    fn asymptotic_aseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: i64,
        bound: i64,
        hir: bool,
    ) -> Result<Expr> {
        if positive(x).is_none() && negative(x).is_none() {
            let xpos = self.new_dummy(Some("x"), &[(crate::assume::Fact::Positive, true)]);
            let s = self.asymptotic_aseries(&self.subs1(e, x, &xpos)?, &xpos, n, bound, hir)?;
            return self.subs1(&s, &xpos, x);
        }
        let (om, exps) = match self.mrv(e, x) {
            Ok(r) => {
                r.0.held.iter().for_each(|d| d.retire());
                r
            }
            Err(Error::Pole(_)) => return Ok(e.clone()),
            Err(err) => return Err(err),
        };
        if om.contains(x) {
            let ex = self.exp_(x)?;
            let s = self.asymptotic_aseries(&self.subs1(e, x, &ex)?, x, n, bound, hir)?;
            let s = self.subs1(&s, x, &self.log_(x)?)?;
            if self.get_o(&s).is_some() {
                let o = self.asymptotic_order(
                    &self.div_r(&self.one(), &self.pow_r(x, &self.int_(n))?)?,
                    Some(&[(x.clone(), self.oo())]),
                )?;
                return self.add_r(vec![s, o]);
            }
            return Ok(s);
        }
        let k = self.new_dummy(Some("k"), &[(crate::assume::Fact::Positive, true)]);
        let (mut func, mut logw) = self.gz_rewrite(&exps, &om, x, &k)?;
        if om.contains(e) {
            if bound <= 0 {
                return Ok(e.clone());
            }
            let ea = exp_arg(e).clone();
            let s = self.asymptotic_aseries(&ea, x, n, bound, false)?;
            let s = if s.args().is_empty() {
                s
            } else {
                let parts: Vec<Expr> = sympy_args(&s).iter().map(|t| self.remove_o(t)).collect();
                self.rebuild_r(&s, parts)?
            };
            let inv = self.div_r(&self.one(), x)?;
            let res = match self
                .subs1(&s, x, &inv)
                .and_then(|t| self.asymptotic_lt0(&t, x))
                .and_then(|t| self.subs1(&t, x, &inv))
                .and_then(|t| self.exp_(&t))
            {
                Ok(r) => r,
                Err(Error::Pole(_)) => e.clone(),
                Err(err) => return Err(err),
            };
            let res_arg = res.args().first().cloned().unwrap_or_else(|| self.zero());
            func = self.div_r(&self.exp_(&self.sub_r(&ea, &res_arg)?)?, &k)?;
            logw = self.log_(&self.div_r(&self.one(), &res)?)?;
        }
        let s =
            self.asymptotic_series(&func, Some(&k), &self.zero(), n, "+", None, &self.zero())?;
        let s = self.expand_mul_(&s);
        if hir {
            return self.subs1(&s, &k, &self.exp_(&logw)?);
        }
        let o = self.get_o(&s);
        let mut terms = self.make_add_args(&self.remove_o(&s));
        let mut keyed = vec![];
        for t in terms.drain(..) {
            let ex = self.asymptotic_as_coeff_exponent(&t, &k)?.1;
            let key = match ex.as_number() {
                Some(nm) => nm.truncated()?.to_i64().unwrap_or(0),
                None => return Err(type_err("int() of a symbolic exponent")),
            };
            keyed.push((key, t));
        }
        keyed.sort_by_key(|(k, _)| *k);
        let mut s = self.zero();
        let mut has_ord = false;
        for (_, t) in keyed {
            let (coeff, expo) = self.asymptotic_as_coeff_exponent(&t, &k)?;
            if has(&coeff, x) {
                let snew = self.asymptotic_aseries(&coeff, x, n, bound - 1, false)?;
                let so = self.get_o(&snew).is_some();
                if has_ord && so {
                    break;
                } else if so {
                    has_ord = true;
                }
                s = self.add_r(vec![s, self.mul_r(vec![snew, self.pow_r(&k, &expo)?])?])?;
            } else {
                s = self.add_r(vec![s, t])?;
            }
        }
        let ew = self.exp_(&logw)?;
        match o {
            Some(o) if !has_ord => self.subs1(&self.add_r(vec![s, o])?, &k, &ew),
            _ => self.subs1(&s, &k, &ew),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait AsymptoticGruntzContextInternal {
    /// `compare(a, b, x)`: `<`, `>` or `=` as `a` grows slower than, faster
    /// than or comparably to `b`.
    fn gz_compare(&self, a: &Expr, b: &Expr, x: &Expr) -> Result<std::cmp::Ordering>;
    /// A `PoleError` if `e` applies a function whose growth `mrv` cannot
    /// tell. Taking `mrv(f(g)) = mrv(g)` is only sound when `f(g)` has an
    /// expansion in `g`'s comparability class. At an infinite argument that
    /// holds for `mrv_tame_at_infinity`; `Shi(x)`, `airybi(x)`,
    /// `polylog(2, -exp(x))` and `hyper(..., x)` do not have one, and the
    /// heads with a known expansion were already rewritten by `tractable`.
    ///
    /// On this error `limit` tries the value of the function at the limits
    /// of its arguments, and otherwise returns the Limit unevaluated.
    /// `aseries` needs no such check: it asks each function for its
    /// expansion, which raises when there is none.
    fn decline_unknown_growth(&self, e: &Expr, x: &Expr) -> Result<()>;
    /// `mrv(e, x)`: the most rapidly varying subexpressions of `e`, and
    /// `e` with them replaced by their dummies.
    fn mrv(&self, e: &Expr, x: &Expr) -> Result<(SubsSet, Expr)>;
    /// [`Self::mrv`] with the sets of the subexpressions done so far.
    fn mrv_in(&self, e: &Expr, x: &Expr, known: &mut Sets) -> Result<(SubsSet, Expr)>;
    fn mrv_uncached(&self, e: &Expr, x: &Expr, known: &mut Sets) -> Result<(SubsSet, Expr)>;
    /// `mrv_max3(f, expsf, g, expsg, union, expsboth, x)`.
    #[allow(clippy::too_many_arguments)]
    fn mrv_max3(
        &self,
        f: SubsSet,
        expsf: Expr,
        g: SubsSet,
        expsg: Expr,
        union: SubsSet,
        expsboth: Expr,
        x: &Expr,
    ) -> Result<(SubsSet, Expr)>;
    /// `mrv_max1(f, g, exps, x)`.
    fn mrv_max1(&self, f: SubsSet, g: SubsSet, exps: Expr, x: &Expr) -> Result<(SubsSet, Expr)>;
    /// `sign(e, x)` of the Gruntz algorithm: the sign of `e` for large
    /// `x` (an expression: 1, -1, 0 or `sign(...)`).
    fn gz_sign(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    fn gz_sign_uncached(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `limitinf(e, x)`: the limit of `e` as `x` goes to `oo`.
    fn limitinf(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    fn limitinf_uncached(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `e.rewrite('tractable', deep=True, limitvar=x)`.
    fn tractable(&self, e: &Expr, limitvar: &Expr) -> Result<Expr>;
    /// [`Self::tractable`] with the subexpressions done so far.
    fn tractable_in(&self, e: &Expr, limitvar: &Expr, known: &mut PerNode<Expr>) -> Result<Expr>;
    /// `e` itself, whose arguments became `new`.
    fn tractable_node(&self, e: &Expr, new: Vec<Expr>, limitvar: &Expr) -> Result<Expr>;
    /// `mrv_leadterm(e, x)`: the leading term `c0*w**e0` of `e` in the
    /// most rapidly varying subexpression `w`, as `(c0, e0)`.
    fn mrv_leadterm(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)>;
    fn mrv_leadterm_uncached(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)>;
    /// Powers `b**e` with an exponent free of `x` and `w` but not a number,
    /// as `exp(e*log(b))`, when `f` also has a power whose exponent varies.
    /// The series of `B(w)**E(w)` gives its value at the point as
    /// `exp(E(0)*log(B(0)))`, that of `B(w)**e` gives `B(0)**e`, and SymPy
    /// never matches the two, so a vanishing constant term survives as a
    /// leading coefficient (`limit((x**a - a**x)/(x**x - a**a), x, a)` gave
    /// -1). Both forms are `exp(e*log(b))` by definition. Returns the map
    /// from `exp(e*log(B(0)))` back to `B(0)**e` for the coefficient.
    fn gz_constant_pows_as_exp(
        &self,
        f: &Expr,
        x: &Expr,
        w: &Expr,
    ) -> Result<(Expr, crate::hash::ExprMap<Expr>)>;
    /// `log(w)` inside exponentials (and that part of `log(1 + 1/w)`)
    /// replaced by its value `logw`, and the exponents expanded. `x**(1 + 1/x)` becomes
    /// `exp(-(1 + w)*log(w) - x)/w` with `logw = -x`; the exponent is
    /// `w*x`, but its leading term looked infinite before its terms met.
    fn gz_exact_log(&self, f: &Expr, w: &Expr, logw: &Expr) -> Result<Expr>;
    /// `rewrite(e, Omega, x, wsym)`: `e` in terms of `wsym`, standing for
    /// the most rapidly varying subexpression, and `log(wsym)`.
    fn gz_rewrite(&self, e: &Expr, omega: &SubsSet, x: &Expr, wsym: &Expr) -> Result<(Expr, Expr)>;
}

impl AsymptoticGruntzContextInternal for crate::Context {
    fn gz_compare(&self, a: &Expr, b: &Expr, x: &Expr) -> Result<std::cmp::Ordering> {
        let la = if is_exp(a) {
            exp_arg(a).clone()
        } else {
            self.log_(a)?
        };
        let lb = if is_exp(b) {
            exp_arg(b).clone()
        } else {
            self.log_(b)?
        };
        let c = self.limitinf(&self.div_r(&la, &lb)?, x)?;
        Ok(if c == self.zero() {
            std::cmp::Ordering::Less
        } else if infinite(&c) == Some(true) {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        })
    }
    fn decline_unknown_growth(&self, e: &Expr, x: &Expr) -> Result<()> {
        for node in crate::traverse::post_order(std::slice::from_ref(e)) {
            // `mrv` rewrites Min and Max, and reads log and exp itself.
            let known = match node.node() {
                Node::Func(Func::Log | Func::Exp | Func::Min | Func::Max, _) => true,
                Node::Func(..) => mrv_tame_at_infinity(&node, x),
                Node::Apply(head, _) => head.is_undefined(),
                _ => true,
            };
            if known {
                continue;
            }
            for a in sympy_args(&node) {
                if !has(&a, x) {
                    continue;
                }
                let Ok(li) = self.limitinf(&a, x) else {
                    return Err(pole(format!(
                        "MRV set of '{}': cannot decide the limit of its argument",
                        Excerpt(&node)
                    )));
                };
                if self
                    .make_mul_args(&li)
                    .iter()
                    .any(|t| infinite(t) == Some(true))
                {
                    return Err(pole(format!(
                        "MRV set of '{}': no asymptotic expansion at an infinite argument",
                        Excerpt(&node)
                    )));
                }
            }
        }
        Ok(())
    }
    fn mrv(&self, e: &Expr, x: &Expr) -> Result<(SubsSet, Expr)> {
        self.mrv_in(e, x, &mut Sets::default())
    }
    fn mrv_in(&self, e: &Expr, x: &Expr, known: &mut Sets) -> Result<(SubsSet, Expr)> {
        if e.args().is_empty() {
            return super::with_stack(|| self.mrv_uncached(e, x, known));
        }
        if let Some(found) = known.get(e) {
            return Ok(found);
        }
        let found = super::with_stack(|| self.mrv_uncached(e, x, known))?;
        known.keep(e, &found);
        Ok(found)
    }
    fn mrv_uncached(&self, e: &Expr, x: &Expr, known: &mut Sets) -> Result<(SubsSet, Expr)> {
        let _depth = super::enter()?;
        let e = self.powsimp_e(e);
        if !has(&e, x) {
            return Ok((SubsSet::default(), e));
        }
        if e == *x {
            let mut s = SubsSet::default();
            let v = s.index(self, x);
            return Ok((s, v));
        }
        match e.node() {
            Node::Mul(_) | Node::Add(_) => {
                let add = is_add(&e);
                let (i, d) = self.as_independent(&e, std::slice::from_ref(x), None);
                let same_func = if add { is_add(&d) } else { is_mul(&d) };
                let mk = |args: Vec<Expr>| {
                    if add {
                        self.add_r(args)
                    } else {
                        self.mul_r(args)
                    }
                };
                if !same_func {
                    let (s, expr) = self.mrv_in(&d, x, known)?;
                    return Ok((s, mk(vec![i, expr])?));
                }
                let dargs = sympy_args(&d);
                let a = dargs[0].clone();
                let b = if add {
                    self.raw_add(dargs[1..].to_vec())
                } else if dargs.len() == 2 {
                    dargs[1].clone()
                } else {
                    self.raw_mul(dargs[1..].to_vec())
                };
                let (s1, e1) = self.mrv_in(&a, x, known)?;
                let (s2, e2) = self.mrv_in(&b, x, known)?;
                let exps = mk(vec![i, e1, e2])?;
                self.mrv_max1(s1, s2, exps, x)
            }
            Node::Pow([b0, _]) if !is_special(b0, Special::E) => {
                let mut e1 = self.one();
                let mut cur = e.clone();
                let mut b1 = cur.clone();
                while let Node::Pow([b, ex]) = cur.node() {
                    b1 = b.clone();
                    e1 = self.mul_r(vec![e1, ex.clone()])?;
                    cur = b.clone();
                }
                if b1.is_one() {
                    return Ok((SubsSet::default(), b1));
                }
                if has(&e1, x) {
                    let r = self.exp_(&self.mul_r(vec![e1, self.log_(&b1)?])?)?;
                    return self.mrv_in(&r, x, known);
                }
                let (s, expr) = self.mrv_in(&b1, x, known)?;
                Ok((s, self.pow_r(&expr, &e1)?))
            }
            Node::Func(Func::Log, a) => {
                let (s, expr) = self.mrv_in(&a[0], x, known)?;
                Ok((s, self.log_(&expr)?))
            }
            Node::Func(Func::Exp, _) | Node::Pow(_) => {
                let ea = self.as_base_exp_strict(&e).1;
                if is_func(&ea, Func::Log) {
                    return self.mrv_in(&ea.args()[0], x, known);
                }
                let li = self.limitinf(&ea, x)?;
                if self
                    .make_mul_args(&li)
                    .iter()
                    .any(|t| infinite(t) == Some(true))
                {
                    let mut s1 = SubsSet::default();
                    let e1 = s1.index(self, &e);
                    let (s2, e2) = self.mrv_in(&ea, x, known)?;
                    let mut su = s1.union(self, &s2, None)?.0;
                    su.set_rewrite(e1.clone(), self.exp_(&e2)?);
                    let ee2 = self.exp_(&e2)?;
                    return self.mrv_max3(s1, e1.clone(), s2, ee2, su, e1, x);
                }
                let (s, expr) = self.mrv_in(&ea, x, known)?;
                Ok((s, self.exp_(&expr)?))
            }
            Node::Apply(h, _) if h.is_undefined() => Err(value_err(
                "MRV set computation for UndefinedFunction is not allowed",
            )),
            Node::Func(Func::Min | Func::Max, _) => {
                self.mrv_in(&self.rewrite(&e, crate::rewrite::Target::Abs)?, x, known)
            }
            Node::Func(..) | Node::Apply(..) => {
                let mut l = vec![];
                for a in sympy_args(&e) {
                    l.push(self.mrv_in(&a, x, known)?);
                }
                let l2: Vec<&SubsSet> =
                    l.iter().map(|(s, _)| s).filter(|s| !s.is_empty()).collect();
                if l2.len() != 1 {
                    return Err(not_impl(
                        "MRV set computation for functions in several variables not implemented.",
                    ));
                }
                let s = l2[0].clone();
                let ss = SubsSet::default();
                let args = l
                    .iter()
                    .map(|(_, a)| ss.do_subs(self, a))
                    .collect::<Result<Vec<_>>>()?;
                Ok((s, self.rebuild_r(&e, args)?))
            }
            Node::Compound(Compound::Derivative, _) => Err(not_impl(
                "MRV set computation for derivatives not implemented yet.",
            )),
            _ => Err(not_impl(format!(
                "Don't know how to calculate the mrv of '{}'",
                Excerpt(&e)
            ))),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn mrv_max3(
        &self,
        f: SubsSet,
        expsf: Expr,
        g: SubsSet,
        expsg: Expr,
        union: SubsSet,
        expsboth: Expr,
        x: &Expr,
    ) -> Result<(SubsSet, Expr)> {
        if f.is_empty() {
            return Ok((g, expsg));
        }
        if g.is_empty() {
            return Ok((f, expsf));
        }
        if f.meets(&g) {
            return Ok((union, expsboth));
        }
        let c = self.gz_compare(&f.items[0].0, &g.items[0].0, x)?;
        Ok(match c {
            std::cmp::Ordering::Greater => (f, expsf),
            std::cmp::Ordering::Less => (g, expsg),
            std::cmp::Ordering::Equal => (union, expsboth),
        })
    }
    fn mrv_max1(&self, f: SubsSet, g: SubsSet, exps: Expr, x: &Expr) -> Result<(SubsSet, Expr)> {
        let (u, b) = f.union(self, &g, Some(exps.clone()))?;
        let gs = g.do_subs(self, &exps)?;
        let fs = f.do_subs(self, &exps)?;
        self.mrv_max3(f, gs, g, fs, u, b.expect("exps"), x)
    }
    fn gz_sign(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        let key = (6, vec![Some(e.clone()), Some(x.clone())]);
        match super::cache::memo(key, || {
            Ok(super::cache::Val::Expr(self.gz_sign_uncached(e, x)?))
        })? {
            super::cache::Val::Expr(r) => Ok(r),
            _ => unreachable!(),
        }
    }
    fn gz_sign_uncached(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        if positive(e) == Some(true) {
            return Ok(self.one());
        }
        if negative(e) == Some(true) {
            return Ok(self.int(-1));
        }
        if zero(e) == Some(true) {
            return Ok(self.zero());
        }
        if !has(e, x) {
            if let Some(sign) = parameter_signs::sign_of(self, e) {
                return Ok(self.int(sign));
            }
            // A number that is 0 without being written so, such as
            // `1 - log(sqrt(2)**(2/log(2)))`.
            if crate::assume::is_number(e)
                && !has_func(e, Func::ExpPolar)
                && self.vanishes(e)? == Some(true)
            {
                return Ok(self.zero());
            }
            let e = self.logcombine(e, false);
            return self.func_r(Func::Sign, vec![e]);
        }
        if e == x {
            return Ok(self.one());
        }
        match e.node() {
            Node::Mul(_) => {
                let args = sympy_args(e);
                let (a, b) = if args.len() == 2 {
                    (args[0].clone(), args[1].clone())
                } else {
                    (args[0].clone(), self.raw_mul(args[1..].to_vec()))
                };
                let sa = self.gz_sign(&a, x)?;
                if !truthy(&sa) {
                    return Ok(self.zero());
                }
                return self.mul_r(vec![sa, self.gz_sign(&b, x)?]);
            }
            Node::Func(Func::Exp, _) => return Ok(self.one()),
            Node::Pow([b, ex]) => {
                if is_special(b, Special::E) {
                    return Ok(self.one());
                }
                let s = self.gz_sign(b, x)?;
                if s.is_one() {
                    return Ok(self.one());
                }
                if is_integer_lit(ex) {
                    return self.pow_r(&s, ex);
                }
            }
            Node::Func(Func::Log, a) if positive(&a[0]) == Some(true) => {
                return self.gz_sign(&self.sub_r(&a[0], &self.one())?, x);
            }
            _ => {}
        }
        let (c0, _) = self.mrv_leadterm(e, x)?;
        self.gz_sign(&c0, x)
    }
    fn limitinf(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        let key = (4, vec![Some(e.clone()), Some(x.clone())]);
        match super::cache::memo(key, || {
            super::with_stack(|| self.limitinf_uncached(e, x)).map(super::cache::Val::Expr)
        })? {
            super::cache::Val::Expr(r) => Ok(r),
            _ => unreachable!(),
        }
    }
    fn limitinf_uncached(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        bela_core::interrupt::check()?;
        let _depth = super::enter()?;
        let old = e.clone();
        if !has(e, x) {
            return Ok(e.clone());
        }
        let mut e = e.clone();
        let mut x = x.clone();
        if has_order(&e) {
            e = self.remove_o(&self.expand_r(&e)?);
        }
        if positive(&x) != Some(true) || facts(&x).integer() == Some(true) {
            let p = self.new_dummy(Some("p"), &[(crate::assume::Fact::Positive, true)]);
            e = self.subs1(&e, &x, &p)?;
            x = p;
        }
        e = self.tractable(&e, &x)?;
        e = self.powdenest(&e);
        let (c0, e0) = if crate::calculus::accumbounds::is_accum(&e) {
            let (lo, hi) = crate::calculus::accumbounds::bounds(&e);
            let lower = self.mrv_leadterm(lo, &x)?;
            if lower != self.mrv_leadterm(hi, &x)? {
                return Err(not_impl(""));
            }
            lower
        } else {
            self.mrv_leadterm(&e, &x)?
        };
        let sig = self.gz_sign(&e0, &x)?;
        if sig.is_one() {
            return Ok(self.zero());
        }
        if sig == self.int(-1) {
            let i = self.imaginary_unit();
            let a = self.wild("a", &[], vec![i.clone()], vec![])?;
            let pat = self.mul_r(vec![i, a])?;
            if self.pattern_match(&c0, &pat, false)?.is_some() {
                return self.mul_r(vec![c0, self.oo()]);
            }
            let s = if has(&c0, &x) {
                self.gz_sign(&c0, &x)?
            } else {
                match parameter_signs::sign_of_coefficient(self, &c0)? {
                    s if matches!(s.node(), Node::Func(Func::Sign, _)) => self.gz_sign(&c0, &x)?,
                    s => s,
                }
            };
            if s.is_zero() {
                return Err(value_err("Leading term should not be 0"));
            }
            return self.mul_r(vec![s, self.oo()]);
        }
        if sig.is_zero() {
            let c0 = if c0 == old { self.cancel_(&c0)? } else { c0 };
            return self.limitinf(&c0, &x);
        }
        if matches!(sig.node(), Node::Func(Func::Sign, a)
            if has_symbol(&a[0]) && facts(&a[0]).real() == Some(true))
        {
            return Err(parameter_signs::undecided_result(&sig));
        }
        Err(value_err(format!("{sig} could not be evaluated")))
    }
    fn tractable(&self, e: &Expr, limitvar: &Expr) -> Result<Expr> {
        self.tractable_in(e, limitvar, &mut PerNode::default())
    }
    fn tractable_in(&self, e: &Expr, limitvar: &Expr, known: &mut PerNode<Expr>) -> Result<Expr> {
        let args = sympy_args(e);
        if args.is_empty() {
            return Ok(e.clone());
        }
        if let Some(done) = known.get(e) {
            return Ok(done);
        }
        let dummies = crate::expr::dummy_count();
        let new = args
            .iter()
            .map(|a| self.tractable_in(a, limitvar, known))
            .collect::<Result<Vec<_>>>()?;
        let result = self.tractable_node(e, new, limitvar)?;
        known.keep_pure(e, &result, dummies);
        Ok(result)
    }
    fn tractable_node(&self, e: &Expr, new: Vec<Expr>, limitvar: &Expr) -> Result<Expr> {
        if let Some(r) = self.special_fn_tractable_limitvar(e, &new, limitvar)? {
            return Ok(r);
        }
        let lg = |a: Expr| -> Result<Expr> { self.exp_(&self.func_r(Func::LogGamma, vec![a])?) };
        // A gamma that grows itself needs its tractable form too.
        let g = |a: Expr| -> Result<Expr> {
            if has(&a, limitvar) && self.subs1(&a, limitvar, &self.oo())? == self.oo() {
                lg(a)
            } else {
                self.func_r(Func::Gamma, vec![a])
            }
        };
        match e.node() {
            Node::Func(Func::Gamma, _) => return lg(new[0].clone()),
            Node::Func(Func::Binomial, _) => {
                let (n, k) = (new[0].clone(), new[1].clone());
                let num = lg(self.add_r(vec![n.clone(), self.one()])?)?;
                let den = self.mul_r(vec![
                    lg(self.add_r(vec![k.clone(), self.one()])?)?,
                    lg(self.add_r(vec![self.sub_r(&n, &k)?, self.one()])?)?,
                ])?;
                return self.div_r(&num, &den);
            }
            Node::Func(f @ (Func::RisingFactorial | Func::FallingFactorial), _) => {
                let (xx, k) = (new[0].clone(), new[1].clone());
                let k_lim = self.subs1(&k, limitvar, &self.oo())?;
                let rf = *f == Func::RisingFactorial;
                if k_lim == self.oo() {
                    if !rf && nonnegative_integer_literal(&xx) {
                        return Err(not_impl(
                            "real-order falling factorial at positive infinity",
                        ));
                    }
                    return if rf {
                        self.div_r(&lg(self.add_r(vec![xx.clone(), k])?)?, &g(xx)?)
                    } else {
                        self.mul_r(vec![
                            self.pow_r(&self.int(-1), &k)?,
                            lg(self.sub_r(&k, &xx)?)?,
                            self.pow_r(&g(self.neg_(&xx))?, &self.int(-1))?,
                        ])
                    };
                }
                if k_lim == self.neg_oo() {
                    return if rf {
                        let t = self.add_r(vec![self.neg_(&k), self.neg_(&xx), self.one()])?;
                        self.mul_r(vec![
                            self.pow_r(&self.int(-1), &k)?,
                            g(self.sub_r(&self.one(), &xx)?)?,
                            self.pow_r(&lg(t)?, &self.int(-1))?,
                        ])
                    } else {
                        let t = self.add_r(vec![self.sub_r(&xx, &k)?, self.one()])?;
                        self.div_r(&g(self.add_r(vec![xx, self.one()])?)?, &lg(t)?)
                    };
                }
                // self.rewrite(gamma).rewrite('tractable', deep=True)
                let node = self.rebuild_r(e, new.clone())?;
                let gm = self.rewrite(&node, crate::rewrite::Target::Gamma { piecewise: true })?;
                return self.rewrite(&gm, crate::rewrite::Target::Tractable);
            }
            _ => {}
        }
        // Basic._rewrite invokes the original node's hook with rewritten
        // arguments before reconstruction. Rebuilding first can turn an odd
        // function into a negated product, losing its tractable rewrite.
        if let Some(r) = self.rewrite_node(e, &new, crate::rewrite::Target::Tractable)? {
            return Ok(r);
        }
        if new != sympy_args(e) {
            self.rebuild_r(e, new)
        } else {
            Ok(e.clone())
        }
    }
    fn mrv_leadterm(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        let key = (5, vec![Some(e.clone()), Some(x.clone())]);
        match super::cache::memo(key, || {
            let (a, b) = self.mrv_leadterm_uncached(e, x)?;
            Ok(super::cache::Val::Pair(a, b))
        })? {
            super::cache::Val::Pair(a, b) => Ok((a, b)),
            _ => unreachable!(),
        }
    }
    fn mrv_leadterm_uncached(&self, e: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        if !has(e, x) {
            return Ok((e.clone(), self.zero()));
        }
        self.decline_unknown_growth(e, x)?;
        let (mut omega, mut exps) = self.mrv(e, x)?;
        if omega.is_empty() {
            return Ok((exps, self.zero()));
        }
        if omega.contains(x) {
            let ex = self.exp_(x)?;
            let mut up = SubsSet {
                held: omega.held.clone(),
                ..SubsSet::default()
            };
            for (expr, var) in &omega.items {
                up.set(self.series_xreplace1(expr, x, &ex)?, var.clone());
            }
            for (var, expr) in &omega.rewrites {
                up.set_rewrite(var.clone(), self.series_xreplace1(expr, x, &ex)?);
            }
            omega = up;
            exps = self.series_xreplace1(&exps, x, &ex)?;
        }
        let positive = [(crate::assume::Fact::Positive, true)];
        let used = [&exps].into_iter().chain(omega.items.iter().map(|i| &i.0));
        let used: Vec<&Expr> = used.chain([e, x]).collect();
        let w = inner_variable(self, Some("w"), &positive, &used);
        let (f, logw) = self.gz_rewrite(&exps, &omega, x, &w)?;
        let rewritten = |d: &Rc<Auxiliary>| !has(&f, d) && !has(&logw, d);
        if omega.held.iter().all(rewritten) {
            omega.held.clear();
        }
        let f = self.replace_walk(&f, false, &mut |p: &Expr| {
            if let Node::Pow([b, ex]) = p.node()
                && has(p, x)
            {
                return Ok(Some(
                    self.exp_(&self.mul_r(vec![self.log_(b)?, ex.clone()])?)?,
                ));
            }
            Ok(None)
        })?;
        let f = self.gz_exact_log(&f, &w, &logw)?;
        let (f, back) = self.gz_constant_pows_as_exp(&f, x, &w)?;
        let _growing = branch_side::growing(x);
        let lt = match self.asymptotic_leadterm(&f, &w, Some(&logw), &self.one()) {
            Ok(lt) => lt,
            Err(err) if parameter_signs::is_undecided(&err) => return Err(err),
            Err(err) if matches!(exc(&err), Exc::NotImpl | Exc::Pole | Exc::Value) => {
                let n0 = self.one();
                let mut series = self.asymptotic_order(&self.one(), None)?;
                let mut incr = self.one();
                if super::order_at_zero::has_nonzero_value(self, &f, &w)
                    && let Some(linear) = super::order_at_zero::has_linear_term(self, &f, &w)?
                {
                    // The value at 0 is all that counts here. The next
                    // coefficient has a term for each path to `w` once it is
                    // expanded: `w` alone stands for it.
                    let value =
                        self.asymptotic_eval_nseries(&f, &w, &n0, Some(&logw), &self.one())?;
                    if !is_order(&value) {
                        series = self.remove_o(&value);
                        if linear {
                            series = self.add_r(vec![series, w.clone()])?;
                        }
                    }
                }
                while is_order(&series) {
                    bela_core::interrupt::check()?;
                    // An expansion can fail to get past its Order term.
                    if self.is_lt(&self.int(64), &incr) == Some(true) {
                        return Err(not_impl("no leading term found by the series"));
                    }
                    let n = self.add_r(vec![n0.clone(), incr.clone()])?;
                    // PR #28562: the inherited Expr method requires cdir.
                    series = self.asymptotic_eval_nseries(&f, &w, &n, Some(&logw), &self.one())?;
                    incr = self.mul_r(vec![incr, self.int(2)])?;
                }
                let series = self.remove_o(&self.expand_r(&series)?);
                match self.asymptotic_leadterm(&series, &w, Some(&logw), &self.one()) {
                    Ok(lt) => lt,
                    Err(err) if parameter_signs::is_undecided(&err) => return Err(err),
                    Err(err) if matches!(exc(&err), Exc::NotImpl | Exc::Pole | Exc::Value) => {
                        let mut lt = self.asymptotic_as_coeff_exponent(&f, &w)?;
                        if has(&lt.0, &w) {
                            let (fb, fe) = self.as_base_exp(&f);
                            let base = self.asymptotic_as_coeff_exponent(&fb, &w)?;
                            lt = (self.pow_r(&base.0, &fe)?, self.mul_r(vec![base.1, fe])?);
                        }
                        lt
                    }
                    Err(err) => return Err(err),
                }
            }
            Err(err) => return Err(err),
        };
        let c = self.subs1(&lt.0, &self.log_(&w)?, &logw)?;
        let c = if back.is_empty() {
            c
        } else {
            self.xreplace_one(&c, &back)
        };
        for d in omega.held.iter().filter(|d| has(&c, d) || has(&lt.1, d)) {
            d.retire();
        }
        if has(&c, &w) || has(&lt.1, &w) {
            let left = self.new_dummy(Some("w"), &positive);
            return Ok((self.subs1(&c, &w, &left)?, self.subs1(&lt.1, &w, &left)?));
        }
        Ok((c, lt.1))
    }
    fn gz_constant_pows_as_exp(
        &self,
        f: &Expr,
        x: &Expr,
        w: &Expr,
    ) -> Result<(Expr, crate::hash::ExprMap<Expr>)> {
        let mut back = crate::hash::ExprMap::default();
        let varying = |p: &Expr| has(p, x) || has(p, w);
        let any_varying_exponent =
            crate::traverse::any_post_order(std::slice::from_ref(f), |p| match p.node() {
                Node::Pow([_, ex]) => varying(ex),
                _ => is_exp(p) && varying(p) && has_func(p, Func::Log),
            });
        if !any_varying_exponent {
            return Ok((f.clone(), back));
        }
        let g = self.replace_walk(f, false, &mut |p: &Expr| {
            let Node::Pow([b, ex]) = p.node() else {
                return Ok(None);
            };
            if varying(ex) || self.free_symbols_sorted(ex).is_empty() {
                return Ok(None);
            }
            let r = self.exp_(&self.mul_r(vec![ex.clone(), self.log_(b)?])?)?;
            if !is_exp(&r) {
                return Ok(None);
            }
            let b0 = if varying(b) {
                self.subs1(b, w, &self.zero())?
            } else {
                b.clone()
            };
            if !varying(&b0)
                && facts(&b0).zero() != Some(true)
                && facts(&b0).finite() != Some(false)
            {
                let key = self.exp_(&self.mul_r(vec![ex.clone(), self.log_(&b0)?])?)?;
                if is_exp(&key) {
                    back.insert(key, self.pow_r(&b0, ex)?);
                }
            }
            Ok(Some(r))
        })?;
        Ok((g, back))
    }
    fn gz_exact_log(&self, f: &Expr, w: &Expr, logw: &Expr) -> Result<Expr> {
        // An oscillating factor has no leading term to split off.
        if crate::traverse::any_post_order(std::slice::from_ref(f), |n| {
            matches!(
                n.node(),
                Node::Func(Func::Sin | Func::Cos | Func::Tan | Func::Cot, _)
            ) || crate::calculus::accumbounds::is_accum(n)
        }) {
            return Ok(f.clone());
        }
        self.replace_walk(f, false, &mut |p: &Expr| {
            if !is_exp(p) {
                return Ok(None);
            }
            let mut logs = crate::hash::ExprMap::default();
            for n in post_order(std::slice::from_ref(exp_arg(p))) {
                let Node::Func(Func::Log, a) = n.node() else {
                    continue;
                };
                // `log(w**q)` with a positive `w`.
                let (b, q) = self.as_base_exp(&a[0]);
                if b == *w && is_rational(&q) {
                    logs.insert(n.clone(), self.mul_r(vec![q, logw.clone()])?);
                } else if has(&a[0], w)
                    && !has_func(&a[0], Func::Log)
                    && let Ok((_, q)) = self.asymptotic_leadterm(&a[0], w, None, &self.zero())
                    && is_rational(&q)
                    && !q.is_zero()
                {
                    // `log(1 + 1/w)` is `log(1 + w) - log(w)`.
                    let rest = self.mul_r(vec![a[0].clone(), self.pow_r(w, &self.neg_(&q))?])?;
                    logs.insert(
                        n.clone(),
                        self.add_r(vec![
                            self.mul_r(vec![q, logw.clone()])?,
                            self.log_(&self.expand_r(&rest)?)?,
                        ])?,
                    );
                }
            }
            if logs.is_empty() {
                return Ok(None);
            }
            let arg = self.expand_r(&self.xreplace_one(exp_arg(p), &logs))?;
            Ok(Some(self.exp_(&arg)?))
        })
    }
    fn gz_rewrite(&self, e: &Expr, omega: &SubsSet, x: &Expr, wsym: &Expr) -> Result<(Expr, Expr)> {
        if omega.is_empty() {
            return Err(value_err("Length cannot be 0"));
        }
        for (t, _) in &omega.items {
            if !is_exp(t) {
                return Err(value_err("Value should be exp"));
            }
        }
        // build_expression_tree: the height of each node.
        let vars: Vec<Expr> = omega.items.iter().map(|(_, v)| v.clone()).collect();
        let before: Vec<Vec<usize>> = vars
            .iter()
            .map(|v| match omega.rewrite_of(v) {
                Some(r) => (0..vars.len()).filter(|&j| has(r, &vars[j])).collect(),
                None => vec![],
            })
            .collect();
        fn ht(i: usize, before: &[Vec<usize>], depth: usize) -> usize {
            if depth > 64 {
                return 1;
            }
            1 + before[i]
                .iter()
                .map(|&j| ht(j, before, depth + 1))
                .sum::<usize>()
        }
        let mut items: Vec<(usize, (Expr, Expr))> = omega
            .items
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, it)| (ht(i, &before, 0), it))
            .collect();
        // Omega.sort(key=ht, reverse=True): stable, by decreasing height.
        items.sort_by_key(|b| std::cmp::Reverse(b.0));
        let sorted: Vec<(Expr, Expr)> = items.into_iter().map(|(_, it)| it).collect();
        let mut sig = self.zero();
        for (g, _) in &sorted {
            sig = self.gz_sign(exp_arg(g), x)?;
            let accum = post_order(std::slice::from_ref(&sig))
                .iter()
                .any(crate::calculus::accumbounds::is_accum);
            if !sig.is_one() && sig != self.int(-1) && !accum {
                return Err(parameter_signs::undecided_result(&sig));
            }
        }
        let g = sorted.last().expect("nonempty").0.clone();
        let mut wsym = wsym.clone();
        if sig.is_one() {
            wsym = self.div_r(&self.one(), &wsym)?;
        }
        let mut o2 = vec![];
        let mut denominators: Vec<Integer> = vec![];
        for (f, var) in &sorted {
            let c = self.limitinf(&self.div_r(exp_arg(f), exp_arg(&g))?, x)?;
            if let Some(Number::Rational(q)) = c.as_number() {
                denominators.push(q.denom().clone());
            } else if let Some(Number::Integer(_)) = c.as_number() {
                denominators.push(Integer::ONE);
            }
            let mut arg = exp_arg(f).clone();
            if let Some(r) = omega.rewrite_of(var) {
                if !is_exp(r) {
                    return Err(value_err("Value should be exp"));
                }
                arg = r.args()[0].clone();
            }
            let v = self.mul_r(vec![
                self.exp_(&self.sub_r(&arg, &self.mul_r(vec![c.clone(), exp_arg(&g).clone()])?)?)?,
                self.py_pow(&wsym, &c)?,
            ])?;
            o2.push((var.clone(), v));
        }
        let mut f = self.powsimp_e(e);
        for (a, b) in &o2 {
            f = self.series_xreplace1(&f, a, b)?;
        }
        let mut logw = exp_arg(&g).clone();
        if sig.is_one() {
            logw = self.neg_(&logw);
        }
        let mut exponent = Integer::ONE;
        for d in &denominators {
            let g = exponent.gcd(d);
            exponent = exponent.mul(d).div_mod_floor(&g).0;
        }
        let ex = self.number(Number::Integer(exponent));
        f = self.subs_map(&f, &[(wsym.clone(), self.pow_r(&wsym, &ex)?)])?;
        logw = self.div_r(&logw, &ex)?;
        let f = self.bottom_up(&f, &mut |w| self.normal(w));
        Ok((f, logw))
    }
}
