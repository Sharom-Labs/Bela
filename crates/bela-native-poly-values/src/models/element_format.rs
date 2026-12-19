//! The existing textual forms of a coefficient, ring and domain matrix.
use std::sync::Arc;

use num_rational::BigRational;
use bela_core::Expr;
use bela_polys::{
    domain::{Coef, Dom},
    matrices::Rep,
    rings::PolyRing,
};
use bela_polytools::prelude::DomainsContext as _;

use crate::{Element, Result, Value, ValueExt as _};

fn rat_str(q: &BigRational) -> String {
    if q.is_integer() {
        q.numer().to_string()
    } else {
        format!("{}/{}", q.numer(), q.denom())
    }
}

fn expr_str(e: &Expr) -> Result<String> {
    Ok(bela_core::display::to_str_checked(e)?)
}

/// `str(a)` of an element, as its Python type prints.
pub fn str(e: &Element) -> Result<String> {
    Ok(match (&e.dom, &e.coef) {
        (_, Coef::Int(n)) if !matches!(e.dom, Dom::QQ) => n.to_string(),
        (Dom::QQ, Coef::Int(n)) => n.to_string(),
        (Dom::QQ, Coef::Rat(q)) => e.rational_source.str(q),
        (_, Coef::Rat(q)) => rat_str(q),
        (Dom::FF(f), Coef::Mod(v)) => format!("{v} mod {}", f.p),
        // mpmath's `str(mpf)`: its precision's decimal digits.
        (Dom::RR(_), Coef::Real(x, p)) => {
            use bela_core::bela_mp::mpf;
            mpf::to_str(x, mpf::prec_to_dps(*p), true, None, None, false)
        }
        (Dom::CC(_), Coef::Cplx(z, p)) => {
            use bela_core::bela_mp::mpf;
            let part = |x: &_| mpf::to_str(x, mpf::prec_to_dps(*p), true, None, None, false);
            let im = part(&z.1);
            match im.strip_prefix('-') {
                Some(im) => format!("({} - {im}j)", part(&z.0)),
                None => format!("({} + {im}j)", part(&z.0)),
            }
        }
        (Dom::Agca(r), c) => {
            use bela_polys::agca::AgcaRing;
            match (&**r, c) {
                (AgcaRing::Global(r), Coef::Poly(p)) => dense_element(&p.to_dense(), &r.dom)?,
                (AgcaRing::Local(r) | AgcaRing::Frac(r), Coef::Frac(f)) => format!(
                    "DMF(({}, {}), {})",
                    dense_coefficients(&f.numer.to_dense(), &r.dom)?.py_repr()?,
                    dense_coefficients(&f.denom.to_dense(), &r.dom)?.py_repr()?,
                    r.dom.name(),
                ),
                (AgcaRing::Quot(q), c) => {
                    let generators = q
                        .ideal
                        .gens()
                        .iter()
                        .map(|g| {
                            expr_str(
                                &bela_core::Context::global()
                                    .domain_to_sympy(&g[0], &q.ideal.ring),
                            )
                        })
                        .collect::<Result<Vec<_>>>()?;
                    format!(
                        "{} + <{}>",
                        expr_str(
                            &bela_core::Context::global()
                                .domain_to_sympy(AgcaRing::quot_data(c), &q.base)
                        )?,
                        generators.join(",")
                    )
                }
                _ => expr_str(&bela_core::Context::global().domain_to_sympy(c, &e.dom))?,
            }
        }
        (Dom::EX(_), Coef::Ex(x)) => {
            format!(
                "EX({})",
                expr_str(&bela_core::Context::global().ex_elem_expr(x))?
            )
        }
        (Dom::Alg(_), Coef::Alg(_)) => repr(e)?,
        (Dom::Poly(r) | Dom::Frac(r), c) => ring_elem_str(r, c, &e.dom)?,
        _ => expr_str(&bela_core::Context::global().domain_to_sympy(&e.coef, &e.dom))?,
    })
}

fn dense_coefficients(p: &bela_polys::densebasic::Dmp, k: &Dom) -> Result<Value> {
    use bela_polys::densebasic::Dmp;
    Ok(Value::List(match p {
        Dmp::L(cs) => cs.iter().map(|c| Value::element(k, c.clone())).collect(),
        Dmp::N(ps) => ps
            .iter()
            .map(|p| dense_coefficients(p, k))
            .collect::<Result<Vec<_>>>()?,
    }))
}

