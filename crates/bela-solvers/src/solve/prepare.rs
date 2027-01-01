//! The preprocessing in `solve`: symbols, equation canonicalization,
//! real/imaginary splitting, `Abs` and `arg`, masking of objects that are
//! not inverted, Floats, `Piecewise` and trigonometric arguments.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use super::{SolveFlags, SolveOutput};
use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::rewrite::Target;
use crate::util::{atoms_where, has, has_where, is_func, is_symbol, without_hidden_zeros};

pub(crate) enum Prepared {
    Done(SolveOutput),
    Ready(State),
}

pub(crate) struct State {
    pub f: Vec<Expr>,
    pub symbols: Vec<Expr>,
    pub bare_f: bool,
    pub ordered_symbols: bool,
    /// `(dummy, masked object)`.
    pub non_inverts: Vec<(Expr, Expr)>,
    /// `(dummy, original symbol)`.
    pub swap_sym: Vec<(Expr, Expr)>,
    pub floats: bool,
    pub power_product_roots: Option<Vec<Expr>>,
    /// A certified numerical root found before rationalization replaced the
    /// coefficients and exponents by approximate rational guesses.
    pub rounded_root: Option<Expr>,
}

/// Only try exactification when the dependent part has the shape the
/// affine inverse handles. Rebuilding unrelated functions can turn a Float
/// into a polynomial degree and trigger an enormous exact expansion.
fn has_affine_inverse_head(ctx: &Context, e: &Expr, x: &Expr) -> bool {
    let (_, dependent) = ctx.indep_add(e, x);
    let (_, head) = ctx.indep_mul(&dependent, x);
    matches!(head.node(), Node::Func(Func::Exp, _) | Node::Pow(_))
}

/// The periodicity of `sinh` is in the exponential, not in the solve
/// variable. A principal inverse of each phase loses infinitely many
/// branches that differ even modulo the period of `exp(x)`.
fn nested_sinh_exp(ctx: &Context, f: &Expr, x: &Expr) -> bool {
    use crate::assume::Fact;
    if !is_func(f, Func::Sinh) {
        return false;
    }
    let (offset, dependent) = ctx.indep_add(&f.args()[0], x);
    let finite_offset = facts(&offset).finite() == Some(true);
    let acos_offset = is_func(&offset, Func::Acos)
        && matches!(ctx.neg_(&offset.args()[0]).node(), Node::Symbol(s)
            if s.given() == [(Fact::Negative, true)]);
    if !finite_offset && !acos_offset {
        return false;
    }
    let (scale, exponential) = ctx.indep_mul(&dependent, x);
    scale.as_number().is_some_and(|a| !a.is_zero())
        && facts(&scale).finite() == Some(true)
        && is_func(&exponential, Func::Exp)
        && exponential.args() == std::slice::from_ref(x)
}

fn is_bool_atom(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True | Special::False))
}

fn is_relational(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(k, _) if k.is_relational())
}

/// `p.is_Function`: an applied function (`Min`/`Max` too) and `Lambda`.
fn is_function(p: &Expr) -> bool {
    matches!(
        p.node(),
        Node::Func(..)
            | Node::Apply(..)
            | Node::Compound(Compound::Lambda | Compound::IdentityFunction, _)
    )
}

/// The applied undefined functions of `e`, outermost (pre-order, not
/// looking inside one).
fn applied_undefs(e: &Expr) -> Vec<Expr> {
    let mut out = vec![];
    fn walk(e: &Expr, out: &mut Vec<Expr>) {
        if matches!(e.node(), Node::Apply(..)) {
            if !out.contains(e) {
                out.push(e.clone());
            }
            return;
        }
        for a in crate::order::sympy_args(e) {
            walk(&a, out);
        }
    }
    walk(e, &mut out);
    out
}

