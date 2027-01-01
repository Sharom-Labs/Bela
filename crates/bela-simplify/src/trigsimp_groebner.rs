//! `trigsimp_groebner(expr, hints, quick, order, polynomial)` from
//! `sympy/simplify/trigsimp.py`: a fraction of trigonometric (or
//! hyperbolic) functions simplified with `ratsimpmodprime` modulo the
//! prime ideal of the relations between its generators (`sin(x)**2 +
//! cos(x)**2 - 1`, the multiple-angle and sum formulas, `tan*cos - sin`).
//!
//! The sets of SymPy's `analyse_gens` are kept in order of first
//! appearance here.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::GroebnerBasisContext as _;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::RatsimpmodprimeContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_polys::domain::Dom;
use bela_polys::orderings::MonomialOrder;

use crate::Result;
use crate::build::expand::Hints;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::Number;
use bela_polytools::options::PolyOpts;

/// A hint of `trigsimp_groebner`.
#[derive(Clone, Debug)]
pub enum TrigHint {
    /// An integer: also `sin(k*x)` ... for `k <= n`.
    N(i64),
    /// A function class (`tan`, `tanh`, ...).
    Func(Func),
    /// `(f, a, b, ...)`: the relation of `f(a + b + ...)`.
    Sum(Func, Vec<Expr>),
    /// Another generator.
    Gen(Expr),
}

const ALLFUNCS: [Func; 6] = [
    Func::Sin,
    Func::Cos,
    Func::Tan,
    Func::Sinh,
    Func::Cosh,
    Func::Tanh,
];

/// Replacing `I` with a polynomial generator is not valid under a
/// principal power unless its exponent is an integer. Such powers stand as
/// symbols of their own during the reduction: `expr` with them replaced, and
/// the replacements to undo.
fn hide_branch_sensitive_i(c: &Context, expr: &Expr) -> Result<(Expr, Vec<(Expr, Expr)>)> {
    fn collect(e: &Expr, found: &mut Vec<Expr>) {
        if let Node::Pow([base, exponent]) = e.node()
            && crate::assume::ask(exponent, crate::assume::Fact::Integer) != Some(true)
            && crate::traverse::has_where(base, |x| {
                matches!(x.node(), Node::Special(Special::ImaginaryUnit))
            })
        {
            push_unique(found, e.clone());
            return;
        }
        for arg in e.args() {
            collect(arg, found);
        }
    }
    let mut powers = vec![];
    collect(expr, &mut powers);
    let mut hide = Vec::with_capacity(powers.len());
    for power in powers {
        hide.push((power, c.dummy(Some("power"), &[], None)?));
    }
    let hidden = c.xreplace_pairs_pub(expr, &hide);
    let undo = hide
        .into_iter()
        .map(|(power, name)| (name, power))
        .collect();
    Ok((hidden, undo))
}