fn dense_element(p: &bela_polys::densebasic::Dmp, k: &Dom) -> Result<String> {
    Ok(format!(
        "DMP_Python({}, {})",
        dense_coefficients(p, k)?.py_repr()?,
        k.name()
    ))
}

/// `sstr(a)` of an element (SymPy's `ExactQuotientFailed` message): a
/// Gaussian element as `(x + y*I)`, others as their `str`.
pub fn sstr(k: &Dom, c: &Coef) -> Result<String> {
    Ok(match c {
        Coef::GInt(g) => format!("({} + {}*I)", g.0, g.1),
        Coef::GRat(g) => format!("({} + {}*I)", rat_str(&g.0), rat_str(&g.1)),
        c => Value::element(k, c.clone()).py_str()?,
    })
}

/// `repr(type(a))` of an element: its Python class with SymPy's python
/// ground types.
fn type_path(e: &Element) -> String {
    match &e.dom {
        Dom::ZZ => "int".into(),
        Dom::QQ => "sympy.external.pythonmpq.PythonMPQ".to_string(),
        Dom::FF(f) => format!(
            "sympy.polys.domains.modularinteger.{}ModularIntegerMod{}",
            if f.sym { "Symmetric" } else { "" },
            f.p
        ),
        Dom::ZZ_I => "sympy.polys.domains.gaussiandomains.GaussianInteger".into(),
        Dom::QQ_I => "sympy.polys.domains.gaussiandomains.GaussianRational".into(),
        Dom::RR(_) => "mpmath.ctx_mp_python.mpf".into(),
        Dom::CC(_) => "mpmath.ctx_mp_python.mpc".into(),
        Dom::EX(_) => "sympy.polys.domains.expressiondomain.ExpressionDomain.Expression".into(),
        Dom::Alg(_) => "sympy.polys.polyclasses.ANP".into(),
        Dom::Poly(_) => "sympy.polys.rings.PolyElement".into(),
        Dom::Frac(_) => "sympy.polys.fields.FracElement".into(),
        _ => "object".into(),
    }
}

pub fn type_name(e: &Element) -> String {
    type_path(e).rsplit('.').next().expect("a type name").into()
}

pub fn type_repr(e: &Element) -> String {
    format!("<class '{}'>", type_path(e))
}

/// `repr(a)` of an element.
pub fn repr(e: &Element) -> Result<String> {
    let mpq = |q: &BigRational| format!("MPQ({},{})", q.numer(), q.denom());
    Ok(match (&e.dom, &e.coef) {
        (Dom::QQ, Coef::Rat(q)) => e.rational_source.repr(q),
        (Dom::QQ, Coef::Int(n)) => mpq(&BigRational::from_integer(n.clone())),
        (Dom::FF(f), Coef::Mod(v)) => {
            let name = if f.sym {
                "SymmetricModularIntegerMod"
            } else {
                "ModularIntegerMod"
            };
            format!("{name}{}({v})", f.p)
        }
        (Dom::RR(_), Coef::Real(x, p)) => {
            use bela_core::bela_mp::mpf;
            format!(
                "mpf('{}')",
                mpf::to_str(x, mpf::repr_dps(*p), true, None, None, false)
            )
        }
        (Dom::ZZ_I, Coef::GInt(g)) => format!("ZZ_I({}, {})", g.0, g.1),
        (Dom::QQ_I, Coef::GRat(g)) => format!("QQ_I({}, {})", rat_str(&g.0), rat_str(&g.1)),
        (Dom::EX(_), Coef::Ex(x)) => format!(
            "EX({})",
            expr_str(&bela_core::Context::global().ex_elem_expr(x))?
        ),
        (Dom::Alg(k), Coef::Alg(a)) => {
            let list = |v: &[BigRational]| {
                format!("[{}]", v.iter().map(mpq).collect::<Vec<_>>().join(", "))
            };
            format!("ANP({}, {}, QQ)", list(a), list(&k.modulus))
        }
        _ => str(e)?,
    })
}

