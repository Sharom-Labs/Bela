//! Bronstein's full partial fraction decomposition: `apart_list` (the
//! structured result), `apart_list_full_decomposition` and
//! `assemble_partfrac_list` (back to an expression, with a `RootSum` for
//! each irreducible denominator).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::error::Error;
use crate::expr::Expr;
use crate::function::FunctionHead;
use crate::options::PolyOpts;
use crate::poly::Poly;

/// The roots summed over in a term of `apart_list`'s result: those of a
/// polynomial, or (as `assemble_partfrac_list` also takes them) a list.
#[derive(Clone, Debug)]
pub enum PartfracRoots {
    Poly(Poly),
    Roots(Vec<Expr>),
}

/// A term `(r, numer, denom, exponent)`: the sum over the roots `a` of
/// `r` of `numer(a) / denom(a)**exponent`.
#[derive(Clone, Debug)]
pub struct PartfracTerm {
    pub roots: PartfracRoots,
    pub numer: Expr,
    pub denom: Expr,
    pub exponent: Expr,
}

/// `apart_list`'s result: `(common, polypart, rationalpart)`, or an atom
/// as it is.
#[derive(Clone, Debug)]
pub enum PartfracList {
    Atom(Expr),
    List(Expr, Poly, Vec<PartfracTerm>),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PartfracFullContext {
    /// `apart_list(f, x, dummies, **options)`, `opts` with SymPy's defaults
    /// set; `dummies` gives the generator of each root polynomial.
    fn apart_list(
        &self,
        f: &Expr,
        x: Option<&Expr>,
        dummies: &mut dyn FnMut() -> Result<Expr>,
        opts: &PolyOpts,
    ) -> Result<PartfracList>;
    /// `apart_full_decomposition(P, Q)`: `apart_list(P/Q, P.gens[0])`
    /// assembled, the roots' generator one `Dummy('w')`.
    fn apart_full_decomposition(&self, p: &Poly, q: &Poly) -> Result<Expr>;
    /// `apart_list_full_decomposition(P, Q, dummygen)`.
    fn apart_list_full_decomposition(
        &self,
        p_orig: &Poly,
        q_orig: &Poly,
        dummies: &mut dyn FnMut() -> Result<Expr>,
    ) -> Result<Vec<PartfracTerm>>;
    /// `assemble_partfrac_list(partial_list)`.
    fn assemble_partfrac_list(&self, list: &PartfracList) -> Result<Expr>;
}

impl PartfracFullContext for crate::Context {
    fn apart_list(
        &self,
        f: &Expr,
        x: Option<&Expr>,
        dummies: &mut dyn FnMut() -> Result<Expr>,
        opts: &PolyOpts,
    ) -> Result<PartfracList> {
        self.check_owned(f)?;
        if f.args().is_empty() {
            return Ok(PartfracList::Atom(f.clone()));
        }
        let (p, q) = self.as_numer_denom(f);
        let opts = PolyOpts {
            gens: x.into_iter().cloned().collect(),
            ..opts.clone()
        };
        let ps = match self.parallel_poly_from_expr_opts(&[p, q], &opts)? {
            Ok(ps) => ps,
            Err(failed) => {
                return Err(Error::Polynomial(format!(
                    "PolificationFailed: can't construct a polynomial from {}",
                    crate::display::to_str(&failed.expr)
                )));
            }
        };
        if ps[0].gens.len() > 1 {
            return Err(Error::NotImplemented(
                "multivariate partial fraction decomposition".into(),
            ));
        }
        let (common, pp, qq) = self.poly_cancel_pair(&ps[0], &ps[1])?;
        let (poly, pp) = self.poly_div(&pp, &qq)?;
        let (pp, qq) = self.rat_clear_denoms(&pp, &qq)?;
        let rational = self.apart_list_full_decomposition(&pp, &qq, dummies)?;
        Ok(PartfracList::List(common, poly, rational))
    }
    fn apart_full_decomposition(&self, p: &Poly, q: &Poly) -> Result<Expr> {
        let f = self.div_(&self.poly_as_expr(p), &self.poly_as_expr(q));
        let w = self.dummy(Some("w"), &[], None)?;
        let mut dummies = || Ok(w.clone());
        let opts = super::apart_default_opts();
        let list = self.apart_list(&f, Some(&p.gens[0]), &mut dummies, &opts)?;
        self.assemble_partfrac_list(&list)
    }
    fn apart_list_full_decomposition(
        &self,
        p_orig: &Poly,
        q_orig: &Poly,
        dummies: &mut dyn FnMut() -> Result<Expr>,
    ) -> Result<Vec<PartfracTerm>> {
        let x = p_orig.gens[0].clone();
        let gens = std::slice::from_ref(&x);
        let mut big_u: Vec<Expr> = vec![];
        let u = self.apply(&FunctionHead::undefined("u", &[])?, gens)?;
        let a = self.dummy(Some("a"), &[], None)?;
        let mut partial = vec![];
        // `e.diff(x, n)`
        let diff_n = |e: &Expr, n: usize| -> Result<Expr> {
            if n == 0 {
                return Ok(e.clone());
            }
            self.derivative(e, &[(x.clone(), self.int(n as i64))], true)
        };
        for (d, n) in self.poly_sqf_list_include(q_orig, true)? {
            let b = self.poly_as_expr(&d);
            big_u.push(diff_n(&u, n - 1)?);
            let dn = self.poly_pow(&d, n);
            let quo = self.poly_quo(q_orig, &dn)?;
            let h = self.cancel(
                &self.div_(&self.poly_as_expr(p_orig), &self.poly_as_expr(&quo)),
                &[],
            )?;
            let h = self.div_(&h, &self.pow_(&u, &self.int(n as i64)));
            let mut hs = vec![h];
            for j in 1..n {
                let next = diff_n(hs.last().unwrap(), 1)?;
                hs.push(self.div_(&next, &self.int(j as i64)));
            }
            let mut subs = vec![];
            for j in 1..=n {
                subs.push((
                    big_u[j - 1].clone(),
                    self.div_(&diff_n(&b, j)?, &self.int(j as i64)),
                ));
            }
            for (j, hj) in hs.iter().enumerate() {
                let (mut pe, mut qe) = self.as_numer_denom(&self.cancel(hj, &[])?);
                for i in 0..=j {
                    let (old, new) = &subs[j - i];
                    pe = self.subs(&pe, old, new)?;
                }
                qe = self.subs(&qe, &subs[0].0, &subs[0].1)?;
                let pp = self.poly_new(&pe, gens, None)?;
                let qp = self.poly_new(&qe, gens, None)?;
                let g = self.poly_gcd2(&pp, &d)?;
                let dd = self.poly_quo(&d, &g)?;
                let (bb, g) = self.poly_half_gcdex(&qp, &dd)?;
                let bq = self.poly_quo(&bb, &g)?;
                let b2 = self.poly_rem(&self.poly_mul2(&pp, &bq)?, &dd)?;
                // `D.subs(x, next(dummygen))`: the poly in a new generator.
                let dw = Poly {
                    gens: vec![dummies()?],
                    ..dd
                };
                let numer = self.lambda1(&a, &self.subs(&self.poly_as_expr(&b2), &x, &a)?)?;
                let denom = self.lambda1(&a, &self.sub_(&x, &a))?;
                partial.push(PartfracTerm {
                    roots: PartfracRoots::Poly(dw),
                    numer,
                    denom,
                    exponent: self.int((n - j) as i64),
                });
            }
        }
        Ok(partial)
    }
    fn assemble_partfrac_list(&self, list: &PartfracList) -> Result<Expr> {
        let PartfracList::List(common, polypart, terms) = list else {
            return Err(Error::Type("'Expr' object is not subscriptable".into()));
        };
        let mut pfd = self.poly_as_expr(polypart);
        for t in terms {
            match &t.roots {
                PartfracRoots::Poly(r) => {
                    let an = self.lambda_variables(&t.numer)?;
                    let nu = self.lambda_expr(&t.numer)?;
                    let ad = self.lambda_variables(&t.denom)?;
                    let de = self.lambda_expr(&t.denom)?;
                    let (Some(a0), Some(n0)) = (ad.first(), an.first()) else {
                        return Err(Error::Index("tuple index out of range".into()));
                    };
                    let de = self.subs(&de, a0, n0)?;
                    let body = self.div_(&nu, &self.pow_(&de, &t.exponent));
                    let func = self.lambda_new(&self.tuple_(an.clone()), &body)?;
                    let rs = self.rootsum_new(
                        &self.poly_as_expr(r),
                        Some(&func),
                        Some(&r.gens[0]),
                        false,
                        false,
                        false,
                    )?;
                    pfd = self.add_(vec![pfd, rs]);
                }
                PartfracRoots::Roots(roots) => {
                    for root in roots {
                        let nf = self.lambda_call1(&t.numer, root)?;
                        let df = self.lambda_call1(&t.denom, root)?;
                        let term = self.div_(&nf, &self.pow_(&df, &t.exponent));
                        pfd = self.add_(vec![pfd, term]);
                    }
                }
            }
        }
        Ok(self.mul_(vec![common.clone(), pfd]))
    }
}
