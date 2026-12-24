use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiDomainConversionContext {
    /// The domain a [`DomainSpec`] names.
    fn domain_of(&self, spec: &DomainSpec) -> Dom;
    /// `K.convert(a)` for an expression (not an existing domain element).
    /// EXRAW already regards every Expr as its dtype; other domains reject
    /// the four non-coefficient atoms before calling from_sympy.
    fn domain_convert_expr(&self, a: &Expr, k: &Dom) -> Result<Coef>;
    /// `K.from_sympy(a)`.
    fn sympy_to_coef(&self, a: &Expr, k: &Dom) -> Result<Coef>;
    /// The poly over another domain (`Poly.set_domain`).
    fn poly_set_domain(&self, f: &Poly, dom: &Dom) -> Result<Poly>;
}

impl PolyApiDomainConversionContext for crate::Context {
    fn domain_of(&self, spec: &DomainSpec) -> Dom {
        match spec {
            DomainSpec::Ground(g) => g.dom(),
            DomainSpec::EX => self.ex_domain(),
            DomainSpec::Poly(g, gens) => {
                Dom::Poly(PolyRing::new(gens.iter().map(expr_gen).collect(), g.dom()))
            }
            DomainSpec::Frac(g, gens) => {
                Dom::Frac(PolyRing::new(gens.iter().map(expr_gen).collect(), g.dom()))
            }
        }
    }
    fn domain_convert_expr(&self, a: &Expr, k: &Dom) -> Result<Coef> {
        if !matches!(k, Dom::EXRAW(_))
            && matches!(
                a.node(),
                Node::Special(
                    crate::expr::Special::NaN
                        | crate::expr::Special::Infinity
                        | crate::expr::Special::NegativeInfinity
                        | crate::expr::Special::ComplexInfinity
                )
            )
        {
            return Err(coerce(format!(
                "{} is not in any domain",
                crate::display::to_str(a)
            )));
        }
        // Domain.convert recognizes Rational's source domain before
        // from_sympy. Composite domains must not rebuild it as a ring
        // expression (which changes both conversion and failure type).
        if matches!(k, Dom::Poly(_) | Dom::Frac(_)) {
            if let Some(Number::Rational(r)) = a.as_number() {
                return self.domain_convert(&Coef::Rat(num_rational::BigRational::new(r.numer().to_big(), r.denom().to_big())), &Dom::QQ, k)
                    .map_err(|error| match error {
                        PolyError::Other(ref message) if message.starts_with("can't convert ") =>
                            coerce(format!("Cannot convert {} of type <class 'sympy.core.numbers.Rational'> to {}",
                                crate::display::to_str(a), k.name())),
                        error => poly_err(error),
                    });
            }
        }
        // `Domain.convert` catches `from_sympy`'s TypeError/ValueError: the
        // ring's and field's `from_expr` raise ValueError when the
        // expression has no conversion, and convert then raises
        // CoercionFailed naming the element and its type.
        if matches!(k, Dom::Poly(_) | Dom::Frac(_)) {
            return self.sympy_to_coef(a, k).map_err(|error| match error {
                Error::Polynomial(ref m)
                    if m.starts_with("CoercionFailed: ")
                        || m.starts_with("expected an expression convertible to ") =>
                {
                    coerce(format!(
                        "Cannot convert {} of type {} to {}",
                        crate::display::to_str(a),
                        sympy_type_repr(a),
                        k.name()
                    ))
                }
                error => error,
            });
        }
        self.sympy_to_coef(a, k)
    }
    fn sympy_to_coef(&self, a: &Expr, k: &Dom) -> Result<Coef> {
        match k {
            Dom::ZZ => match a.as_number() {
                Some(Number::Integer(_)) => expr_to_coef(a, k),
                // `int_valued(a)`: a Float with an integer value.
                Some(Number::Float(f))
                    if bela_mp::mpf::to_rational(f.mpf()).is_ok_and(|(_, d)| d == 1.into()) =>
                {
                    let (n, _) = bela_mp::mpf::to_rational(f.mpf()).unwrap();
                    Ok(Coef::Int(n))
                }
                _ => Err(coerce(format!(
                    "expected an integer, got {}",
                    crate::display::to_str(a)
                ))),
            },
            Dom::QQ => match a.as_number() {
                Some(Number::Integer(_) | Number::Rational(_)) => expr_to_coef(a, k),
                // `MPQ(*map(int, RR.to_rational(a)))`: the value limited to
                // the denominators of a field with the Float's precision, or
                // of the 53-bit `RR` if that has more.
                Some(Number::Float(f)) => {
                    let (n, d) = bela_polys::floats::to_rational(
                        f.mpf(),
                        &bela_polys::floats::max_denom(f.prec().max(53)),
                        true,
                    )
                    .map_err(poly_err)?;
                    Ok(Coef::Rat(num_rational::BigRational::new(n, d)))
                }
                _ => Err(coerce(format!(
                    "expected `Rational` object, got {}",
                    crate::display::to_str(a)
                ))),
            },
            Dom::EX(_) | Dom::EXRAW(_) => expr_to_coef(a, k),
            // `FiniteField.from_sympy`: an integer, reduced.
            Dom::FF(f) => match self.sympy_to_coef(a, &Dom::ZZ)? {
                Coef::Int(n) => Ok(Coef::Mod(f.reduce(&n))),
                _ => unreachable!("an integer"),
            },
            // `AlgebraicField.from_sympy`: a rational, else the element of
            // the field the expression is.
            Dom::Alg(f) => match self.sympy_to_coef(a, &Dom::QQ) {
                Ok(Coef::Rat(r)) => Ok(Coef::Alg(Arc::new(bela_polys::anp::AlgDom::from_rat(r)))),
                _ => crate::domains::alg_from_sympy(self, a, f).ok_or_else(|| {
                    coerce(format!(
                        "{} is not a valid algebraic number in {}",
                        crate::display::to_str(a),
                        f.name
                    ))
                }),
            },
            // Explicit field conversion still raises the original mpf
            // TypeError for nonfinite numeric components. Do not turn it
            // into the CoercionFailed used for symbolic non-numbers.
            Dom::RR(_)
                if matches!(
                    a.node(),
                    crate::Node::Special(
                        crate::Special::Infinity
                            | crate::Special::NegativeInfinity
                            | crate::Special::NaN
                    )
                ) =>
            {
                expr_to_coef(a, k)
            }
            Dom::CC(_)
                if super::super::poly::nonfinite_coefficient(a)
                    || self.pure_complex(a).is_some_and(|(re, im)| {
                        super::super::poly::nonfinite_coefficient(&re.expr(self))
                            || super::super::poly::nonfinite_coefficient(&im.expr(self))
                    }) =>
            {
                expr_to_coef(a, k)
            }
            Dom::RR(p) => super::super::poly::float_from_sympy(a, *p, false).ok_or_else(|| {
                coerce(format!(
                    "expected real number, got {}",
                    crate::display::to_str(a)
                ))
            }),
            Dom::CC(p) => super::super::poly::float_from_sympy(a, *p, true).ok_or_else(|| {
                coerce(format!(
                    "expected complex number, got {}",
                    crate::display::to_str(a)
                ))
            }),
            // `GaussianDomain.from_sympy`: a + b*I with numbers a, b.
            Dom::ZZ_I | Dom::QQ_I => {
                let base = if *k == Dom::ZZ_I { Dom::ZZ } else { Dom::QQ };
                let (x, y) = match a.as_number() {
                    Some(_) => (a.clone(), self.zero()),
                    None => match self.pure_complex(a) {
                        Some((x, y)) => (x.expr(self), y.expr(self)),
                        None => {
                            return Err(coerce(format!(
                                "{} is not Gaussian",
                                crate::display::to_str(a)
                            )));
                        }
                    },
                };
                self.sympy_to_coef(&x, &base)?;
                self.sympy_to_coef(&y, &base)?;
                let i = self.special(crate::Special::ImaginaryUnit);
                expr_to_coef(&self.add_(vec![x, self.mul_(vec![i, y])]), k)
            }
            Dom::Poly(r) => self
                .ring_from_expr(a, r)
                .map(|p| Coef::Poly(Arc::new(p)))
                .or_else(|error| match self.sparse_ring_coefficient(a, r) {
                    Ok(value) if bela_polys::domain::wide::is_wide(&value) => Ok(value),
                    _ => Err(error),
                }),
            Dom::Frac(r) => self
                .field_from_expr(a, r)
                .map(|f| Coef::Frac(Arc::new(f)))
                .or_else(|error| {
                    let (n, d) = self.as_numer_denom(a);
                    let result = (|| {
                        let n = self.sparse_ring_coefficient(&n, r)?;
                        let d = self.sparse_ring_coefficient(&d, r)?;
                        // Do not broaden ordinary conversion semantics: some
                        // rejected exponential generators are source errors.
                        if !bela_polys::domain::wide::is_wide(&n)
                            && !bela_polys::domain::wide::is_wide(&d)
                        {
                            return Err(Error::Polynomial(String::new()));
                        }
                        bela_polys::domain::wide::fraction_from_polynomials(n, d).map_err(poly_err)
                    })();
                    result.map_err(|_| error)
                }),
            // `FiniteExtension.from_sympy`: `K.ring.convert(a) % K.mod`.
            Dom::FinExt(e) => {
                let ring = PolyRing::new(vec![e.symbol.clone()], e.dom.clone());
                let p = Coef::Poly(Arc::new(self.ring_from_expr(a, &ring)?));
                bela_polys::finext::convert_into(e, &p, &Dom::Poly(ring)).map_err(poly_err)
            }
            Dom::Agca(r) => crate::bridge::agca_from_sympy(a, k, r).map_err(poly_err),
        }
    }
    fn poly_set_domain(&self, f: &Poly, dom: &Dom) -> Result<Poly> {
        if f.dom == *dom {
            return Ok(f.clone());
        }
        let u = Self::lev(f);
        let mut terms = vec![];
        for (m, c) in db::dmp_to_dict(&f.rep, u) {
            // `dmp_convert`: a coefficient not in the domain is SymPy's
            // `CoercionFailed`.
            let c = self.domain_convert(&c, &f.dom, dom).map_err(|e| match e {
                PolyError::Other(m) => {
                    // Domain.convert formats the failed element while
                    // constructing CoercionFailed. Printing can itself raise
                    // (notably the host's decimal integer digit limit).
                    let _digits = crate::display::digits::DecimalDigitsGuard::for_host();
                    let value = super::super::poly::dom_coef_to_expr(self, &c, &f.dom);
                    let text = crate::display::to_str(&value);
                    if let Some(error) = crate::build::take_pending_error() {
                        return error;
                    }
                    if m.starts_with("CoercionFailed: ") {
                        return poly_err(PolyError::Other(m));
                    }
                    Error::Polynomial(format!(
                        "CoercionFailed: Cannot convert {text} from {} to {}: {m}",
                        f.dom.name(),
                        dom.name()
                    ))
                }
                e => poly_err(e),
            })?;
            terms.push((m, c));
        }
        Ok(self.poly_with(
            db::dmp_from_dict(&terms, u, dom),
            f.gens.clone(),
            dom.clone(),
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiDomainConversionContextInternal {
    /// The sparse representation when a coefficient's monomial cannot be
    /// narrowed to the ordinary ring implementation.
    fn sparse_ring_coefficient(&self, a: &Expr, r: &Arc<PolyRing>) -> Result<Coef>;
    /// `PolyRing.from_expr`: rebuild `a` from the ring's generators.
    fn ring_from_expr(&self, a: &Expr, r: &Arc<PolyRing>) -> Result<SPoly>;
    fn ring_from_expr_inner(&self, a: &Expr, r: &Arc<PolyRing>) -> Result<SPoly>;
    /// `FracField.from_expr`.
    fn field_from_expr(&self, a: &Expr, r: &Arc<PolyRing>) -> Result<SFrac>;
}

impl PolyApiDomainConversionContextInternal for crate::Context {
    fn sparse_ring_coefficient(&self, a: &Expr, r: &Arc<PolyRing>) -> Result<Coef> {
        let generators: Vec<_> = r.symbols.iter().map(super::super::poly::gen_expr).collect();
        let expanded = self.poly_expand(a);
        let mut polynomials = self.parallel_dict_if_gens(&[expanded], &generators)?;
        let terms = polynomials
            .pop()
            .unwrap()
            .into_iter()
            .map(|(m, c)| Ok((m, self.sympy_to_coef(&c, &r.dom)?)))
            .collect::<Result<Vec<_>>>()?;
        super::super::poly::polynomial_from_terms(r, terms)
    }
    fn ring_from_expr(&self, a: &Expr, r: &Arc<PolyRing>) -> Result<SPoly> {
        crate::recursion::nested(|| self.ring_from_expr_inner(a, r))?
    }
    fn ring_from_expr_inner(&self, a: &Expr, r: &Arc<PolyRing>) -> Result<SPoly> {
        if let Some(i) = r
            .symbols
            .iter()
            .position(|g| super::super::poly::gen_expr(g) == *a)
        {
            return Ok(SPoly::generator(r, i));
        }
        match a.node() {
            Node::Add(_) => {
                let mut p = SPoly::zero(r);
                for t in self.make_add_args(a) {
                    // Each recursive result is owned. Accumulate its terms
                    // without cloning the entire growing polynomial per summand.
                    // Keep the original summand/coefficient operation order,
                    // including for EX and inexact coefficient domains.
                    for (m, c) in self.ring_from_expr(&t, r)?.terms {
                        p.iadd_term(m, c);
                    }
                }
                Ok(p)
            }
            Node::Mul(_) => {
                let mut p = SPoly::one(r);
                for t in self.make_mul_args(a) {
                    p = p.mul(&self.ring_from_expr(&t, r)?);
                }
                Ok(p)
            }
            _ => {
                let (b, e) = self.as_base_exp(a);
                if let Some(Number::Integer(n)) = e.as_number() {
                    if let Some(n) = n.to_i64().filter(|n| *n > 1) {
                        return Ok(self.ring_from_expr(&b, r)?.pow(n as usize));
                    }
                }
                let c = self.sympy_to_coef(a, &r.dom).map_err(|_| {
                    Error::Polynomial(format!(
                        "expected an expression convertible to a polynomial in {}, got {}",
                        r.name(),
                        crate::display::to_str(a)
                    ))
                })?;
                Ok(SPoly::ground(r, c))
            }
        }
    }
    fn field_from_expr(&self, a: &Expr, r: &Arc<PolyRing>) -> Result<SFrac> {
        let pe = |e: PolyError| poly_err(e);
        if let Some(i) = r
            .symbols
            .iter()
            .position(|g| super::super::poly::gen_expr(g) == *a)
        {
            return SFrac::from_poly(SPoly::generator(r, i)).map_err(pe);
        }
        match a.node() {
            Node::Add(_) => {
                let mut p = SFrac::zero(r);
                for t in self.make_add_args(a) {
                    p = p.add(&self.field_from_expr(&t, r)?).map_err(pe)?;
                }
                Ok(p)
            }
            Node::Mul(_) => {
                let mut p = SFrac::one(r);
                for t in self.make_mul_args(a) {
                    p = p.mul(&self.field_from_expr(&t, r)?).map_err(pe)?;
                }
                Ok(p)
            }
            _ => {
                let (b, e) = self.as_base_exp(a);
                let is_power = |x: &Expr| {
                    matches!(
                        x.node(),
                        Node::Pow(_)
                            | Node::Func(crate::Func::Exp, _)
                            | Node::Special(crate::Special::E)
                    )
                };
                let int_power = |f: SFrac, n: i64| -> Result<SFrac> {
                    if n >= 0 {
                        Ok(f.pow(n as usize))
                    } else {
                        SFrac::one(r).div(&f.pow((-n) as usize)).map_err(pe)
                    }
                };
                if is_power(a) {
                    // A generator `bg**eg` whose integer power is `b**e`.
                    for (i, g) in r.symbols.iter().enumerate() {
                        let ge = super::super::poly::gen_expr(g);
                        if !is_power(&ge) {
                            continue;
                        }
                        let (bg, eg) = self.as_base_exp(&ge);
                        if bg != b {
                            continue;
                        }
                        // `Mod(e, eg) == 0`, then `int(e/eg)`: a Float
                        // quotient such as `-2.5/2.5` truncates.
                        let m = self.mod_(&e, &eg);
                        if !matches!(m.as_number(), Some(n) if n.is_zero()) {
                            continue;
                        }
                        if let Some(k) = self.expr_int(&self.div_(&e, &eg)) {
                            if let Some(k) = k.to_i64() {
                                let f = SFrac::from_poly(SPoly::generator(r, i)).map_err(pe)?;
                                return int_power(f, k);
                            }
                        }
                    }
                    if let Some(Number::Integer(n)) = e.as_number() {
                        if let Some(n) = n.to_i64().filter(|n| *n != 1) {
                            let f = self.field_from_expr(&b, r)?;
                            return int_power(f, n);
                        }
                    }
                } else {
                    // `mapping.get(1/expr)`: the reciprocal of a generator.
                    let inv = self.div_(&self.one(), a);
                    if let Some(i) = r
                        .symbols
                        .iter()
                        .position(|g| super::super::poly::gen_expr(g) == inv)
                    {
                        let f = SFrac::from_poly(SPoly::generator(r, i)).map_err(pe)?;
                        return SFrac::one(r).div(&f).map_err(pe);
                    }
                }
                // `domain.convert(expr)`, else through the ground's field.
                match self.sympy_to_coef(a, &r.dom) {
                    Ok(c) => SFrac::ground(r, c).map_err(pe),
                    // `QQ.convert(expr)`, then `FracField.ground_new` splits
                    // it into numerator and denominator: a Float such as
                    // 2.5 becomes 5/2.
                    Err(_) if r.dom == Dom::ZZ => match self.sympy_to_coef(a, &Dom::QQ)? {
                        Coef::Rat(q) => Ok(SFrac::raw(
                            SPoly::ground(r, Coef::Int(q.numer().clone())),
                            SPoly::ground(r, Coef::Int(q.denom().clone())),
                        )),
                        _ => unreachable!("a rational"),
                    },
                    Err(_) if r.dom == Dom::ZZ_I => {
                        // FracField._rebuild_expr retries over the associated
                        // field. Gaussian integer rings need rational
                        // ground-element lifting, not repeated domain
                        // unification (ZZ_I(x) already contains QQ_I).
                        let (numer, denom) = self.as_numer_denom(a);
                        let n = SPoly::ground(r, self.sympy_to_coef(&numer, &r.dom)?);
                        let d = SPoly::ground(r, self.sympy_to_coef(&denom, &r.dom)?);
                        Ok(SFrac::raw(n, d))
                    }
                    Err(e) => Err(e),
                }
            }
        }
    }
}