/// `str` of a ring or field element (SymPy's `PolyElement.str`: terms in
/// the ring's order, coefficients and generators bracketed by precedence).
fn ring_elem_str(r: &PolyRing, c: &Coef, dom: &Dom) -> Result<String> {
    let core = bela_core::Context::global();
    match c {
        Coef::Poly(p) => ring_poly_str(r, p.ordered_terms()),
        Coef::BigPoly(p) => ring_poly_str(r, p.ordered_terms()),
        Coef::Frac(f) => ring_fraction_str(
            r,
            f.numer.ordered_terms(),
            f.denom.ordered_terms(),
            f.denom.is_one(),
        ),
        Coef::BigFrac(f) => ring_fraction_str(
            r,
            f.numer.ordered_terms(),
            f.denom.ordered_terms(),
            f.denom.is_one(),
        ),
        _ => expr_str(&core.domain_to_sympy(c, dom)),
    }
}

/// PolyElement's precedence is structural, not that of its expanded Expr.
fn ring_poly_precedence<E: num_traits::Zero + num_traits::One + PartialEq>(
    r: &PolyRing,
    terms: &[(Vec<E>, Coef)],
) -> u32 {
    use bela_core::display::precedence as prec;
    if terms.is_empty() {
        return prec::ATOM;
    }
    if let [(m, c)] = terms {
        if m.iter().all(num_traits::Zero::is_zero) {
            return match (&r.dom, c) {
                (Dom::Poly(nested), Coef::Poly(p)) => {
                    ring_poly_precedence(nested, &p.ordered_terms())
                }
                (Dom::Poly(nested), Coef::BigPoly(p)) => {
                    ring_poly_precedence(nested, &p.ordered_terms())
                }
                (Dom::EXRAW(_), _) => {
                    prec::precedence(&bela_core::Context::global().domain_to_sympy(c, &r.dom))
                }
                _ => prec::ATOM,
            };
        }
        if r.dom.is_one(c)
            && m.iter().filter(|e| !e.is_zero()).count() == 1
            && m.iter().all(|e| e.is_zero() || e.is_one())
        {
            return prec::ATOM;
        }
        return prec::MUL;
    }
    prec::ADD
}

fn ring_fraction_str<E: std::fmt::Display + num_traits::Zero + num_traits::One + PartialEq>(
    r: &PolyRing,
    numer: Vec<(Vec<E>, Coef)>,
    denom: Vec<(Vec<E>, Coef)>,
    denominator_is_one: bool,
) -> Result<String> {
    use bela_core::display::precedence as prec;
    let nprec = ring_poly_precedence(r, &numer);
    let n = ring_poly_str(r, numer)?;
    if denominator_is_one {
        return Ok(n);
    }
    let dprec = ring_poly_precedence(r, &denom);
    let d = ring_poly_str(r, denom)?;
    Ok(format!(
        "{}/{}",
        if nprec < prec::MUL {
            format!("({n})")
        } else {
            n
        },
        if dprec < prec::ATOM {
            format!("({d})")
        } else {
            d
        }
    ))
}