fn push_unique<T: PartialEq>(v: &mut Vec<T>, x: T) {
    if !v.contains(&x) {
        v.push(x);
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TrigsimpGroebnerContext {
    /// `groebnersimp(ex, **opts)` of `trigsimp(method='groebner')`: the
    /// arguments of functions and powers first, then the whole.
    fn trigsimp_groebner_deep(
        &self,
        e: &Expr,
        hints: &[TrigHint],
        quick: bool,
        order: MonomialOrder,
        polynomial: bool,
    ) -> Result<Expr>;
    /// Whether `trigsimp_groebner(expr, hints)` reaches its `groebner` call
    /// (where SymPy reads `order`): `expr` is polynomial in generators of
    /// which the ideal analysis keeps some.
    fn trigsimp_groebner_reaches_groebner(&self, expr: &Expr, hints: &[TrigHint]) -> Result<bool>;
    /// `trigsimp_groebner(expr, hints, quick, order, polynomial)`.
    fn trigsimp_groebner(
        &self,
        expr: &Expr,
        hints: &[TrigHint],
        quick: bool,
        order: MonomialOrder,
        polynomial: bool,
    ) -> Result<Expr>;
}

impl TrigsimpGroebnerContext for crate::Context {
    fn trigsimp_groebner_deep(
        &self,
        e: &Expr,
        hints: &[TrigHint],
        quick: bool,
        order: MonomialOrder,
        polynomial: bool,
    ) -> Result<Expr> {
        let (hidden, undo) = hide_branch_sensitive_i(self, e)?;
        if !undo.is_empty() {
            let reduced = self.trigsimp_groebner_deep(&hidden, hints, quick, order, polynomial)?;
            return Ok(self.xreplace_pairs_pub(&reduced, &undo));
        }
        fn traverse(c: &Context, e: &Expr, g: &dyn Fn(&Expr) -> Result<Expr>) -> Result<Expr> {
            let args = crate::order::sympy_args(e);
            if args.is_empty() {
                return Ok(e.clone());
            }
            let mut new = args
                .iter()
                .map(|a| traverse(c, a, g))
                .collect::<Result<Vec<_>>>()?;
            if matches!(e.node(), Node::Func(..) | Node::Apply(..) | Node::Pow(_)) {
                new = new.iter().map(g).collect::<Result<Vec<_>>>()?;
            }
            if new == args {
                return Ok(e.clone());
            }
            c.rebuild(e.node(), new)
        }
        let g = |x: &Expr| self.trigsimp_groebner(x, hints, quick, order, polynomial);
        let new = traverse(self, e, &g)?;
        if !crate::build::logic::is_expr(&new) {
            return Ok(new);
        }
        g(&new)
    }
    fn trigsimp_groebner_reaches_groebner(&self, expr: &Expr, hints: &[TrigHint]) -> Result<bool> {
        self.check(expr)?;
        let (expr, _) = &hide_branch_sensitive_i(self, expr)?;
        let my_i = self.dummy(Some("I"), &[], None)?;
        let iu = self.special(Special::ImaginaryUnit);
        let expr = self.subs_(expr, &iu, &my_i)?;
        let canc = self.cancel(&expr, &[])?;
        let (num, denom) = self.as_numer_denom(&canc);
        let Some(polys) = self.parallel_poly_from_expr_api(&[num, denom], &PolyOpts::default())?
        else {
            return Ok(false);
        };
        let (_, _, gens) = self.tg_analyse(&polys[0].gens, hints, &my_i)?;
        Ok(!gens.is_empty())
    }
    fn trigsimp_groebner(
        &self,
        expr: &Expr,
        hints: &[TrigHint],
        quick: bool,
        order: MonomialOrder,
        polynomial: bool,
    ) -> Result<Expr> {
        self.check(expr)?;
        let (hidden, undo) = hide_branch_sensitive_i(self, expr)?;
        if !undo.is_empty() {
            let reduced = self.trigsimp_groebner(&hidden, hints, quick, order, polynomial)?;
            return Ok(self.xreplace_pairs_pub(&reduced, &undo));
        }
        let my_i = self.dummy(Some("I"), &[], None)?;
        let iu = self.special(Special::ImaginaryUnit);
        let expr = self.subs_(expr, &iu, &my_i)?;
        let back = |e: &Expr| self.subs_(e, &my_i, &iu);
        let canc = self.cancel(&expr, &[])?;
        let (num, denom) = self.as_numer_denom(&canc);
        let Some(polys) =
            self.parallel_poly_from_expr_api(&[num.clone(), denom.clone()], &PolyOpts::default())?
        else {
            return back(&expr);
        };
        let opt_gens = polys[0].gens.clone();
        let pdenom = polys[1].clone();
        let (ideal, freegens, gens) = self.tg_analyse(&opt_gens, hints, &my_i)?;
        if gens.is_empty() {
            return back(&expr);
        }
        let gorder = match order {
            MonomialOrder::Lex => bela_polys::groebner::MonomOrder::Lex,
            MonomialOrder::Grevlex => bela_polys::groebner::MonomOrder::Grevlex,
            _ => bela_polys::groebner::MonomOrder::Grlex,
        };
        let gb = if ideal.is_empty() {
            vec![]
        } else {
            self.groebner_basis(&ideal, &gens, gorder)?
        };
        let gexprs: Vec<Expr> = gb.iter().map(|p| self.poly_as_expr(p)).collect();
        let zz = PolyOpts {
            domain: Some(Dom::ZZ),
            ..PolyOpts::default()
        };
        let inter: Vec<Expr> = gens
            .iter()
            .filter(|g| pdenom.gens.contains(g))
            .cloned()
            .collect();
        if !freegens.is_empty() && self.tg_has_only(&pdenom, &inter) {
            let mut allg = gens.clone();
            allg.extend(freegens.iter().cloned());
            let np = self.poly_new(&num, &allg, None)?;
            // .eject(*gens): the terms by the monomials of the free
            // generators, lex order
            let ng = gens.len();
            let mut groups: Vec<(Vec<usize>, Vec<Expr>)> = vec![];
            for (m, c) in self.poly_terms(&np) {
                let fm = m[ng..].to_vec();
                let gpart: Vec<Expr> = gens
                    .iter()
                    .zip(&m[..ng])
                    .map(|(g, e)| self.pow_(g, &self.int(*e as i64)))
                    .collect();
                let t = self.mul_(vec![c, self.mul_(gpart)]);
                match groups.iter_mut().find(|(k, _)| *k == fm) {
                    Some((_, v)) => v.push(t),
                    None => groups.push((fm, vec![t])),
                }
            }
            let mut res = vec![];
            for (monom, cs) in groups {
                let coeff = self.add_(cs);
                let mut ourgens = self.tg_gens(&[coeff.clone(), denom.clone()])?;
                let mut changed = true;
                while changed {
                    changed = false;
                    for p in &ideal {
                        let p = self.poly_new(p, &[], None)?;
                        let superset = p.gens.iter().all(|g| ourgens.contains(g));
                        let others: Vec<Expr> = p
                            .gens
                            .iter()
                            .filter(|g| !ourgens.contains(g))
                            .cloned()
                            .collect();
                        if !superset && !self.tg_has_only(&p, &others) {
                            changed = true;
                            for g in self.tg_used_gens(&p) {
                                push_unique(&mut ourgens, g);
                            }
                        }
                    }
                }
                let realgens: Vec<Expr> = gens
                    .iter()
                    .filter(|g| ourgens.contains(g))
                    .cloned()
                    .collect();
                let our_g: Vec<Expr> = gb
                    .iter()
                    .filter(|g| {
                        let i: Vec<Expr> = g
                            .gens
                            .iter()
                            .filter(|x| ourgens.contains(x))
                            .cloned()
                            .collect();
                        self.tg_has_only(g, &i)
                    })
                    .map(|g| self.poly_as_expr(g))
                    .collect();
                let opts = PolyOpts {
                    gens: realgens,
                    ..zz.clone()
                };
                let r = self.ratsimpmodprime(
                    &self.div_(&coeff, &denom),
                    &our_g,
                    &opts,
                    order,
                    quick,
                    polynomial,
                )?;
                let f: Vec<Expr> = freegens
                    .iter()
                    .zip(&monom)
                    .map(|(a, b)| self.pow_(a, &self.int(*b as i64)))
                    .collect();
                res.push(back(&self.mul_(vec![self.mul_(f), r]))?);
            }
            return Ok(self.add_(res));
        }
        let mut allg = freegens.clone();
        allg.extend(gens.iter().cloned());
        let opts = PolyOpts { gens: allg, ..zz };
        let r = self.ratsimpmodprime(&expr, &gexprs, &opts, order, quick, polynomial)?;
        back(&r)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TrigsimpGroebnerContextInternal {
    /// `fn(arg).expand(trig=True)`.
    fn tg_expand_trig(&self, e: &Expr) -> Expr;
    /// The generators `parallel_poly_from_expr(exprs)` finds.
    fn tg_gens(&self, exprs: &[Expr]) -> Result<Vec<Expr>>;
    /// `build_ideal(x, terms)`.
    fn tg_build_ideal(&self, x: &Expr, terms: &[(Func, Expr)]) -> Result<Vec<Expr>>;
    /// `analyse_gens(gens, hints)`: the ideal, the free generators and
    /// the new generators.
    fn tg_analyse(
        &self,
        gens: &[Expr],
        hints: &[TrigHint],
        my_i: &Expr,
    ) -> Result<(Vec<Expr>, Vec<Expr>, Vec<Expr>)>;
    /// `Poly(p).has_only_gens(*gens)`: no other generator of `p` appears.
    fn tg_has_only(&self, p: &bela_polytools::poly::Poly, gens: &[Expr]) -> bool;
    /// `Poly(p).exclude().gens`: the generators that appear.
    fn tg_used_gens(&self, p: &bela_polytools::poly::Poly) -> Vec<Expr>;
}

impl TrigsimpGroebnerContextInternal for crate::Context {
    fn tg_expand_trig(&self, e: &Expr) -> Expr {
        self.expand_with(
            e,
            &Hints {
                trig: true,
                ..Hints::default()
            },
        )
    }
    fn tg_gens(&self, exprs: &[Expr]) -> Result<Vec<Expr>> {
        Ok(
            match self.parallel_poly_from_expr_api(exprs, &PolyOpts::default())? {
                Some(p) => p[0].gens.clone(),
                None => vec![],
            },
        )
    }
    fn tg_build_ideal(&self, x: &Expr, terms: &[(Func, Expr)]) -> Result<Vec<Expr>> {
        let mut out = vec![];
        let y = self.dummy(Some("y"), &[], None)?;
        let f = |g: Func, a: Expr| self.func_(g, vec![a]);
        let sq = |e: Expr| self.pow_(&e, &self.int(2));
        let one = self.one();
        let rels = [
            (
                Func::Cos,
                Func::Sin,
                Func::Tan,
                self.add_(vec![
                    sq(f(Func::Cos, x.clone())),
                    sq(f(Func::Sin, x.clone())),
                    self.neg_(&one),
                ]),
            ),
            (
                Func::Cosh,
                Func::Sinh,
                Func::Tanh,
                self.add_(vec![
                    sq(f(Func::Cosh, x.clone())),
                    self.neg_(&sq(f(Func::Sinh, x.clone()))),
                    self.neg_(&one),
                ]),
            ),
        ];
        for (fnc, coeff) in terms {
            for (c, s, t, rel) in &rels {
                let cx = self.mul_(vec![coeff.clone(), x.clone()]);
                if coeff.is_one() && (fnc == c || fnc == s) {
                    push_unique(&mut out, rel.clone());
                } else if fnc == t {
                    push_unique(
                        &mut out,
                        self.sub_(
                            &self.mul_(vec![f(*t, cx.clone()), f(*c, cx.clone())]),
                            &f(*s, cx),
                        ),
                    );
                } else if fnc == c || fnc == s {
                    let cy = self.mul_(vec![coeff.clone(), y.clone()]);
                    let cn = self.subs_(&self.tg_expand_trig(&f(*fnc, cy)), &y, x)?;
                    push_unique(&mut out, self.sub_(&f(*fnc, cx), &cn));
                }
            }
        }
        Ok(out)
    }
    fn tg_analyse(
        &self,
        gens: &[Expr],
        hints: &[TrigHint],
        my_i: &Expr,
    ) -> Result<(Vec<Expr>, Vec<Expr>, Vec<Expr>)> {
        // parse_hints
        let mut n = 1i64;
        let (mut funcs, mut iterables, mut extragens) = (vec![], vec![], vec![]);
        for h in hints {
            match h {
                TrigHint::N(k) => n = *k,
                TrigHint::Func(f) => funcs.push(*f),
                TrigHint::Sum(f, args) => {
                    iterables.push((*f, args.clone()));
                    let mut exprs: Vec<Expr> = args
                        .iter()
                        .map(|a| self.func_(*f, vec![a.clone()]))
                        .collect();
                    exprs.push(self.func_(*f, vec![self.add_(args.clone())]));
                    extragens.extend(self.tg_gens(&exprs)?);
                }
                TrigHint::Gen(g) => extragens.push(g.clone()),
            }
        }
        let mut all: Vec<Expr> = vec![];
        for g in gens.iter().chain(&extragens) {
            push_unique(&mut all, g.clone());
        }
        let mut fu: Vec<Func> = vec![];
        for f in funcs {
            push_unique(&mut fu, f);
        }
        let mut it: Vec<(Func, Vec<Expr>)> = vec![];
        for x in iterables {
            push_unique(&mut it, x);
        }
        let trig_of = |g: &Expr| match g.node() {
            Node::Func(f, a) if ALLFUNCS.contains(f) && a.len() == 1 => Some((*f, a[0].clone())),
            _ => None,
        };
        let mut freegens: Vec<Expr> = all
            .iter()
            .filter(|g| trig_of(g).is_none())
            .cloned()
            .collect();
        // trigdict: the common argument -> [(coeff, fn)]
        let mut trigdict: Vec<(Expr, Vec<(Expr, Func)>)> = vec![];
        for g in &all {
            let Some((f, arg)) = trig_of(g) else {
                continue;
            };
            let (coeff, rest) = self.as_coeff_mul(&arg);
            let coeff = coeff.expr(self);
            match trigdict.iter_mut().find(|(k, _)| *k == rest) {
                Some((_, v)) => v.push((coeff, f)),
                None => trigdict.push((rest, vec![(coeff, f)])),
            }
        }
        let mut res = vec![];
        let mut newgens: Vec<Expr> = vec![];
        for (key, val) in &trigdict {
            let fns: Vec<Func> = val.iter().map(|x| x.1).collect();
            let vals: Vec<Expr> = val.iter().map(|x| x.0.clone()).collect();
            // reduce(igcd, val)
            let mut gcd = vals[0].clone();
            for v in &vals[1..] {
                gcd = match (gcd.as_number(), v.as_number()) {
                    (Some(Number::Integer(a)), Some(Number::Integer(b))) => {
                        self.number(Number::Integer(a.gcd(b)))
                    }
                    _ => {
                        return Err(crate::Error::InvalidArgument(
                            "trigsimp_groebner: a non-integer multiple".into(),
                        ));
                    }
                };
            }
            let mut terms: Vec<(Func, Expr)> = fns
                .iter()
                .zip(&vals)
                .map(|(f, v)| (*f, self.div_(v, &gcd)))
                .collect();
            let mut fs: Vec<Func> = fu.clone();
            for f in &fns {
                push_unique(&mut fs, *f);
            }
            for (c, s, t) in [
                (Func::Cos, Func::Sin, Func::Tan),
                (Func::Cosh, Func::Sinh, Func::Tanh),
            ] {
                if [c, s, t].iter().any(|x| fs.contains(x)) {
                    push_unique(&mut fs, c);
                    push_unique(&mut fs, s);
                }
            }
            for f in &fs {
                for k in 1..=n {
                    terms.push((*f, self.int(k)));
                }
            }
            let mut extra = vec![];
            for (f, v) in &terms {
                if *f == Func::Tan {
                    extra.push((Func::Sin, v.clone()));
                    extra.push((Func::Cos, v.clone()));
                }
                if matches!(f, Func::Sin | Func::Cos) && fs.contains(&Func::Tan) {
                    extra.push((Func::Tan, v.clone()));
                }
                if *f == Func::Tanh {
                    extra.push((Func::Sinh, v.clone()));
                    extra.push((Func::Cosh, v.clone()));
                }
                if matches!(f, Func::Sinh | Func::Cosh) && fs.contains(&Func::Tanh) {
                    extra.push((Func::Tanh, v.clone()));
                }
            }
            terms.extend(extra);
            let x = self.mul_(vec![gcd.clone(), key.clone()]);
            res.extend(self.tg_build_ideal(&x, &terms)?);
            for (f, v) in &terms {
                push_unique(
                    &mut newgens,
                    self.func_(*f, vec![self.mul_(vec![v.clone(), x.clone()])]),
                );
            }
        }
        // Add generators for compound expressions from iterables
        let mut k = 0;
        while k < it.len() {
            let (f, args) = it[k].clone();
            k += 1;
            match f {
                Func::Tan => {
                    it.push((Func::Sin, args.clone()));
                    it.push((Func::Cos, args));
                }
                Func::Tanh => {
                    it.push((Func::Sinh, args.clone()));
                    it.push((Func::Cosh, args));
                }
                _ => {
                    let dummys = (0..args.len())
                        .map(|i| self.dummy(Some(&format!("d{i}")), &[], None))
                        .collect::<Result<Vec<_>>>()?;
                    let e = self.tg_expand_trig(&self.func_(f, vec![self.add_(dummys.clone())]));
                    let pairs: Vec<(Expr, Expr)> =
                        dummys.into_iter().zip(args.iter().cloned()).collect();
                    let e = self.subs_dict(&e, &pairs)?;
                    res.push(self.sub_(&self.func_(f, vec![self.add_(args.clone())]), &e));
                }
            }
        }
        if all.contains(my_i) {
            res.push(self.add_(vec![self.pow_(my_i, &self.int(2)), self.one()]));
            freegens.retain(|g| g != my_i);
            newgens.push(my_i.clone());
        }
        Ok((res, freegens, newgens))
    }
    fn tg_has_only(&self, p: &bela_polytools::poly::Poly, gens: &[Expr]) -> bool {
        self.poly_as_dict(p).iter().all(|(m, _)| {
            m.iter()
                .zip(&p.gens)
                .all(|(e, g)| *e == 0 || gens.contains(g))
        })
    }
    fn tg_used_gens(&self, p: &bela_polytools::poly::Poly) -> Vec<Expr> {
        let d = self.poly_as_dict(p);
        p.gens
            .iter()
            .enumerate()
            .filter(|(i, _)| d.iter().any(|(m, _)| m[*i] != 0))
            .map(|(_, g)| g.clone())
            .collect()
    }
}
