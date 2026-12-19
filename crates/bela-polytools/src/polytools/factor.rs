//! `factor`, `sqf` and their lists (`_symbolic_factor_list`,
//! `_generic_factor`, `_generic_factor_list` of `sympy/polys/polytools.py`)
//! over the options' domain.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use bela_polys::densebasic::{cmp_dmp, dmp_from_dict, dmp_to_dict};
use bela_polys::rings::Gen;

use crate::Result;
use crate::build::num::Coeff;
use crate::display::to_str;
use crate::error::Error;
use crate::expr::{Context, Expr, Node, Special};
use crate::options::PolyOpts;
use crate::poly::{Mult, Poly, expr_gen, is_polynomial_error, not_an_expr, poly_err};

thread_local! {
    /// `factor(e)` with the default options.
    static FACTOR_MEMO: crate::build::memo::Memo<(), Result<Expr>> = Default::default();
}

/// Empty the `factor` memo.
pub(crate) fn clear_memo() {
    crate::build::memo::clear(&FACTOR_MEMO);
}

/// A factor in `_symbolic_factor_list`: a `Poly`, or an expression that
/// isn't one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FBase {
    Poly(Poly),
    Expr(Expr),
}

/// A syntactic certificate, not a heuristic polynomial/domain inference.
fn expanded_qq_polynomial(e: &Expr) -> bool {
    fn monomial(e: &Expr) -> bool {
        match e.node() {
            Node::Number(
                crate::number::Number::Integer(_) | crate::number::Number::Rational(_),
            ) => true,
            Node::Symbol(_) => crate::assume::commutes(e),
            Node::Pow([b, p]) if matches!(b.node(), Node::Symbol(_)) => {
                // High powers keep `together`'s sparse common-term extraction
                // before a potentially degree-sized polynomial conversion.
                matches!(p.as_number(), Some(crate::number::Number::Integer(n)) if n.to_i64().is_some_and(|n| (0..=64).contains(&n)))
                    && crate::assume::commutes(b)
            }
            Node::Mul(args) => args.iter().all(monomial),
            _ => false,
        }
    }
    matches!(e.node(), Node::Add(args) if args.iter().all(monomial))
}

fn is_integer_number(e: &Expr) -> bool {
    matches!(e.as_number(), Some(crate::number::Number::Integer(_)))
}

