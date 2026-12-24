use super::*;
use super::hidden_zeros::HiddenZerosContext as _;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyGcdContext {
    /// `gcd(f, g)`.
    fn poly_gcd(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// `gcd(f, g, *gens, **args)`.
    fn poly_gcd_opts(&self, f: &Expr, g: &Expr, opts: &PolyOpts) -> Result<Expr>;
    /// `lcm(f, g)`.
    fn poly_lcm(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// `lcm(f, g, *gens, **args)`.
    fn poly_lcm_opts(&self, f: &Expr, g: &Expr, opts: &PolyOpts) -> Result<Expr>;
    /// `gcd_list`'s `try_non_polynomial_gcd` (`lcm_list`'s
    /// `try_non_polynomial_lcm`): the gcd (lcm) of numbers whose domain is
    /// numerical (`ZZ`, `QQ`, the Gaussian domains, `RR`, `CC`), as the
    /// domain computes it; `None` for other sequences.
    fn numeric_gcd_list(&self, seq: &[Expr], gcd: bool) -> Result<Option<Expr>>;
    /// `gcd_list`/`lcm_list`'s shortcut for irrational algebraic numbers
    /// with rational ratios to the last: `abs(a/lcm(numerators))` or
    /// `a*lcm(denominators)`.
    fn algebraic_gcd_list_shortcut(&self, seq: &[Expr], gcd: bool) -> Result<Option<Expr>>;
}

/// Both without the terms whose coefficients vanish, if there are any.
fn without_hidden_terms(
    c: &crate::Context,
    f: &Expr,
    g: &Expr,
    p: &super::Poly,
) -> Result<Option<(Expr, Expr)>> {
    use super::hidden_zeros::{may_be_related, may_hide_zeros};
    if !may_be_related(&p.gens) && !may_hide_zeros(&p.dom) {
        return Ok(None);
    }
    let there = (
        c.without_hidden_terms(f, &p.gens)?,
        c.without_hidden_terms(g, &p.gens)?,
    );
    Ok((there.0 != *f || there.1 != *g).then_some(there))
}

impl PolyGcdContext for crate::Context {
    fn poly_gcd(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr> {
        self.poly_gcd_opts(f, g, &PolyOpts::with_gens(gens))
    }
    fn poly_gcd_opts(&self, f: &Expr, g: &Expr, opts: &PolyOpts) -> Result<Expr> {
        self.check_owned(f)?;
        self.check_owned(g)?;
        if opts.is_default()
            && let Some(h) = sparse_integer_gcd(self, f, g)?
        {
            return Ok(h);
        }
        match self.parallel_poly_from_expr_opts(&[f.clone(), g.clone()], opts)? {
            Err(_) => {
                let (dom, ab) = self.construct_domain(&[self.expand_(f), self.expand_(g)])?;
                Ok(coef_to_expr(self, &dom.gcd(&ab[0], &ab[1])))
            }
            Ok(ps) => {
                if let Some((f, g)) = without_hidden_terms(self, f, g, &ps[0])? {
                    return self.poly_gcd_opts(&f, &g, opts);
                }
                if let Some(r) = self.algebraic_gcd_shortcut(f, g, true) {
                    return Ok(r);
                }
                if let Some(h) = self.gcd_with_hidden_zeros(f, g, &ps, true)? {
                    return Ok(h);
                }
                let u = ps[0].gens.len() - 1;
                let h = eu::dmp_gcd(&ps[0].rep, &ps[1].rep, u, &ps[0].dom).map_err(poly_err)?;
                Ok(self.poly_as_expr(&self.poly_per(&ps[0], h)))
            }
        }
    }
    fn poly_lcm(&self, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr> {
        self.poly_lcm_opts(f, g, &PolyOpts::with_gens(gens))
    }
    fn poly_lcm_opts(&self, f: &Expr, g: &Expr, opts: &PolyOpts) -> Result<Expr> {
        self.check_owned(f)?;
        self.check_owned(g)?;
        match self.parallel_poly_from_expr_opts(&[f.clone(), g.clone()], opts)? {
            Err(_) => {
                let (dom, ab) = self.construct_domain(&[self.expand_(f), self.expand_(g)])?;
                Ok(coef_to_expr(self, &dom.lcm(&ab[0], &ab[1])))
            }
            Ok(ps) => {
                if let Some((f, g)) = without_hidden_terms(self, f, g, &ps[0])? {
                    return self.poly_lcm_opts(&f, &g, opts);
                }
                if let Some(r) = self.algebraic_gcd_shortcut(f, g, false) {
                    return Ok(r);
                }
                if let Some(h) = self.gcd_with_hidden_zeros(f, g, &ps, false)? {
                    return Ok(h);
                }
                let u = ps[0].gens.len() - 1;
                let h = eu::dmp_lcm(&ps[0].rep, &ps[1].rep, u, &ps[0].dom).map_err(poly_err)?;
                Ok(self.poly_as_expr(&self.poly_per(&ps[0], h)))
            }
        }
    }
    fn numeric_gcd_list(&self, seq: &[Expr], gcd: bool) -> Result<Option<Expr>> {
        if seq.is_empty() {
            return Ok(None);
        }
        let Ok((dom, nums)) = self.construct_domain(seq) else {
            return Ok(None);
        };
        if !dom.is_numerical() {
            return Ok(None);
        }
        let mut r = nums[0].clone();
        for n in &nums[1..] {
            r = if gcd {
                dom.try_gcd(&r, n).map_err(poly_err)?
            } else {
                dom.try_lcm(&r, n).map_err(poly_err)?
            };
            if gcd && dom.is_one(&r) {
                break;
            }
        }
        Ok(Some(coef::coef_to_expr(self, &r)))
    }
    fn algebraic_gcd_list_shortcut(&self, seq: &[Expr], gcd: bool) -> Result<Option<Expr>> {
        use crate::assume::{Fact, ask};
        let alg_irr = |x: &Expr| {
            ask(x, Fact::Algebraic) == Some(true) && ask(x, Fact::Irrational) == Some(true)
        };
        if seq.len() < 2 || !seq.iter().all(alg_irr) {
            return Ok(None);
        }
        let a = seq.last().unwrap();
        let mut lst = vec![];
        for elt in &seq[..seq.len() - 1] {
            lst.push(self.ratsimp(&self.div_(a, elt))?);
        }
        if !lst.iter().all(|f| ask(f, Fact::Rational) == Some(true)) {
            return Ok(None);
        }
        let mut lc = self.one();
        for frc in &lst {
            let (n, d) = self.as_numer_denom(frc);
            lc = self.poly_lcm(&lc, if gcd { &n } else { &d }, &[])?;
        }
        Ok(Some(if gcd {
            self.func_(crate::Func::Abs, vec![self.div_(a, &lc)])
        } else {
            self.mul_(vec![a.clone(), lc])
        }))
    }
}

/// Keep large expanded integer polynomials sparse through the certificate.
/// The ordinary Poly path constructs and repeatedly traverses dense boxes
/// before it reaches its own coprimality test.
fn sparse_integer_gcd(c: &Context, f: &Expr, g: &Expr) -> Result<Option<Expr>> {
    if f.args().len().max(g.args().len()) < 24 {
        return Ok(None);
    }
    let exprs = [c.expand_raising(f)?, c.expand_raising(g)?];
    let (reps, gens) = c.dicts_opts(&exprs, &PolyOpts::default())?;
    if gens.len() < 4
        || gens
            .iter()
            .any(|e| !matches!(e.node(), Node::Symbol(_)) || e.maybe_nc())
    {
        return Ok(None);
    }
    c.poly_nc_exprs(&exprs)?;
    if reps.iter().flatten().any(|(m, e)| {
        !matches!(e.as_number(), Some(Number::Integer(_))) || !m.iter().all(monom_exponent_fits)
    }) {
        return Ok(None);
    }
    let ring = PolyRing::new(gens.iter().map(expr_gen).collect(), Dom::ZZ);
    let make = |terms: &Vec<(Vec<Integer>, Expr)>| {
        SPoly::from_terms(
            &ring,
            terms.iter().map(|(m, e)| {
                let Some(Number::Integer(n)) = e.as_number() else {
                    unreachable!("checked coefficient")
                };
                (monom_usize(m), Coef::Int(n.to_big()))
            }),
        )
    };
    let (a, b) = (make(&reps[0]), make(&reps[1]));
    let Some(h) = a.gcd_certified_zz(&b).map_err(poly_err)? else {
        return Ok(None);
    };
    Ok(Some(coef_to_expr(c, &Coef::Poly(std::sync::Arc::new(h)))))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolyGcdContextInternal {
    /// `gcd`/`lcm`'s shortcut for two irrational algebraic numbers with a
    /// rational ratio.
    fn algebraic_gcd_shortcut(&self, a: &Expr, b: &Expr, gcd: bool) -> Option<Expr>;
}

impl PolyGcdContextInternal for crate::Context {
    fn algebraic_gcd_shortcut(&self, a: &Expr, b: &Expr, gcd: bool) -> Option<Expr> {
        use crate::assume::{Fact, ask};
        let alg_irr = |x: &Expr| {
            ask(x, Fact::Algebraic) == Some(true) && ask(x, Fact::Irrational) == Some(true)
        };
        if !(alg_irr(a) && alg_irr(b)) {
            return None;
        }
        let frc = self.ratsimp(&self.div_(a, b)).ok()?;
        if ask(&frc, Fact::Rational) != Some(true) {
            return None;
        }
        let (n, d) = self.as_numer_denom(&frc);
        Some(if gcd {
            self.func_(crate::Func::Abs, vec![self.div_(a, &n)])
        } else {
            self.mul_(vec![a.clone(), d])
        })
    }
}