fn ring_poly_str<E: std::fmt::Display + num_traits::Zero + num_traits::One + PartialEq>(
    r: &PolyRing,
    terms: Vec<(Vec<E>, Coef)>,
) -> Result<String> {
    use bela_core::display::precedence as prec;
    let core = bela_core::Context::global();
    let k = &r.dom;
    let coef_str = |c: &Coef| {
        str(&Element {
            rational_source: Default::default(),
            parent: None,
            dom: k.clone(),
            coef: c.clone(),
        })
    };
    // `printer.parenthesize(coeff, MUL, strict=True)`: a number of the
    // ground domains prints as itself; another element by its expression's
    // precedence.
    // ANP's string is an atomic constructor representation, even when its
    // image in the number field is an Add. Match the ANP printer, not the
    // precedence of that image.
    let numeric = matches!(k, Dom::ZZ | Dom::QQ | Dom::FF(_) | Dom::RR(_) | Dom::Alg(_));
    let paren_coef = |c: &Coef| -> Result<String> {
        let s = coef_str(c)?;
        if matches!(k, Dom::CC(_)) {
            Ok(s)
        } else if matches!(k, Dom::ZZ_I | Dom::QQ_I) {
            sstr(k, c)
        } else if numeric || prec::precedence(&core.domain_to_sympy(c, k)) >= prec::MUL {
            Ok(s)
        } else {
            Ok(format!("({s})"))
        }
    };
    if terms.is_empty() {
        return coef_str(&k.zero());
    }
    let syms = r
        .symbols
        .iter()
        .map(|g| {
            let e = core.gen_expr(g);
            let s = expr_str(&e)?;
            Ok(if prec::precedence(&e) < prec::ATOM {
                format!("({s})")
            } else {
                s
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut parts: Vec<String> = vec![];
    for (m, c) in terms {
        let negative = k.is_negative(&c);
        parts.push(if negative { " - " } else { " + " }.into());
        let scoeff = if m.iter().all(|e| e.is_zero()) {
            let s = if matches!(k, Dom::ZZ_I | Dom::QQ_I) {
                paren_coef(&c)?
            } else {
                coef_str(&c)?
            };
            match s.strip_prefix('-') {
                Some(rest) if negative => rest.to_string(),
                _ => s,
            }
        } else {
            let c = if negative { k.neg(&c) } else { c };
            if k.is_one(&c) {
                String::new()
            } else {
                paren_coef(&c)?
            }
        };
        let mut sexpv = vec![];
        for (i, e) in m.iter().enumerate() {
            if e.is_zero() {
                continue;
            } else if e.is_one() {
                sexpv.push(syms[i].clone());
            } else {
                let power = e.to_string();
                sexpv.push(if power.starts_with('-') {
                    format!("{}**({power})", syms[i])
                } else {
                    format!("{}**{power}", syms[i])
                });
            }
        }
        if !scoeff.is_empty() {
            sexpv.insert(0, scoeff);
        }
        parts.push(sexpv.join("*"));
    }
    let head = parts.remove(0);
    if head == " - " {
        parts.insert(0, "-".into());
    }
    Ok(parts.concat())
}

/// `repr` of a `PolyRing`/`FracField` object.
pub fn ring_repr(r: &Arc<PolyRing>, field: bool) -> String {
    // `Polynomial ring in x over ZZ with lex order`.
    let core = bela_core::Context::global();
    let gens = r
        .symbols
        .iter()
        .map(|g| expr_str(&core.gen_expr(g)).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{} in {} over {} with {} order",
        if field {
            "Rational function field"
        } else {
            "Polynomial ring"
        },
        gens,
        r.dom.name(),
        r.order.name()
    )
}

/// `repr(DomainMatrix)`: `DomainMatrix(<rep>, (m, n), K)`.
pub fn dm_repr(m: &Rep) -> Result<String> {
    let (rows, cols, dom) = match m {
        Rep::Dense(d) => (d.rows, d.cols, &d.dom),
        Rep::Sparse(s) => (s.rows, s.cols, &s.dom),
    };
    let el = |c: &Coef| {
        str(&Element {
            rational_source: Default::default(),
            parent: None,
            dom: dom.clone(),
            coef: c.clone(),
        })
    };
    let body = match m {
        Rep::Dense(d) => {
            let rs =
                d.a.iter()
                    .map(|r| {
                        Ok(format!(
                            "[{}]",
                            r.iter().map(el).collect::<Result<Vec<_>>>()?.join(", ")
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?;
            format!("[{}]", rs.join(", "))
        }
        Rep::Sparse(s) => {
            let rs =
                s.a.iter()
                    .map(|(i, r)| {
                        let items = r
                            .iter()
                            .map(|(j, c)| Ok(format!("{j}: {}", el(c)?)))
                            .collect::<Result<Vec<_>>>()?;
                        Ok(format!("{i}: {{{}}}", items.join(", ")))
                    })
                    .collect::<Result<Vec<_>>>()?;
            format!("{{{}}}", rs.join(", "))
        }
    };
    Ok(format!(
        "DomainMatrix({body}, ({rows}, {cols}), {})",
        dom.name()
    ))
}

/// The sympified element (`sympify(a)` of a domain element).
pub fn to_expr(e: &Element) -> Expr {
    bela_core::Context::global().domain_to_sympy(&e.coef, &e.dom)
}