/// `_sorted_factors(factors, method)`.
fn sort_factor_polys(c: &Context, fs: &mut [(Poly, Mult)], sqf: bool) {
    let exp_cmp = |a: &Mult, b: &Mult| match (a.expr(c).as_number(), b.expr(c).as_number()) {
        (Some(x), Some(y)) => x.cmp_value(y),
        _ => Ordering::Equal,
    };
    fs.sort_by(|(p, k), (q, l)| {
        let len = p.rep.len().cmp(&q.rep.len());
        let ngens = p.gens.len().cmp(&q.gens.len());
        let dom = p.dom.name().cmp(&q.dom.name());
        let rep = || cmp_dmp(&p.rep, &q.rep);
        if sqf {
            exp_cmp(k, l).then(len).then(ngens).then(dom).then_with(rep)
        } else {
            len.then(ngens).then(exp_cmp(k, l)).then(dom).then_with(rep)
        }
    });
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolytoolsFactorContext {
    /// `Poly._unify`: both polys over the union of the generators and the
    /// larger domain.
    fn poly_unify(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)>;
    /// `factor(f)`: factor into irreducibles over the rationals.
    fn polytools_factor(&self, e: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// `factor(f, *gens, deep=deep, **args)`.
    fn factor_opts(&self, e: &Expr, opts: &PolyOpts, deep: bool) -> Result<Expr>;
    /// `factor(f, deep=True)`: factor the subexpressions bottom up (keeping
    /// those that factor into a product or power), then the products and
    /// sums left expanded by a larger factorization.
    fn factor_deep(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr>;
    /// `sqf(f)`: the square-free factorization.
    fn sqf(&self, e: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// `sqf(f, *gens, **args)`.
    fn sqf_opts(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr>;
    /// `_generic_factor_list` with its `Poly` factors: `(coeff, fp, fq)`,
    /// the factors of the numerator and (with `frac`; an error otherwise) of
    /// the denominator, each a `Poly` in its own generators.
    #[allow(clippy::type_complexity)]
    fn factor_list_polys(
        &self,
        e: &Expr,
        sqf: bool,
        opts: &PolyOpts,
        frac: bool,
    ) -> Result<(Expr, Vec<(Poly, Mult)>, Vec<(Poly, Mult)>)>;
    /// `factor_list(f)`: `(coeff, [(factor, multiplicity)])`.
    fn factor_list(&self, e: &Expr, gens: &[Expr]) -> Result<(Expr, Vec<(Expr, Mult)>)>;
    /// `factor_list(f, *gens, **args)` (`sqf_list` with `sqf`).
    fn factor_list_opts(
        &self,
        e: &Expr,
        sqf: bool,
        opts: &PolyOpts,
    ) -> Result<(Expr, Vec<(Expr, Mult)>)>;
    /// `sqf_list(f)`.
    fn sqf_list(&self, e: &Expr, gens: &[Expr]) -> Result<(Expr, Vec<(Expr, Mult)>)>;
}

impl PolytoolsFactorContext for crate::Context {
    fn poly_unify(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)> {
        let gens = bela_polys::rings::unify_gens(&f.gens, &g.gens);
        let syms: Vec<Gen> = gens.iter().map(expr_gen).collect();
        let dom = self
            .domain_unify(&f.dom, &g.dom, Some(&syms))
            .map_err(|e| Error::Polynomial(format!("UnificationFailed: {e}")))?;
        let lift = |p: &Poly| -> Result<Poly> {
            let u = p.gens.len() - 1;
            let mut terms = vec![];
            for (m, c) in dmp_to_dict(&p.rep, u) {
                let mut nm = vec![0usize; gens.len()];
                for (j, gn) in p.gens.iter().enumerate() {
                    let i = gens
                        .iter()
                        .position(|x| x == gn)
                        .ok_or_else(|| Error::Polynomial("unable to drop generators".into()))?;
                    nm[i] = m[j];
                }
                terms.push((nm, self.domain_convert(&c, &p.dom, &dom).map_err(poly_err)?));
            }
            Ok(Poly {
                rep: dmp_from_dict(&terms, gens.len() - 1, &dom),
                gens: gens.clone(),
                dom: dom.clone(),
            })
        };
        Ok((lift(f)?, lift(g)?))
    }
    fn polytools_factor(&self, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        self.factor_opts(e, &PolyOpts::with_gens(gens), false)
    }
    fn factor_opts(&self, e: &Expr, opts: &PolyOpts, deep: bool) -> Result<Expr> {
        self.check_owned(e)?;
        // Explicit matrices are containers here, not polynomial generators.
        // Apply the same options (including deep) independently to each entry.
        if let Some(result) = crate::ext::operations::elementwise(self, e, &mut |entry| {
            self.factor_opts(entry, opts, deep)
        }) {
            return result;
        }
        if let Node::Compound(crate::Compound::Ext(h), a) = e.node()
            && h.has(crate::ext::flags::NOT_EXPR)
        {
            let args = a
                .iter()
                .map(|x| self.factor_opts(x, opts, deep))
                .collect::<Result<Vec<_>>>()?;
            return self.rebuild(e.node(), args);
        }
        if deep {
            return self.factor_deep(e, opts);
        }
        if !opts.is_default() {
            return self.factor_plain(e, opts);
        }
        // `factor(deep=True)` factors every subexpression, and the solvers
        // factor the same (sub)expressions again and again (`_tsolve` on
        // each equation it derives).
        crate::build::memo::memoized(&FACTOR_MEMO, 4096, self, e, (), || {
            self.factor_plain(e, opts)
        })
    }
    fn factor_deep(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr> {
        let products = |f: &Expr| matches!(f.node(), Node::Mul(_) | Node::Pow(_));
        let f = self.replace_bottom_up(e, &mut |n| {
            if !crate::build::logic::is_expr(n) || n.args().is_empty() {
                return Ok(None);
            }
            let fac = match self.factor_opts(n, opts, false) {
                Ok(f) => f,
                Err(Error::Polynomial(_)) => return Ok(None),
                Err(e) => return Err(e),
            };
            Ok(products(&fac).then_some(fac))
        })?;
        let mut partials: Vec<(Expr, Expr)> = vec![];
        let muladd =
            crate::traverse::atoms_where(&f, |n| matches!(n.node(), Node::Mul(_) | Node::Add(_)));
        for p in muladd {
            let fac = match self.factor_opts(&p, opts, false) {
                Ok(f) => f,
                Err(Error::Polynomial(_)) => continue,
                Err(e) => return Err(e),
            };
            if products(&fac) && fac != p {
                partials.push((p, fac));
            }
        }
        Ok(self.xreplace_pairs_pub(&f, &partials))
    }
    fn sqf(&self, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        self.sqf_opts(e, &PolyOpts::with_gens(gens))
    }
    fn sqf_opts(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr> {
        self.check_owned(e)?;
        self.symbolic_factor(e, true, opts)
    }
    #[allow(clippy::type_complexity)]
    fn factor_list_polys(
        &self,
        e: &Expr,
        sqf: bool,
        opts: &PolyOpts,
        frac: bool,
    ) -> Result<(Expr, Vec<(Poly, Mult)>, Vec<(Poly, Mult)>)> {
        self.check_owned(e)?;
        let t = self.together_(e);
        let (numer, denom) = self.as_numer_denom(&t);
        let (cp, fp) = self.symbolic_factor_list(&numer, sqf, opts)?;
        let (cq, fq) = self.symbolic_factor_list(&denom, sqf, opts)?;
        if !fq.is_empty() && !frac {
            return Err(Error::Polynomial(format!(
                "a polynomial expected, got {}",
                to_str(e)
            )));
        }
        let expanded = PolyOpts {
            expand: true,
            ..opts.clone()
        };
        let polys = |fs: Vec<(FBase, Mult)>| -> Result<Vec<(Poly, Mult)>> {
            let mut polys = vec![];
            for (f, k) in fs {
                let p = match f {
                    FBase::Poly(p) => p,
                    FBase::Expr(x) => match self.poly_from_expr_opts(&x, &expanded)? {
                        Ok(p) => p,
                        Err(_) => {
                            return Err(Error::Polynomial(format!(
                                "can't construct a polynomial from {}",
                                to_str(&x)
                            )));
                        }
                    },
                };
                polys.push((p, k));
            }
            sort_factor_polys(self, &mut polys, sqf);
            Ok(polys)
        };
        let (fp, fq) = (polys(fp)?, polys(fq)?);
        Ok((self.div_(&cp, &cq), fp, fq))
    }
    fn factor_list(&self, e: &Expr, gens: &[Expr]) -> Result<(Expr, Vec<(Expr, Mult)>)> {
        self.generic_factor_list(e, false, &PolyOpts::with_gens(gens))
    }
    fn factor_list_opts(
        &self,
        e: &Expr,
        sqf: bool,
        opts: &PolyOpts,
    ) -> Result<(Expr, Vec<(Expr, Mult)>)> {
        self.generic_factor_list(e, sqf, opts)
    }
    fn sqf_list(&self, e: &Expr, gens: &[Expr]) -> Result<(Expr, Vec<(Expr, Mult)>)> {
        self.generic_factor_list(e, true, &PolyOpts::with_gens(gens))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolytoolsFactorContextInternal {
    /// `_symbolic_factor_list(expr, opt, method)`.
    fn symbolic_factor_list(
        &self,
        expr: &Expr,
        sqf: bool,
        opts: &PolyOpts,
    ) -> Result<(Expr, Vec<(FBase, Mult)>)>;
    /// `Poly * Poly`, `Poly * Expr` and `Expr * Poly` as SymPy's
    /// `_polifyit` does them.
    fn fbase_mul(&self, a: FBase, b: FBase) -> Result<FBase>;
    /// `Poly.from_expr(g, *gens)`: `None` when `g` doesn't polify.
    fn poly_from_expr_gens(&self, g: &Expr, gens: &[Expr]) -> Result<Option<Poly>>;
    /// `f.mul(g)`: unify the generators and domains, then multiply.
    fn poly_mul(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    fn fbase_expr(&self, f: &FBase) -> Expr;
    /// `_factors_product(factors)`.
    fn factors_product(&self, factors: &[(FBase, Mult)]) -> Expr;
    /// `_symbolic_factor(expr, opt, method)`.
    fn symbolic_factor(&self, e: &Expr, sqf: bool, opts: &PolyOpts) -> Result<Expr>;
    /// `factor(f)` with the given options, uncached.
    fn factor_plain(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr>;
    /// `_generic_factor_list(expr, gens, args, method)`: `(coeff, factors)`.
    fn generic_factor_list(
        &self,
        e: &Expr,
        sqf: bool,
        opts: &PolyOpts,
    ) -> Result<(Expr, Vec<(Expr, Mult)>)>;
}

impl PolytoolsFactorContextInternal for crate::Context {
    fn symbolic_factor_list(
        &self,
        expr: &Expr,
        sqf: bool,
        opts: &PolyOpts,
    ) -> Result<(Expr, Vec<(FBase, Mult)>)> {
        let mut coeff = self.one();
        let mut factors: Vec<(FBase, Mult)> = vec![];
        // `i._eval_factor()` for each factor that has it (a Sum).
        let mut args = Vec::new();
        for i in self.make_mul_args(expr) {
            args.push(
                if crate::build::concrete::is_sum(&i) || crate::integration::is_integral(&i) {
                    self.sum_eval_factor(&i)?
                } else {
                    i
                },
            );
        }
        for arg in args {
            let is_number_class = |e: &Expr| Coeff::of(e).is_some_and(|c| c.is_number_class());
            let (base, exp) = if is_number_class(&arg) || self.pure_complex(&arg).is_some() {
                coeff = self.py_mul(&coeff, &arg)?;
                continue;
            } else if let Node::Pow([b, e]) = arg.node() {
                if matches!(b.node(), Node::Special(Special::E)) {
                    (arg.clone(), self.one())
                } else {
                    if is_number_class(b) && is_number_class(e) {
                        coeff = self.py_mul(&coeff, &arg)?;
                        continue;
                    }
                    if is_number_class(b) {
                        factors.push((FBase::Expr(b.clone()), Mult::Ex(e.clone())));
                        continue;
                    }
                    (b.clone(), e.clone())
                }
            } else {
                (arg.clone(), self.one())
            };
            let poly = match self.poly_from_expr_opts(&base, opts)? {
                Err(failed) => {
                    factors.push((FBase::Expr(failed.expr), Mult::Ex(exp)));
                    continue;
                }
                Ok(p) => p,
            };
            let (c, fs) = if sqf {
                self.poly_sqf_list(&poly)?
            } else {
                self.poly_factor_list(&poly)?
            };
            let mut fs: Vec<(FBase, Mult)> = fs
                .into_iter()
                .map(|(f, k)| (FBase::Poly(f), Mult::Py(k as i64)))
                .collect();
            if !c.is_one() {
                if is_integer_number(&exp) {
                    coeff = self.mul_(vec![coeff, self.pow_(&c, &exp)]);
                } else if crate::assume::ask(&c, crate::assume::Fact::Positive) == Some(true) {
                    factors.push((FBase::Expr(c), Mult::Ex(exp.clone())));
                } else {
                    fs.push((FBase::Expr(c), Mult::Ex(self.one())));
                }
            }
            if exp.is_one() {
                factors.extend(fs);
            } else if crate::assume::ask(&exp, crate::assume::Fact::Integer) == Some(true) {
                factors.extend(
                    fs.into_iter()
                        .map(|(f, k)| (f, Mult::Ex(self.mul_(vec![k.expr(self), exp.clone()])))),
                );
            } else {
                let mut other = vec![];
                for (f, k) in fs {
                    let fe = self.fbase_expr(&f);
                    if crate::assume::ask(&fe, crate::assume::Fact::Positive) == Some(true) {
                        factors.push((f, Mult::Ex(self.mul_(vec![k.expr(self), exp.clone()]))));
                    } else {
                        other.push((f, k));
                    }
                }
                factors.push((FBase::Expr(self.factors_product(&other)), Mult::Ex(exp)));
            }
        }
        if sqf {
            // `reduce(mul, ...)` over each multiplicity, in the order of a
            // Python set of the multiplicities (first occurrence kept).
            let mut ks: Vec<Mult> = vec![];
            for (_, k) in &factors {
                if !ks.iter().any(|m| m.same(k, self)) {
                    ks.push(k.clone());
                }
            }
            factors = ks
                .into_iter()
                .map(|k| -> Result<(FBase, Mult)> {
                    let mut it = factors
                        .iter()
                        .filter(|(_, i)| i.same(&k, self))
                        .map(|(f, _)| f.clone());
                    let first = it.next().unwrap();
                    let prod = it.try_fold(first, |a, b| self.fbase_mul(a, b))?;
                    Ok((prod, k))
                })
                .collect::<Result<_>>()?;
        }
        // `rv = defaultdict(int); rv[k] += v`
        let mut rv: Vec<(FBase, Mult)> = vec![];
        for (f, k) in factors {
            match rv.iter_mut().find(|(g, _)| *g == f) {
                Some(slot) => slot.1 = slot.1.add(&k, self),
                None => rv.push((f, k)),
            }
        }
        if sqf
            && matches!(expr.node(), Node::Mul(_))
            && matches!(&opts.domain, Some(bela_polys::domain::Dom::FF(_)))
            && let Some((FBase::Poly(first), _)) = rv.first()
            && first.gens.len() == 1
            && rv.iter().all(
                |(f, _)| matches!(f, FBase::Poly(p) if p.gens == first.gens && p.dom == first.dom),
            )
        {
            // Distinct characteristic-zero factors can coincide in GF(p).
            // Once grouped by multiplicity, their unweighted product must
            // still be square-free; otherwise decompose the polynomial as a
            // whole. This preserves the usual spelling for valid results.
            let k = &first.dom;
            let mut product = vec![k.one()];
            for (f, _) in &rv {
                let FBase::Poly(p) = f else { unreachable!() };
                product = bela_polys::densearith::dup_mul(&product, p.rep.leaf(), k);
            }
            let part = bela_polys::sqfreetools::dup_sqf_part(&product, k).map_err(poly_err)?;
            if part.len() < product.len()
                && let Ok(poly) = self.poly_from_expr_opts(expr, opts)?
            {
                let (c, fs) = self.poly_sqf_list(&poly)?;
                return Ok((
                    c,
                    fs.into_iter()
                        .map(|(p, e)| (FBase::Poly(p), Mult::Py(e as i64)))
                        .collect(),
                ));
            }
        }
        Ok((coeff, rv))
    }
    fn fbase_mul(&self, a: FBase, b: FBase) -> Result<FBase> {
        Ok(match (a, b) {
            (FBase::Poly(f), FBase::Poly(g)) => FBase::Poly(self.poly_mul(&f, &g)?),
            (FBase::Poly(f), FBase::Expr(g)) | (FBase::Expr(g), FBase::Poly(f)) => {
                match self.poly_from_expr_gens(&g, &f.gens) {
                    Ok(Some(gp)) => FBase::Poly(self.poly_mul(&f, &gp)?),
                    _ => FBase::Expr(self.mul_(vec![self.poly_as_expr(&f), g])),
                }
            }
            (FBase::Expr(f), FBase::Expr(g)) => FBase::Expr(self.mul_(vec![f, g])),
        })
    }
    fn poly_from_expr_gens(&self, g: &Expr, gens: &[Expr]) -> Result<Option<Poly>> {
        Ok(self.poly_from_expr(g, gens)?.ok())
    }
    fn poly_mul(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (f, g) = self.poly_unify(f, g)?;
        let u = f.gens.len() - 1;
        let rep = bela_polys::densearith::dmp_mul(&f.rep, &g.rep, u, &f.dom);
        Ok(Poly { rep, ..f })
    }
    fn fbase_expr(&self, f: &FBase) -> Expr {
        match f {
            FBase::Poly(p) => self.poly_as_expr(p),
            FBase::Expr(e) => e.clone(),
        }
    }
    fn factors_product(&self, factors: &[(FBase, Mult)]) -> Expr {
        let terms = factors
            .iter()
            .map(|(f, k)| self.pow_(&self.fbase_expr(f), &k.expr(self)))
            .collect();
        self.mul_(terms)
    }
    fn symbolic_factor(&self, e: &Expr, sqf: bool, opts: &PolyOpts) -> Result<Expr> {
        if not_an_expr(e) {
            let args = e
                .args()
                .iter()
                .map(|a| self.symbolic_factor(a, sqf, opts))
                .collect::<Result<Vec<_>>>()?;
            return self.rebuild(e.node(), args);
        }
        if !sqf && (crate::build::concrete::is_sum(e) || crate::integration::is_integral(e)) {
            // AddWithLimits._eval_factor
            return self.sum_eval_factor(e);
        }
        // An expanded polynomial over QQ has no denominators to combine.
        // `together` otherwise extracts term gcds and rebuilds every term
        // before the polynomial parser does the same work a second time.
        let t = if !sqf && opts.is_default() && expanded_qq_polynomial(e) {
            e.clone()
        } else {
            self.together_full(e, false, opts.fraction)
        };
        let (coeff, factors) = self.symbolic_factor_list(&t, sqf, opts)?;
        Ok(self.keep_coeff(&coeff, &self.factors_product(&factors)))
    }
    fn factor_plain(&self, e: &Expr, opts: &PolyOpts) -> Result<Expr> {
        match self.symbolic_factor(e, false, opts) {
            Err(Error::Polynomial(m)) if is_polynomial_error(&m) && !crate::assume::commutes(e) => {
                crate::ext::simplify::factor_nc(self, e)
            }
            r => r,
        }
    }
    fn generic_factor_list(
        &self,
        e: &Expr,
        sqf: bool,
        opts: &PolyOpts,
    ) -> Result<(Expr, Vec<(Expr, Mult)>)> {
        let (c, fp, _) = self.factor_list_polys(e, sqf, opts, false)?;
        let fp = fp
            .into_iter()
            .map(|(p, k)| (self.poly_as_expr(&p), k))
            .collect();
        Ok((c, fp))
    }
}