/// `_has_piecewise(e)` in `solve`: a `Piecewise` with a symbol.
fn has_piecewise_with(e: &Expr, symbols: &[Expr]) -> bool {
    crate::traverse::has_where(e, |n| {
        is_func(n, Func::Piecewise) && symbols.iter().any(|s| has(n, s))
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvePrepareContextInternal {
    fn solve_prepare(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: &mut SolveFlags,
    ) -> Result<Prepared>;
    /// `e.xreplace(pairs)`.
    fn xreplace_pairs(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Expr;
    /// The hyperbolic functions of the symbols rewritten in `exp`
    /// (bottom-up, as `replace` goes).
    fn rewrite_hyperbolics(&self, e: &Expr, symbols: &[Expr]) -> Result<Expr>;
    /// The `Abs` / `Min` / `Max` and `arg` handling of `solve`.
    fn solve_abs_arg(&self, fi: &Expr, symbols: &[Expr]) -> Result<Expr>;
    /// The objects `solve` masks with dummies: those it does not invert
    /// (a `Derivative`, `re`, `im`, ...) that have a symbol of interest.
    fn collect_non_inverts(
        &self,
        p: &Expr,
        symbols: &[Expr],
        implicit: bool,
        seen: &mut Vec<Expr>,
        out: &mut Vec<Expr>,
    );
    /// The expansion of the angles of trigonometric functions in `solve`
    /// (`TR10` for sums with a symbol, `TR11` to a common base).
    fn expand_trig_args(&self, f: Vec<Expr>, symbols: &[Expr]) -> Result<Vec<Expr>>;
    /// `e.as_independent(*syms)` for a sum.
    fn indep_add_many(&self, e: &Expr, syms: &[Expr]) -> (Expr, Expr);
}

impl SolvePrepareContextInternal for crate::Context {
    fn solve_prepare(
        &self,
        f: Vec<Expr>,
        bare_f: bool,
        symbols: Vec<Expr>,
        ordered_symbols: bool,
        flags: &mut SolveFlags,
    ) -> Result<Prepared> {
        let as_set = flags.set;
        let mut bare_f = bare_f;
        let mut ordered_symbols = ordered_symbols;
        let mut symbols = symbols;
        if symbols.is_empty() {
            let mut syms: Vec<Expr> = vec![];
            for fi in &f {
                for s in self.free_symbols(fi) {
                    if !syms.contains(&s) {
                        syms.push(s);
                    }
                }
            }
            if syms.len() < f.len() {
                for fi in &f {
                    for p in applied_undefs(fi) {
                        if !as_set {
                            flags.dict = true;
                        }
                        if !syms.contains(&p) {
                            syms.push(p);
                        }
                    }
                }
            }
            ordered_symbols = false;
            crate::order::ordered(&mut syms);
            symbols = syms;
        } else {
            let mut uniq: Vec<Expr> = vec![];
            for s in &symbols {
                if !uniq.contains(s) {
                    uniq.push(s.clone());
                }
            }
            if uniq.len() != symbols.len() {
                return Err(Error::InvalidArgument("duplicate symbols given".into()));
            }
        }
        if !flags.exclude.is_empty() {
            let mut ex = crate::hash::ExprSet::default();
            for e in &flags.exclude {
                ex.extend(self.free_symbols(e));
            }
            symbols.retain(|s| !ex.contains(s));
        }
        let mut f: Vec<Expr> = f
            .into_iter()
            .filter(|e| !crate::set_node::is_true(e))
            .collect();
        let mut i = 0;
        while i < f.len() {
            let mut fi = f[i].clone();
            if let Node::Compound(k @ (Compound::Equality | Compound::Unequality), a) = fi.node() {
                let (mut l, mut r) = (a[0].clone(), a[1].clone());
                if is_bool_atom(&r) {
                    std::mem::swap(&mut l, &mut r);
                }
                if is_bool_atom(&l) {
                    if *k == Compound::Unequality {
                        l = self.not(&l)?;
                    }
                    if is_relational(&r) {
                        fi = if crate::set_node::is_false(&l) {
                            self.not(&r)?
                        } else {
                            r
                        };
                    } else if is_symbol(&r) {
                        return Ok(Prepared::Done(SolveOutput::Value(l)));
                    } else if crate::build::logic::is_boolean(&r) && is_symbol(&self.not(&r)?) {
                        return Ok(Prepared::Done(SolveOutput::Value(self.not(&l)?)));
                    } else {
                        return Err(Error::NotImplemented(
                            "Unanticipated argument of Eq when other arg is True or False.".into(),
                        ));
                    }
                } else if *k == Compound::Equality {
                    fi = self.add_unevaluated(vec![a[0].clone(), self.neg(&a[1])?])?;
                }
                f[i] = fi.clone();
            }
            // An `And` or `Or` of relations is a condition, too, not an equation.
            let condition = || {
                crate::build::logic::is_boolean(&fi)
                    && !is_symbol(&fi)
                    && has_where(&fi, is_relational)
            };
            if is_relational(&fi) || condition() {
                if symbols.len() != 1 {
                    return Err(Error::InvalidArgument(
                        "can only solve for one symbol at a time".into(),
                    ));
                }
                let r = self.reduce_inequalities(&f, &symbols)?;
                return Ok(Prepared::Done(SolveOutput::Value(r)));
            }
            if bare_f
                && f.len() == 1
                && flags.check
                && !flags.implicit
                && let [x] = symbols.as_slice()
                && super::transcendental_generators::independent_reciprocal_exponentials(
                    self, &fi, x,
                )?
            {
                return Err(super::single::not_impl(&fi));
            }
            // A scalar exponential has inverse exp(-z) on its finite complex
            // domain. Real/imaginary preprocessing must not manufacture roots
            // of e.g. exp(re(x)/x). Do not use generic is_zero=False here:
            // noncommutative products can specialize to scalar zero.
            if bare_f
                && f.len() == 1
                && !symbols.is_empty()
                && symbols.iter().all(is_symbol)
                && crate::build::logic::is_expr(&fi)
                && !crate::matrix_node::is_matrix(&fi)
                && symbols.iter().any(|symbol| has(&fi, symbol))
                && flags.check
                && is_func(&fi, Func::Exp)
                && crate::assume::ask(&fi, crate::assume::Fact::Commutative) == Some(true)
                && self
                    .free_symbols(&fi)
                    .iter()
                    .all(|s| facts(s).finite() != Some(false))
                && !bela_polytools::coefficient_domain::coefficient_validation_active()
                && !bela_polytools::coefficient_domain::needs_coefficient_validation(&fi)
            {
                return Ok(Prepared::Done(if as_set {
                    SolveOutput::Set(symbols, vec![])
                } else {
                    SolveOutput::Exprs(vec![])
                }));
            }
            if f.len() == 1
                && matches!(symbols.as_slice(), [x]
                    if matches!(x.node(), Node::Symbol(s) if s.given().is_empty())
                        && nested_sinh_exp(self, &fi, x))
            {
                return Err(Error::NotImplemented(
                    "solve cannot represent all nested sinh/exponential branches in a finite list; use solveset".into(),
                ));
            }
            // Apply the exact coefficient normal form to whole equations
            // before constant-equation filtering or factor solving. An
            // explicitly targeted subexpression will be treated as an
            // independent unknown later, so don't erase identities using it.
            if !fi.is_zero()
                && super::pythagorean_zero::discardable_zero_row(self, &fi)
                && !symbols.iter().any(|s| !is_symbol(s) && has(&fi, s))
            {
                f[i] = self.zero();
                i += 1;
                continue;
            }
            if !flags.generic_affine
                && !flags.implicit
                && flags.check
                && f.len() == 1
                && let [symbol] = symbols.as_slice()
                && has_where(&fi, |node| is_func(node, Func::Tanh))
                && super::validation::misses_tanh_sign(self, &fi, symbol)?
            {
                return Ok(Prepared::Done(if as_set {
                    SolveOutput::Set(symbols, vec![])
                } else {
                    SolveOutput::Exprs(vec![])
                }));
            }
            f[i] = self.rewrite_hyperbolics(&f[i], &symbols)?;
            // a matrix: its entries are equations of their own
            if crate::matrix_node::is_matrix(&f[i]) {
                let explicit = match bela_matrices::expressions::matexpr::as_explicit(&f[i]) {
                    Ok(m) => m,
                    Err(Error::InvalidArgument(_)) => {
                        return Err(Error::InvalidArgument(
                            "solve cannot handle matrices with symbolic shape.".into(),
                        ));
                    }
                    Err(e) => return Err(e),
                };
                bare_f = false;
                f.extend(crate::matrix_node::to_matrix(&explicit)?.data);
                f[i] = self.zero();
            }
            let freei = self.free_symbols(&f[i]);
            if !freei.is_empty()
                && freei.iter().all(|s| {
                    facts(s).extended_real() == Some(true) || facts(s).imaginary() == Some(true)
                })
            {
                let (fr, fim) = self.as_real_imag_pub(&f[i])?;
                let reim = |e: &Expr| {
                    atoms_where(e, |n| {
                        matches!(
                            n.node(),
                            Node::Func(Func::Re | Func::Im | Func::Arg | Func::Atan2, _)
                        )
                    })
                };
                let had = reim(&f[i]);
                let newer = |e: &Expr| reim(e).into_iter().any(|a| !had.contains(&a));
                if !fr.is_zero() && !fim.is_zero() && fr != fim && !newer(&fr) && !newer(&fim) {
                    bare_f = false;
                    f.splice(i..=i, [fr, fim]);
                }
            }
            i += 1;
        }
        if f.iter().any(is_bool_atom) {
            return Ok(Prepared::Done(if as_set {
                SolveOutput::Set(vec![], vec![])
            } else {
                SolveOutput::Exprs(vec![])
            }));
        }
        if bare_f && f.len() == 1 && symbols.len() == 1 {
            let x = &symbols[0];
            let is_unrestricted =
                |e: &Expr| matches!(e.node(), Node::Symbol(s) if s.given().is_empty());
            if is_unrestricted(x) && matches!(f[0].node(), Node::Add(_)) {
                let (weight, dependent) = self.indep_add(&f[0], x);
                if let Node::Pow([y, exponent]) = weight.node()
                    && y != x
                    && is_unrestricted(y)
                    && (*exponent == self.rat(1.into(), 2.into())
                        || *exponent == self.rat((-1).into(), 2.into()))
                    && is_func(&dependent, Func::Max)
                    && dependent.args().len() == 2
                    && dependent.args().contains(x)
                    && dependent.args().iter().any(|a| {
                        a.as_number().is_some_and(Number::is_exact)
                            && facts(a).negative() == Some(true)
                    })
                {
                    // Both radical weights attain every positive real value.
                    // When the weight equals the negated floor, every real
                    // point below the floor solves the equation.
                    return Err(Error::NotImplemented(
                        "solve cannot represent the non-isolated roots on a Max plateau; specialize the parameter and use solveset".into(),
                    ));
                }
            }
        }
        for fi in f.iter_mut() {
            *fi = self.solve_abs_arg(fi, &symbols)?;
        }
        // re(s) and im(s)
        let freim: Vec<&Expr> = f
            .iter()
            .filter(|fi| has_where(fi, |n| is_func(n, Func::Re) || is_func(n, Func::Im)))
            .collect();
        if !freim.is_empty() {
            let mut irf = vec![];
            for s in &symbols {
                if facts(s).real() == Some(true) || facts(s).imaginary() == Some(true) {
                    continue;
                }
                let re = self.func(Func::Re, std::slice::from_ref(s))?;
                let im = self.func(Func::Im, std::slice::from_ref(s))?;
                if freim.iter().any(|fi| has(fi, &re) || has(fi, &im)) {
                    let rhs = self.add([re, self.mul([self.imaginary_unit(), im])?])?;
                    irf.push((s.clone(), rhs));
                }
            }
            if !irf.is_empty() {
                for (s, rhs) in irf {
                    let mut nf: Vec<Expr> =
                        f.iter().map(|fi| self.xreplace1(fi, &s, &rhs)).collect();
                    nf.push(self.sub(&s, &rhs)?);
                    f = nf;
                    symbols.push(self.func(Func::Re, std::slice::from_ref(&s))?);
                    symbols.push(self.func(Func::Im, std::slice::from_ref(&s))?);
                }
                bare_f = false;
                flags.dict = true;
            }
        }
        // recast_to_symbols
        let mut ordered_syms = symbols.clone();
        crate::order::ordered(&mut ordered_syms);
        let mut swap: Vec<(Expr, Expr)> = vec![];
        let mut k = 0;
        for s in &ordered_syms {
            if !is_symbol(s) && !swap.iter().any(|(a, _)| a == s) {
                swap.push((s.clone(), self.dummy(Some(&format!("X{k}")), &[], None)?));
                k += 1;
            }
        }
        if !swap.is_empty() {
            f = f
                .iter()
                .map(|fi| self.subs_dict(fi, &swap))
                .collect::<Result<_>>()?;
            symbols = symbols
                .iter()
                .map(|s| {
                    swap.iter()
                        .find(|(a, _)| a == s)
                        .map_or_else(|| s.clone(), |(_, d)| d.clone())
                })
                .collect();
        }
        let swap_sym: Vec<(Expr, Expr)> =
            swap.iter().map(|(a, b)| (b.clone(), a.clone())).collect();
        // equations without symbols of interest
        for fi in f.iter_mut().filter(|fi| crate::build::logic::is_expr(fi)) {
            let plain = without_hidden_zeros(self, fi)?;
            if plain.is_zero() && !fi.is_zero() && !self.simple_dens(fi, &symbols).is_empty() {
                // It holds wherever it has a value.
                return Err(super::single::not_impl(fi));
            }
            *fi = plain;
        }
        let mut newf = vec![];
        for fi in &f {
            let fs = self.free_symbols(fi);
            let ok = if symbols.iter().any(|s| fs.contains(s)) {
                true
            } else if crate::assume::is_number(fi) {
                // Builtin Number includes oo, -oo and nan, not just finite
                // Number storage. These nonzero/undefined constants must not
                // enter polynomial field conversion. Leave host numbers on
                // their existing metadata-dependent path.
                if fi.as_number().is_some()
                    || matches!(fi.node(), Node::Special(s) if s.is_number_class())
                {
                    if fi.is_zero() {
                        continue;
                    }
                    return Ok(Prepared::Done(SolveOutput::Exprs(vec![])));
                }
                true
            } else if f.len() > 1 && crate::build::logic::is_expr(fi) {
                // It can't be left out: the values of the unknowns solve the
                // system only where it holds.
                match self.vanishes(fi)? {
                    Some(true) => false,
                    Some(false) => {
                        return Ok(Prepared::Done(if as_set {
                            SolveOutput::Set(symbols, vec![])
                        } else {
                            SolveOutput::Exprs(vec![])
                        }));
                    }
                    None => return Err(super::single::not_impl(fi)),
                }
            } else {
                self.is_constant_wrt(fi, &[], true)?
            };
            if ok {
                newf.push(fi.clone());
            }
        }
        if newf.is_empty() {
            return Ok(Prepared::Done(if as_set {
                SolveOutput::Set(symbols, vec![])
            } else {
                SolveOutput::Exprs(vec![])
            }));
        }
        f = newf;
        // mask off objects that are not inverted
        let mut seen: Vec<Expr> = vec![];
        let mut masked: Vec<Expr> = vec![];
        for fi in &f {
            self.collect_non_inverts(fi, &symbols, flags.implicit, &mut seen, &mut masked);
        }
        let mut non_inverts: Vec<(Expr, Expr)> = vec![];
        let mut mask_map: Vec<(Expr, Expr)> = vec![];
        for p in masked {
            let d = self.dummy(None, &[], None)?;
            mask_map.push((p.clone(), d.clone()));
            let restored = self.subs_dict(&self.xreplace_pairs(&p, &swap_sym), &swap_sym)?;
            non_inverts.push((d, restored));
        }
        if !mask_map.is_empty() {
            f = f
                .iter()
                .map(|fi| self.subs_dict(fi, &mask_map))
                .collect::<Result<_>>()?;
        }
        let mut rounded_root = None;
        let mut power_product_roots = None;
        if bare_f
            && flags.check
            && !flags.implicit
            && flags.rational.is_none()
            && let ([equation], [symbol]) = (f.as_slice(), symbols.as_slice())
            && has_where(equation, |n| {
                matches!(n.as_number(), Some(Number::Float(_)))
            })
        {
            if non_inverts.is_empty()
                && swap_sym.is_empty()
                && matches!(equation.node(), Node::Add(terms) if terms.len() == 2)
                && crate::order::node_count(equation) <= 48.0
                && self.free_symbols(equation).iter().all(|v| v == symbol)
                && has_affine_inverse_head(self, equation, symbol)
            {
                // Approximate nsimplify guesses are unsuitable for inversion:
                // replacing 0.1000000003 by 1/10 can move a well-conditioned root
                // by millions of Float ulps.
                let exact = self.floats_to_rationals(equation)?;
                if let Some(Some(root)) =
                    super::invert::oversized_affine_inverse(self, &exact, symbol)?
                {
                    rounded_root = Some(self.nfloat(&root, 15)?);
                }
            }
            if rounded_root.is_none() {
                // Preserve the actual offsets between rounded exponents before
                // nsimplify can replace consecutive values independently.
                power_product_roots =
                    crate::power_products::roots(self, equation, symbol, &self.complexes())?;
            }
        }
        // The affine inverse already rounded its root; power-product
        // candidates still use solve's normal Float result conversion.
        let mut floats = power_product_roots.is_some();
        if flags.rational != Some(false) && rounded_root.is_none() && power_product_roots.is_none()
        {
            for fi in f.iter_mut() {
                if has_where(fi, |n| matches!(n.as_number(), Some(Number::Float(_)))) {
                    floats = true;
                    let opts = crate::build::simplification_options::NsimplifyOpts {
                        rational: Some(true),
                        ..Default::default()
                    };
                    *fi = self.nsimplify(fi, &opts)?;
                }
            }
        }
        flags.denominators = Some(self.simple_dens(&f[0], &symbols));
        for fi in f.iter_mut() {
            if has_piecewise_with(fi, &symbols) {
                *fi = self.piecewise_fold(fi, Some(true))?;
            }
        }
        f = self.expand_trig_args(f, &symbols)?;
        Ok(Prepared::Ready(State {
            f,
            symbols,
            bare_f,
            ordered_symbols,
            non_inverts,
            swap_sym,
            floats,
            power_product_roots,
            rounded_root,
        }))
    }
    fn xreplace_pairs(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Expr {
        let map: ExprMap<Expr> = pairs.iter().cloned().collect();
        self.xreplace_one(e, &map)
    }
    fn rewrite_hyperbolics(&self, e: &Expr, symbols: &[Expr]) -> Result<Expr> {
        if !has_where(e, crate::util::is_trig_or_hyp) {
            return Ok(e.clone());
        }
        self.replace_bottom_up(e, &mut |n| {
            let hyp = matches!(n.node(), Node::Func(f, _) if crate::util::is_hyp_func(*f));
            if hyp {
                let fs = self.free_symbols(n);
                if symbols.iter().any(|s| fs.contains(s) || has(n, s)) {
                    return self.rewrite(n, Target::Exp).map(Some);
                }
            }
            Ok(None)
        })
    }
    fn solve_abs_arg(&self, fi: &Expr, symbols: &[Expr]) -> Result<Expr> {
        let replacement =
            |n: &Expr| matches!(n.node(), Node::Func(Func::Abs | Func::Min | Func::Max, _));
        let mut fi = fi.clone();
        while has_where(&fi, replacement) {
            let was = fi.clone();
            fi = self.replace_bottom_up(&fi, &mut |n| {
                if replacement(n) && n.args().iter().any(|a| symbols.iter().any(|s| has(a, s))) {
                    let s = self.separatevars(n, false)?;
                    return self.rewrite(&s, Target::Piecewise).map(Some);
                }
                Ok(None)
            })?;
            if fi == was {
                break;
            }
        }
        for e in atoms_where(&fi, replacement) {
            if symbols.iter().any(|s| has(&e, s)) {
                return Err(Error::NotImplemented(format!(
                    "solving {} when the argument is not real or imaginary.",
                    crate::display::to_str(&e)
                )));
            }
        }
        if has_where(&fi, |n| is_func(n, Func::Arg)) {
            fi = self.replace_bottom_up(&fi, &mut |n| {
                if is_func(n, Func::Arg) {
                    let a = self.rewrite(n, Target::Atan2)?;
                    return self.rewrite(&a, Target::Atan).map(Some);
                }
                Ok(None)
            })?;
        }
        Ok(fi)
    }
    fn collect_non_inverts(
        &self,
        p: &Expr,
        symbols: &[Expr],
        implicit: bool,
        seen: &mut Vec<Expr>,
        out: &mut Vec<Expr>,
    ) {
        let expr = crate::build::logic::is_expr(p);
        let descend = if !expr || is_func(p, Func::Piecewise) {
            false
        } else {
            let reim = is_func(p, Func::Re) || is_func(p, Func::Im);
            let simple = p.args().is_empty()
                || symbols.contains(p)
                || matches!(p.node(), Node::Add(_) | Node::Mul(_))
                || (matches!(p.node(), Node::Pow(_)) && !implicit)
                || (is_function(p) && !implicit);
            if simple && !reim {
                true
            } else if !seen.contains(p) {
                seen.push(p.clone());
                let fs = self.free_symbols(p);
                if symbols.iter().any(|s| fs.contains(s)) {
                    if !out.contains(p) {
                        out.push(p.clone());
                    }
                    false
                } else {
                    true
                }
            } else {
                false
            }
        };
        if descend {
            for a in crate::order::sympy_args(p) {
                self.collect_non_inverts(&a, symbols, implicit, seen, out);
            }
        }
    }
    fn expand_trig_args(&self, f: Vec<Expr>, symbols: &[Expr]) -> Result<Vec<Expr>> {
        let is_trig =
            |e: &Expr| matches!(e.node(), Node::Func(g, _) if crate::util::is_trig_func(*g));
        let mut targs: Vec<Expr> = vec![];
        for fi in &f {
            for t in atoms_where(fi, is_trig) {
                if !targs.contains(&t) {
                    targs.push(t);
                }
            }
        }
        if targs.len() <= 1 {
            return Ok(f);
        }
        let has_free = |e: &Expr| {
            let fs = self.free_symbols(e);
            symbols.iter().any(|s| fs.contains(s))
        };
        let (add, other): (Vec<Expr>, Vec<Expr>) = targs
            .into_iter()
            .partition(|t| matches!(t.args()[0].node(), Node::Add(_)));
        let add: Vec<Expr> = add.into_iter().filter(|t| has_free(t)).collect();
        let other: Vec<Expr> = other.into_iter().filter(|t| has_free(t)).collect();
        let mut trep: ExprMap<Expr> = ExprMap::default();
        for t in &add {
            let a = &t.args()[0];
            let (ind, dep) = self.indep_add_many(a, symbols);
            let ndep = self.neg(&dep)?;
            if symbols.contains(&dep) || symbols.contains(&ndep) {
                let Node::Func(func, _) = t.node() else {
                    unreachable!()
                };
                let n = if ind.as_number().is_some() {
                    ind.clone()
                } else {
                    self.dummy(None, &[], None)?
                };
                let arg = self.add([dep.clone(), n.clone()])?;
                let e = self.tr10(&self.func(*func, &[arg])?, true)?;
                trep.insert(t.clone(), self.xreplace1(&e, &n, &ind));
            }
        }
        if !other.is_empty() && other.len() <= 2 {
            let base = if other.len() > 1 {
                self.poly_gcd(&other[0].args()[0], &other[1].args()[0], &[])?
            } else {
                other[0].args()[0].clone()
            };
            for i in &other {
                trep.insert(i.clone(), self.tr11(i, Some(&base))?);
            }
        }
        if trep.is_empty() {
            return Ok(f);
        }
        Ok(f.iter().map(|fi| self.xreplace_one(fi, &trep)).collect())
    }
    fn indep_add_many(&self, e: &Expr, syms: &[Expr]) -> (Expr, Expr) {
        let (dep, ind): (Vec<Expr>, Vec<Expr>) = self
            .make_add_args(e)
            .into_iter()
            .partition(|t| syms.iter().any(|s| has(t, s)));
        (self.add_(ind), self.raw_add(dep))
    }
}
