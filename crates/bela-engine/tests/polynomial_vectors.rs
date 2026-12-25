//! Exact agreement with SymPy's dense polys, on vectors from `gen/vectors.py`.

use bela_polys::densearith::*;
use bela_polys::densebasic::*;
use bela_polys::densetools::*;
use bela_polys::domain::{Coef, Dom, PResult, PolyError};
use bela_polys::euclidtools::*;
use bela_polys::fields::SFrac;
use bela_polys::galoistools::*;
use bela_polys::orthopolys::*;
use bela_polys::rings::{Gen, PolyRing, SPoly};
use bela_polys::sqfreetools::*;
use bela_polys_factor::factortools::*;
use num_bigint::BigInt;
use num_rational::BigRational;
use std::sync::Arc;

/// A parsed vector value.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum V {
    List(Vec<V>),
    Tup(Vec<V>),
    Dict(Vec<(V, V)>),
    Atom(String),
}

fn parse(s: &str) -> V {
    let b = s.as_bytes();
    let mut i = 0;
    let v = parse_at(b, &mut i);
    assert_eq!(i, b.len(), "trailing input in {s}");
    v
}

fn parse_seq(b: &[u8], i: &mut usize, close: u8, sep: u8) -> Vec<V> {
    let mut out = vec![];
    *i += 1;
    if b[*i] == close {
        *i += 1;
        return out;
    }
    loop {
        out.push(parse_at(b, i));
        let c = b[*i];
        *i += 1;
        if c == close {
            return out;
        }
        assert_eq!(c, sep);
    }
}

fn parse_at(b: &[u8], i: &mut usize) -> V {
    match b[*i] {
        b'[' => V::List(parse_seq(b, i, b']', b',')),
        b'(' => V::Tup(parse_seq(b, i, b')', b';')),
        b'{' => {
            let mut out = vec![];
            *i += 1;
            if b[*i] == b'}' {
                *i += 1;
                return V::Dict(out);
            }
            loop {
                let key = parse_at(b, i);
                assert_eq!(b[*i], b':');
                *i += 1;
                out.push((key, parse_at(b, i)));
                let c = b[*i];
                *i += 1;
                if c == b'}' {
                    return V::Dict(out);
                }
                assert_eq!(c, b',');
            }
        }
        _ => {
            let start = *i;
            while *i < b.len() && !b",;:])}".contains(&b[*i]) {
                *i += 1;
            }
            V::Atom(String::from_utf8(b[start..*i].to_vec()).unwrap())
        }
    }
}

impl V {
    fn items(&self) -> &[V] {
        match self {
            V::List(v) | V::Tup(v) => v,
            _ => panic!("not a sequence: {self:?}"),
        }
    }

    fn atom(&self) -> &str {
        match self {
            V::Atom(s) => s,
            _ => panic!("not an atom: {self:?}"),
        }
    }

    fn usize(&self) -> usize {
        self.atom().parse().unwrap()
    }

    fn usizes(&self) -> Vec<usize> {
        self.items().iter().map(V::usize).collect()
    }

    fn coef(&self, k: &Dom) -> Coef {
        if let Dom::Poly(r) = k {
            return Coef::Poly(Arc::new(self.spoly(r)));
        }
        if *k == Dom::ZZ_I {
            let it = self.items();
            return Coef::GInt(Box::new((
                it[0].coef(&Dom::ZZ).as_int().clone(),
                it[1].coef(&Dom::ZZ).as_int().clone(),
            )));
        }
        if *k == Dom::QQ_I {
            let it = self.items();
            return Coef::GRat(Box::new((
                it[0].coef(&Dom::QQ).as_rat().clone(),
                it[1].coef(&Dom::QQ).as_rat().clone(),
            )));
        }
        if let Dom::CC(p) = k {
            let it = self.items();
            return Coef::Cplx(Box::new((it[0].mpf(), it[1].mpf())), *p);
        }
        if let Dom::RR(p) = k {
            return Coef::Real(Box::new(self.mpf()), *p);
        }
        if let Dom::Frac(r) = k {
            let it = self.items();
            return Coef::Frac(Arc::new(SFrac::raw(it[0].spoly(r), it[1].spoly(r))));
        }
        let s = self.atom();
        match k {
            Dom::ZZ => Coef::Int(s.parse().unwrap()),
            Dom::QQ => Coef::Rat(match s.split_once('/') {
                Some((n, d)) => BigRational::new(n.parse().unwrap(), d.parse().unwrap()),
                None => BigRational::from_integer(s.parse::<BigInt>().unwrap()),
            }),
            _ => unreachable!(),
        }
    }

    /// An mpf tuple, encoded `r{sign}_{man}_{exp}_{bc}`.
    fn mpf(&self) -> bela_mp::mpf::Mpf {
        let s = self.atom().strip_prefix('r').expect("float");
        let p: Vec<&str> = s.split('_').collect();
        bela_mp::mpf::Mpf::new(
            p[0].parse().unwrap(),
            p[1].parse().unwrap(),
            bela_mp::exponent::Exponent::from(p[2].parse::<num_bigint::BigInt>().unwrap()),
            p[3].parse().unwrap(),
        )
    }

    fn spoly(&self, r: &Arc<PolyRing>) -> SPoly {
        let V::Dict(d) = self else {
            panic!("not a sparse polynomial: {self:?}")
        };
        SPoly::from_terms(r, d.iter().map(|(m, c)| (m.usizes(), c.coef(&r.dom))))
    }

    fn dup(&self, k: &Dom) -> Vec<Coef> {
        self.items().iter().map(|c| c.coef(k)).collect()
    }

    fn dmp(&self, u: usize, k: &Dom) -> Dmp {
        if u == 0 {
            Dmp::L(self.dup(k))
        } else {
            Dmp::N(self.items().iter().map(|c| c.dmp(u - 1, k)).collect())
        }
    }
}

// -- encoding, as gen/vectors.py's `enc` -----------------------------------------

fn join<T>(xs: impl IntoIterator<Item = T>, f: impl Fn(T) -> String, sep: &str) -> String {
    xs.into_iter().map(f).collect::<Vec<_>>().join(sep)
}

fn ec(c: &Coef) -> String {
    match c {
        Coef::Poly(p) => esp(p),
        Coef::Frac(f) => format!("({};{})", esp(&f.numer), esp(&f.denom)),
        Coef::GInt(g) => format!("({};{})", g.0, g.1),
        Coef::GRat(g) => format!("({};{})", g.0, g.1),
        Coef::Real(x, _) => empf(x),
        Coef::Cplx(z, _) => format!("({};{})", empf(&z.0), empf(&z.1)),
        _ => c.to_string(),
    }
}

fn empf(x: &bela_mp::mpf::Mpf) -> String {
    format!("r{}_{}_{}_{}", x.sign, x.man, x.exp, x.bc)
}

fn esp(p: &SPoly) -> String {
    format!(
        "{{{}}}",
        join(
            p.terms.iter().rev(),
            |(m, c)| format!("{}:{}", etup(m), ec(c)),
            ","
        )
    )
}

fn edup(f: &[Coef]) -> String {
    format!("[{}]", join(f, ec, ","))
}

fn edmp(f: &Dmp) -> String {
    match f {
        Dmp::L(v) => edup(v),
        Dmp::N(v) => format!("[{}]", join(v, edmp, ",")),
    }
}

fn edeg(d: i64) -> String {
    if d == NINF {
        "-inf".into()
    } else {
        d.to_string()
    }
}

fn etup(xs: &[usize]) -> String {
    format!("({})", join(xs, |x| x.to_string(), ";"))
}

fn elist(xs: &[usize]) -> String {
    format!("[{}]", join(xs, |x| x.to_string(), ","))
}

fn ebool(b: bool) -> String {
    (if b { "T" } else { "F" }).into()
}

fn edict(d: &[(Monom, Coef)]) -> String {
    format!(
        "{{{}}}",
        join(d, |(m, c)| format!("{}:{}", etup(m), ec(c)), ",")
    )
}

fn err_name(e: &PolyError) -> &'static str {
    match e {
        PolyError::ExactQuotientFailed => "ExactQuotientFailed",
        PolyError::NotInvertible => "NotInvertible",
        PolyError::NotReversible => "NotReversible",
        PolyError::Domain(_) => "DomainError",
        PolyError::ZeroDivision => "ZeroDivisionError",
        PolyError::PolynomialDivisionFailed => "PolynomialDivisionFailed",
        PolyError::HeuristicGCDFailed => "HeuristicGCDFailed",
        PolyError::Value(_) => "ValueError",
        PolyError::Type(_) => "TypeError",
        PolyError::EvaluationFailed => "EvaluationFailed",
        PolyError::ExtraneousFactors => "ExtraneousFactors",
        PolyError::NotImplemented(_) => "NotImplementedError",
        PolyError::Memory => "MemoryError",
        PolyError::ShiftOverflow => "OverflowError",
        PolyError::Overflow(_) => "OverflowError",
        PolyError::Other(_) => "Other",
    }
}

fn res<T>(r: PResult<T>, f: impl Fn(T) -> String) -> String {
    match r {
        Ok(x) => f(x),
        Err(e) => format!("err:{}", err_name(&e)),
    }
}

fn elistp(ps: &[Vec<Coef>]) -> String {
    format!("[{}]", join(ps, |p| edup(p), ","))
}

fn elistd(ps: &[Dmp]) -> String {
    format!("[{}]", join(ps, edmp, ","))
}

fn egcd((h, cff, cfg): &(Dmp, Dmp, Dmp)) -> String {
    format!("({};{};{})", edmp(h), edmp(cff), edmp(cfg))
}

fn efacs(fs: &[(Dmp, usize)]) -> String {
    format!("[{}]", join(fs, |(p, m)| format!("({};{m})", edmp(p)), ","))
}

fn egf(f: &[u64]) -> String {
    format!("[{}]", join(f, |c| c.to_string(), ","))
}

fn egfs(fs: &[Gf]) -> String {
    format!("[{}]", join(fs, |f| egf(f), ","))
}

fn egf_facs(fs: &[(Gf, usize)]) -> String {
    format!("[{}]", join(fs, |(f, n)| format!("({};{n})", egf(f)), ","))
}

impl V {
    fn gf(&self) -> Gf {
        self.items()
            .iter()
            .map(|c| c.atom().parse().unwrap())
            .collect()
    }

    fn u64(&self) -> u64 {
        self.atom().parse().unwrap()
    }

    fn big(&self) -> BigInt {
        self.atom().parse().unwrap()
    }
}

fn run_gf(op: &str, a: &[V]) -> String {
    if op == "gf_crt" {
        let us: Vec<BigInt> = a[0].items().iter().map(V::big).collect();
        let ms: Vec<BigInt> = a[1].items().iter().map(V::big).collect();
        return gf_crt(&us, &ms).to_string();
    }
    let p = a[0].u64();
    let f = || a[1].gf();
    let g = || a[2].gf();
    match op {
        "gf_add" => egf(&gf_add(&f(), &g(), p)),
        "gf_sub" => egf(&gf_sub(&f(), &g(), p)),
        "gf_mul" => egf(&gf_mul(&f(), &g(), p)),
        "gf_div" => res(gf_div(&f(), &g(), p), |(q, r)| {
            format!("({};{})", egf(&q), egf(&r))
        }),
        "gf_rem" => res(gf_rem(&f(), &g(), p), |h| egf(&h)),
        "gf_quo" => res(gf_quo(&f(), &g(), p), |h| egf(&h)),
        "gf_exquo" => res(gf_exquo(&f(), &g(), p), |h| egf(&h)),
        "gf_gcd" => res(gf_gcd(&f(), &g(), p), |h| egf(&h)),
        "gf_lcm" => res(gf_lcm(&f(), &g(), p), |h| egf(&h)),
        "gf_cofactors" => res(gf_cofactors(&f(), &g(), p), |(h, x, y)| {
            format!("({};{};{})", egf(&h), egf(&x), egf(&y))
        }),
        "gf_gcdex" => res(gf_gcdex(&f(), &g(), p), |(s, t, h)| {
            format!("({};{};{})", egf(&s), egf(&t), egf(&h))
        }),
        "gf_compose" => egf(&gf_compose(&f(), &g(), p)),
        "gf_neg" => egf(&gf_neg(&f(), p)),
        "gf_sqr" => egf(&gf_sqr(&f(), p)),
        "gf_monic" => res(gf_monic(&f(), p), |(c, h)| format!("({c};{})", egf(&h))),
        "gf_diff" => egf(&gf_diff(&f(), p)),
        "gf_sqf_p" => res(gf_sqf_p(&f(), p), ebool),
        "gf_sqf_part" => res(gf_sqf_part(&f(), p), |h| egf(&h)),
        "gf_sqf_list" => res(gf_sqf_list(&f(), p), |(c, fs)| {
            format!("({c};{})", egf_facs(&fs))
        }),
        "gf_irred_p_ben_or" => res(gf_irred_p_ben_or(&f(), p), ebool),
        "gf_irred_p_rabin" => res(gf_irred_p_rabin(&f(), p), ebool),
        "gf_frobenius_monomial_base" => res(gf_frobenius_monomial_base(&f(), p), |b| egfs(&b)),
        "gf_factor" => res(gf_factor(&f(), p), |(c, fs)| {
            format!("({c};{})", egf_facs(&fs))
        }),
        "gf_int" => gf_int(a[1].u64(), p).to_string(),
        "gf_from_int_poly" => {
            let cs: Vec<Coef> = a[1].items().iter().map(|c| Coef::Int(c.big())).collect();
            egf(&gf_from_int_poly(&cs, p))
        }
        "gf_to_int_poly" => edup(&gf_to_int_poly(&f(), p, true)),
        "gf_to_dict" => format!(
            "{{{}}}",
            join(gf_to_dict(&f(), p, true), |(k, c)| format!("{k}:{c}"), ",")
        ),
        "gf_add_ground" => egf(&gf_add_ground(&f(), a[2].u64(), p)),
        "gf_sub_ground" => egf(&gf_sub_ground(&f(), a[2].u64(), p)),
        "gf_mul_ground" => egf(&gf_mul_ground(&f(), a[2].u64(), p)),
        "gf_quo_ground" => res(gf_quo_ground(&f(), a[2].u64(), p), |h| egf(&h)),
        "gf_lshift" => egf(&gf_lshift(&f(), a[2].usize())),
        "gf_rshift" => {
            let (x, y) = gf_rshift(&f(), a[2].usize());
            format!("({};{})", egf(&x), egf(&y))
        }
        "gf_pow" => egf(&gf_pow(&f(), a[2].usize(), p)),
        "gf_pow_mod" => res(gf_pow_mod(&f(), a[2].u64(), &a[3].gf(), p), |h| egf(&h)),
        "gf_eval" => gf_eval(&f(), a[2].u64(), p).to_string(),
        "gf_compose_mod" => res(gf_compose_mod(&f(), &g(), &a[3].gf(), p), |h| egf(&h)),
        "gf_frobenius_map" => {
            let m = a[2].gf();
            let b = gf_frobenius_monomial_base(&m, p).unwrap();
            res(gf_frobenius_map(&f(), &m, &b, p), |h| egf(&h))
        }
        "gf_trace_map" => res(
            gf_trace_map(&f(), &g(), &a[3].gf(), a[4].usize(), &a[5].gf(), p),
            |(x, y)| format!("({};{})", egf(&x), egf(&y)),
        ),
        "gf_qmatrix" => format!("[{}]", join(gf_qmatrix(&f(), p), |r| egf(&r), ",")),
        "gf_berlekamp" => res(gf_berlekamp(&f(), p), |fs| egfs(&fs)),
        "gf_ddf_zassenhaus" => res(gf_ddf_zassenhaus(&f(), p), |fs| egf_facs(&fs)),
        "gf_ddf_shoup" => res(gf_ddf_shoup(&f(), p), |fs| egf_facs(&fs)),
        "gf_edf_zassenhaus" => res(gf_edf_zassenhaus(&f(), a[2].usize(), p), |fs| egfs(&fs)),
        "gf_edf_shoup" => res(gf_edf_shoup(&f(), a[2].usize(), p), |fs| egfs(&fs)),
        "gf_factor_sqf_berlekamp" | "gf_factor_sqf_zassenhaus" | "gf_factor_sqf_shoup" => {
            let m = match op {
                "gf_factor_sqf_berlekamp" => GfFactorMethod::Berlekamp,
                "gf_factor_sqf_zassenhaus" => GfFactorMethod::Zassenhaus,
                _ => GfFactorMethod::Shoup,
            };
            res(gf_factor_sqf(&f(), p, m), |(c, fs)| {
                format!("({c};{})", egfs(&fs))
            })
        }
        _ => panic!("unknown op {op}"),
    }
}

fn pair(a: &Dmp, b: &Dmp) -> String {
    format!("({};{})", edmp(a), edmp(b))
}

/// The coefficient argument of the `*_term` functions: a ground element at
/// `u == 0`, else a polynomial in `u - 1` variables.
fn term_arg(v: &V, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        Dmp::L(vec![v.coef(k)])
    } else {
        v.dmp(u - 1, k)
    }
}

fn run(op: &str, k: &Dom, u: usize, a: &[V]) -> String {
    if op.starts_with("gf_") {
        return run_gf(op, a);
    }
    if op.starts_with("s_") {
        return run_sparse(op, k, a);
    }
    let f = || a[0].dmp(u, k);
    let g = || a[1].dmp(u, k);
    match op {
        "lc" if u == 0 => ec(&dup_lc(&a[0].dup(k), k)),
        "tc" if u == 0 => ec(&dup_tc(&a[0].dup(k), k)),
        "lc" => edmp(&dmp_lc(&f(), u)),
        "tc" => edmp(&dmp_tc(&f(), u)),
        "ground_lc" => ec(&dmp_ground_lc(&f(), u, k)),
        "ground_tc" => ec(&dmp_ground_tc(&f(), u, k)),
        "true_lt" => {
            let (m, c) = dmp_true_lt(&f(), u, k);
            format!("({};{})", etup(&m), ec(&c))
        }
        "degree" => edeg(dmp_degree(&f(), u)),
        "degree_in" => edeg(dmp_degree_in(&f(), a[1].usize(), u)),
        "degree_list" => format!("({})", join(dmp_degree_list(&f(), u), edeg, ";")),
        "dup_nth" => ec(&dup_nth(&a[0].dup(k), a[1].usize(), k)),
        "nth" => edmp(&dmp_nth(&f(), a[1].usize(), u)),
        "ground_nth" => ec(&dmp_ground_nth(&f(), &a[1].usizes(), u, k)),
        "zero_p" => ebool(dmp_zero_p(&f(), u)),
        "one_p" => ebool(dmp_one_p(&f(), u, k)),
        "ground_p" => ebool(dmp_ground_p(&f(), None, u)),
        "ground_p_c" => ebool(dmp_ground_p(&f(), Some(&a[1].coef(k)), u)),
        "negative_p" => ebool(dmp_negative_p(&f(), u, k)),
        "positive_p" => ebool(dmp_positive_p(&f(), u, k)),
        "to_dict" => edict(&dmp_to_dict(&f(), u)),
        "to_dict_zero" => edict(&dmp_to_dict_zero(&f(), u, k)),
        "from_dict" => {
            let V::Dict(d) = &a[0] else { panic!() };
            let d: Vec<(Monom, Coef)> = d.iter().map(|(m, c)| (m.usizes(), c.coef(k))).collect();
            edmp(&dmp_from_dict(&d, u, k))
        }
        "swap" => edmp(&dmp_swap(&f(), a[1].usize(), a[2].usize(), u, k)),
        "permute" => edmp(&dmp_permute(&f(), &a[1].usizes(), u, k)),
        "include" => edmp(&dmp_include(&f(), &a[1].usizes(), u, k)),
        "raise" => edmp(&dmp_raise(&f(), a[1].usize(), u)),
        "deflate" => {
            let (b, h) = dmp_deflate(&f(), u, k);
            format!("({};{})", etup(&b), edmp(&h))
        }
        "multi_deflate" => {
            let ps: Vec<Dmp> = a[0].items().iter().map(|p| p.dmp(u, k)).collect();
            let (b, hs) = dmp_multi_deflate(&ps, u, k);
            let hs = format!("[{}]", join(&hs, edmp, ","));
            format!("({};{hs})", etup(&b))
        }
        "inflate" => edmp(&dmp_inflate(&f(), &a[1].usizes(), u, k)),
        "exclude" => {
            let (j, h, v) = dmp_exclude(&f(), u, k);
            format!("({};{};{v})", elist(&j), edmp(&h))
        }
        "terms_gcd" => {
            let (m, h) = dmp_terms_gcd(&f(), u, k);
            format!("({};{})", etup(&m), edmp(&h))
        }
        "slice" => edmp(&dmp_slice(&f(), a[1].usize(), a[2].usize(), u, k)),
        "slice_in" => edmp(&dmp_slice_in(
            &f(),
            a[1].usize(),
            a[2].usize(),
            a[3].usize(),
            u,
            k,
        )),
        "reverse" => edup(&dup_reverse(&a[0].dup(k))),
        "lshift" => edup(&dup_lshift(&a[0].dup(k), a[1].usize(), k)),
        "rshift" => edup(&dup_rshift(&a[0].dup(k), a[1].usize())),
        "convert" => edmp(&dmp_convert(&f(), u, k, &Dom::QQ)),

        "add_term" => edmp(&dmp_add_term(
            &f(),
            &term_arg(&a[1], u, k),
            a[2].usize(),
            u,
            k,
        )),
        "sub_term" => edmp(&dmp_sub_term(
            &f(),
            &term_arg(&a[1], u, k),
            a[2].usize(),
            u,
            k,
        )),
        "mul_term" => edmp(&dmp_mul_term(
            &f(),
            &term_arg(&a[1], u, k),
            a[2].usize(),
            u,
            k,
        )),
        "add_ground" => edmp(&dmp_add_ground(&f(), &a[1].coef(k), u, k)),
        "sub_ground" => edmp(&dmp_sub_ground(&f(), &a[1].coef(k), u, k)),
        "mul_ground" => edmp(&dmp_mul_ground(&f(), &a[1].coef(k), u, k)),
        "quo_ground" => res(dmp_quo_ground(&f(), &a[1].coef(k), u, k), |h| edmp(&h)),
        "exquo_ground" => res(dmp_exquo_ground(&f(), &a[1].coef(k), u, k), |h| edmp(&h)),
        "neg" => edmp(&dmp_neg(&f(), u, k)),
        "abs" => edmp(&dmp_abs(&f(), u, k)),
        "add" => edmp(&dmp_add(&f(), &g(), u, k)),
        "sub" => edmp(&dmp_sub(&f(), &g(), u, k)),
        "mul" => edmp(&dmp_mul(&f(), &g(), u, k)),
        "sqr" => edmp(&dmp_sqr(&f(), u, k)),
        "pow" => edmp(&dmp_pow(&f(), a[1].usize(), u, k)),
        "add_mul" => edmp(&dmp_add_mul(&f(), &g(), &a[2].dmp(u, k), u, k)),
        "sub_mul" => edmp(&dmp_sub_mul(&f(), &g(), &a[2].dmp(u, k), u, k)),
        "pdiv" => res(dmp_pdiv(&f(), &g(), u, k), |(q, r)| pair(&q, &r)),
        "prem" => res(dmp_prem(&f(), &g(), u, k), |h| edmp(&h)),
        "pquo" => res(dmp_pquo(&f(), &g(), u, k), |h| edmp(&h)),
        "pexquo" => res(dmp_pexquo(&f(), &g(), u, k), |h| edmp(&h)),
        "rr_div" => res(dmp_rr_div(&f(), &g(), u, k), |(q, r)| pair(&q, &r)),
        "ff_div" => res(dmp_ff_div(&f(), &g(), u, k), |(q, r)| pair(&q, &r)),
        "div" => res(dmp_div(&f(), &g(), u, k), |(q, r)| pair(&q, &r)),
        "rem" => res(dmp_rem(&f(), &g(), u, k), |h| edmp(&h)),
        "quo" => res(dmp_quo(&f(), &g(), u, k), |h| edmp(&h)),
        "exquo" => res(dmp_exquo(&f(), &g(), u, k), |h| edmp(&h)),
        "max_norm" => ec(&dmp_max_norm(&f(), u, k)),
        "l1_norm" => ec(&dmp_l1_norm(&f(), u, k)),
        "l2_norm_squared" => ec(&dmp_l2_norm_squared(&f(), u, k)),
        "expand" => {
            let ps: Vec<Dmp> = a[0].items().iter().map(|p| p.dmp(u, k)).collect();
            edmp(&dmp_expand(&ps, u, k))
        }

        "integrate" => res(dmp_integrate(&f(), a[1].usize(), u, k), |h| edmp(&h)),
        "integrate_in" => res(
            dmp_integrate_in(&f(), a[1].usize(), a[2].usize(), u, k),
            |h| edmp(&h),
        ),
        "diff" => edmp(&dmp_diff(&f(), a[1].usize(), u, k)),
        "diff_in" => res(dmp_diff_in(&f(), a[1].usize(), a[2].usize(), u, k), |h| {
            edmp(&h)
        }),
        "dup_eval" => ec(&dup_eval(&a[0].dup(k), &a[1].coef(k), k)),
        "eval" => edmp(&dmp_eval(&f(), &a[1].coef(k), u, k)),
        "eval_in" => res(dmp_eval_in(&f(), &a[1].coef(k), a[2].usize(), u, k), |h| {
            edmp(&h)
        }),
        "eval_tail" => edmp(&dmp_eval_tail(&f(), &a[1].dup(k), u, k)),
        "eval_tail_ground" => ec(&dmp_eval_tail_ground(&f(), &a[1].dup(k), u, k)),
        "diff_eval_in" => res(
            dmp_diff_eval_in(&f(), a[1].usize(), &a[2].coef(k), a[3].usize(), u, k),
            |h| edmp(&h),
        ),
        "trunc" => res(dup_trunc(&a[0].dup(k), &a[1].coef(k), k), |h| edup(&h)),
        "dmp_trunc" => res(dmp_trunc(&f(), &a[1].dmp(u - 1, k), u, k), |h| edmp(&h)),
        "ground_trunc" => res(dmp_ground_trunc(&f(), &a[1].coef(k), u, k), |h| edmp(&h)),
        "ground_monic" => res(dmp_ground_monic(&f(), u, k), |h| edmp(&h)),
        "ground_content" => ec(&dmp_ground_content(&f(), u, k)),
        "ground_primitive" => res(dmp_ground_primitive(&f(), u, k), |(c, h)| {
            format!("({};{})", ec(&c), edmp(&h))
        }),
        "ground_extract" => res(dmp_ground_extract(&f(), &g(), u, k), |(c, p, q)| {
            format!("({};{};{})", ec(&c), edmp(&p), edmp(&q))
        }),
        "real_imag" => {
            let (p, q) = dup_real_imag(&a[0].dup(k), k);
            pair(&p, &q)
        }
        "mirror" => edup(&dup_mirror(&a[0].dup(k), k)),
        "scale" => edup(&dup_scale(&a[0].dup(k), &a[1].coef(k), k)),
        "shift" => edup(&dup_shift(&a[0].dup(k), &a[1].coef(k), k)),
        "shift_multi" => edmp(&dmp_shift(&f(), &a[1].dup(k), u, k)),
        "transform" => edup(&dup_transform(&a[0].dup(k), &a[1].dup(k), &a[2].dup(k), k)),
        "compose" => edmp(&dmp_compose(&f(), &g(), u, k)),
        "decompose" => res(dup_decompose(&a[0].dup(k), k), |fs| {
            format!("[{}]", join(&fs, |p| edup(p), ","))
        }),
        "sign_variations" => res(dup_sign_variations(&a[0].dup(k), k), |n| n.to_string()),
        "revert" => res(dup_revert(&a[0].dup(k), a[1].usize(), k), |h| edup(&h)),
        "clear_denoms" | "clear_denoms_c" => {
            let (c, h) = dmp_clear_denoms(&f(), u, k, None, op == "clear_denoms_c");
            format!("({};{})", ec(&c), edmp(&h))
        }

        "half_gcdex" => res(dup_half_gcdex(&a[0].dup(k), &a[1].dup(k), k), |(s, h)| {
            format!("({};{})", edup(&s), edup(&h))
        }),
        "gcdex" => res(dup_gcdex(&a[0].dup(k), &a[1].dup(k), k), |(s, t, h)| {
            format!("({};{};{})", edup(&s), edup(&t), edup(&h))
        }),
        "invert" => res(dup_invert(&a[0].dup(k), &a[1].dup(k), k), |h| edup(&h)),
        "euclidean_prs" => res(dup_euclidean_prs(&a[0].dup(k), &a[1].dup(k), k), |r| {
            elistp(&r)
        }),
        "primitive_prs" => res(dup_primitive_prs(&a[0].dup(k), &a[1].dup(k), k), |r| {
            elistp(&r)
        }),
        "dup_subres" => res(
            dup_inner_subresultants(&a[0].dup(k), &a[1].dup(k), k),
            |(r, s)| format!("({};{})", elistp(&r), edup(&s)),
        ),
        "dup_prs_resultant" => res(
            dup_prs_resultant(&a[0].dup(k), &a[1].dup(k), k),
            |(c, r)| format!("({};{})", ec(&c), elistp(&r)),
        ),
        "dup_discriminant" => res(dup_discriminant(&a[0].dup(k), k), |c| ec(&c)),
        "subres" => res(dmp_inner_subresultants(&f(), &g(), u, k), |(r, s)| {
            format!("({};{})", elistd(&r), elistd(&s))
        }),
        "prs_resultant" => res(dmp_prs_resultant(&f(), &g(), u, k), |(c, r)| {
            format!("({};{})", edmp(&c), elistd(&r))
        }),
        "resultant" => res(dmp_resultant(&f(), &g(), u, k), |h| edmp(&h)),
        "discriminant" => res(dmp_discriminant(&f(), u, k), |h| edmp(&h)),
        "content" => res(dmp_content(&f(), u, k), |h| edmp(&h)),
        "primitive" => res(dmp_primitive(&f(), u, k), |(c, h)| pair(&c, &h)),
        "rr_prs_gcd" => res(dmp_rr_prs_gcd(&f(), &g(), u, k), |t| egcd(&t)),
        "ff_prs_gcd" => res(dmp_ff_prs_gcd(&f(), &g(), u, k), |t| egcd(&t)),
        "zz_heu_gcd" => res(dmp_zz_heu_gcd(&f(), &g(), u, k), |t| egcd(&t)),
        "qq_heu_gcd" => res(dmp_qq_heu_gcd(&f(), &g(), u, k), |t| egcd(&t)),
        "inner_gcd" => res(dmp_inner_gcd(&f(), &g(), u, k), |t| egcd(&t)),
        "lcm" => res(dmp_lcm(&f(), &g(), u, k), |h| edmp(&h)),
        "cancel" => res(dmp_cancel(&f(), &g(), u, k), |(p, q)| pair(&p, &q)),
        "cancel_parts" => res(dmp_cancel_parts(&f(), &g(), u, k), |(cp, cq, p, q)| {
            format!("({};{};{};{})", ec(&cp), ec(&cq), edmp(&p), edmp(&q))
        }),

        "sqf_p" => res(dmp_sqf_p(&f(), u, k), ebool),
        "sqf_part" => res(dmp_sqf_part(&f(), u, k), |h| edmp(&h)),
        "inject" | "inject_front" => {
            let (g, w) = dmp_inject(&f(), u, k, op == "inject_front");
            format!("({};{w})", edmp(&g))
        }
        "eject" => {
            let Dom::Poly(r) = k else { panic!() };
            edmp(&dmp_eject(&a[0].dmp(u, &r.dom), u, k, false))
        }
        "sqf_list" | "sqf_list_all" => {
            res(dmp_sqf_list(&f(), u, k, op == "sqf_list_all"), |(c, fs)| {
                format!("({};{})", ec(&c), efacs(&fs))
            })
        }
        "sqf_list_include" => res(dmp_sqf_list_include(&f(), u, k, false), |fs| efacs(&fs)),
        "gff_list" => res(dup_gff_list(&a[0].dup(k), k), |fs| {
            let fs: Vec<(Dmp, usize)> = fs.into_iter().map(|(p, m)| (Dmp::L(p), m)).collect();
            efacs(&fs)
        }),

        "factor_list" => res(dmp_factor_list(&f(), u, k), |(c, fs)| {
            format!("({};{})", ec(&c), efacs(&fs))
        }),
        "factor_list_include" => res(dmp_factor_list_include(&f(), u, k), |fs| efacs(&fs)),
        "irreducible_p" => res(dmp_irreducible_p(&f(), u, k), ebool),
        "zz_factor" => res(dmp_zz_factor(&f(), u), |(c, fs)| {
            format!("({};{})", ec(&c), efacs(&fs))
        }),
        "zz_mignotte_bound" => dup_zz_mignotte_bound(&a[0].dup(k)).to_string(),
        "dmp_zz_mignotte_bound" => dmp_zz_mignotte_bound(&f(), u).to_string(),
        "cyclotomic_p" => res(dup_cyclotomic_p(&a[0].dup(k), k, false), ebool),
        "zz_zassenhaus" => res(dup_zz_zassenhaus(&a[0].dup(k)), |fs| elistp(&fs)),
        "zz_factor_sqf" => res(dup_zz_factor_sqf(&a[0].dup(k)), |(c, fs)| {
            format!("({};{})", ec(&c), elistp(&fs))
        }),
        "cyclotomic_factor" => res(dup_zz_cyclotomic_factor(&a[0].dup(k)), |fs| match fs {
            Some(fs) => elistp(&fs),
            None => "None".into(),
        }),
        "cyclotomic_poly" => res(dup_zz_cyclotomic_poly(a[0].usize() as u64), |h| edup(&h)),
        "chebyshevt" => edup(&dup_chebyshevt(a[0].usize(), k)),
        "chebyshevu" => edup(&dup_chebyshevu(a[0].usize(), k)),
        "hermite" => edup(&dup_hermite(a[0].usize(), k)),
        "hermite_prob" => edup(&dup_hermite_prob(a[0].usize(), k)),
        "legendre" => res(dup_legendre(a[0].usize(), k), |h| edup(&h)),
        "spherical_bessel_fn" => edup(&dup_spherical_bessel_fn(a[0].usize(), k)),
        "spherical_bessel_fn_minus" => edup(&dup_spherical_bessel_fn_minus(a[0].usize(), k)),
        "jacobi" => res(
            dup_jacobi(a[0].usize(), &a[1].coef(k), &a[2].coef(k), k),
            |h| edup(&h),
        ),
        "gegenbauer" => res(dup_gegenbauer(a[0].usize(), &a[1].coef(k), k), |h| edup(&h)),
        "laguerre" => res(dup_laguerre(a[0].usize(), &a[1].coef(k), k), |h| edup(&h)),
        "hensel_lift" => {
            let fs: Vec<Vec<Coef>> = a[2].items().iter().map(|x| x.dup(k)).collect();
            res(
                dup_zz_hensel_lift(a[0].usize() as u64, &a[1].dup(k), &fs, a[3].usize()),
                |gs| elistp(&gs),
            )
        }
        _ => panic!("unknown op {op}"),
    }
}

fn parse_dom(d: &str) -> Dom {
    match d {
        "ZZ" => Dom::ZZ,
        "QQ" => Dom::QQ,
        "ZZ_I" => Dom::ZZ_I,
        "QQ_I" => Dom::QQ_I,
        _ if d.starts_with("RR") => Dom::RR(d[2..].parse().unwrap_or(53)),
        _ if d.starts_with("CC") => Dom::CC(d[2..].parse().unwrap_or(53)),
        _ if d.ends_with(')') => {
            let (g, rest) = d.split_once('(').expect("domain");
            let names = rest.strip_suffix(')').unwrap();
            let gens = names.split(',').map(Gen::named).collect();
            Dom::Frac(PolyRing::new(gens, parse_dom(g)))
        }
        _ => {
            let (g, rest) = d.split_once('[').expect("domain");
            let names = rest.strip_suffix(']').unwrap();
            let gens = names.split(',').map(Gen::named).collect();
            Dom::Poly(PolyRing::new(gens, parse_dom(g)))
        }
    }
}

fn run_sparse(op: &str, k: &Dom, a: &[V]) -> String {
    let Dom::Poly(r) = k else {
        panic!("sparse op over {k:?}")
    };
    let f = || a[0].spoly(r);
    let g = || a[1].spoly(r);
    let three = |(x, y, z): (SPoly, SPoly, SPoly)| format!("({};{};{})", esp(&x), esp(&y), esp(&z));
    match op {
        "s_add" => esp(&f().add(&g())),
        "s_sub" => esp(&f().sub(&g())),
        "s_mul" => esp(&f().mul(&g())),
        "s_div" => res(f().div(&g()), |(q, r)| format!("({};{})", esp(&q), esp(&r))),
        "s_rem" => res(f().rem(&g()), |h| esp(&h)),
        "s_quo" => res(f().quo(&g()), |h| esp(&h)),
        "s_exquo" => res(f().exquo(&g()), |h| esp(&h)),
        "s_gcd" => res(f().gcd(&g()), |h| esp(&h)),
        "s_cofactors" => res(f().cofactors(&g()), three),
        "s_lcm" => res(f().lcm(&g()), |h| esp(&h)),
        "s_cancel" => res(f().cancel(&g()), |(p, q)| {
            format!("({};{})", esp(&p), esp(&q))
        }),
        "s_pow" => res(f().checked_pow(a[1].usize()), |h| esp(&h)),
        "s_content" => ec(&f().content()),
        "s_primitive" => res(f().primitive(), |(c, h)| {
            format!("({};{})", ec(&c), esp(&h))
        }),
        "s_monic" => res(f().monic(), |h| esp(&h)),
        "s_clear_denoms" => {
            let (c, h) = f().clear_denoms();
            format!("({};{})", ec(&c), esp(&h))
        }
        "s_max_norm" => ec(&f().max_norm()),
        "s_lc" => ec(&f().lc()),
        "s_quo_ground" => res(f().quo_ground(&a[1].coef(&r.dom)), |h| esp(&h)),
        "s_trunc_ground" => res(f().trunc_ground(&a[1].coef(&r.dom)), |h| esp(&h)),
        _ => panic!("unknown op {op}"),
    }
}

// Master #30680: keep every 1.14 vector and its old expected error intact.
// These exact 22 inputs (316 occurrences) now have the reviewed zero LCM.
// Do not broaden this into generic error/result normalization.
fn adopted_zero_lcm(lhs: &str, old: &str) -> Option<&'static str> {
    let expected = match lhs {
        "lcm QQ 0 [] []" | "lcm QQ_I 0 [] []" | "lcm RR 0 [] []" | "lcm RR100 0 [] []"
        | "lcm CC 0 [] []" | "lcm CC80 0 [] []" => "[]",
        "lcm ZZ 1 [[]] [[]]"
        | "lcm QQ 1 [[]] [[]]"
        | "lcm ZZ_I 1 [[]] [[]]"
        | "lcm QQ_I 1 [[]] [[]]"
        | "lcm RR 1 [[]] [[]]"
        | "lcm RR100 1 [[]] [[]]"
        | "lcm CC 1 [[]] [[]]"
        | "lcm CC80 1 [[]] [[]]" => "[[]]",
        "lcm ZZ 2 [[[]]] [[[]]]" | "lcm QQ 2 [[[]]] [[[]]]" => "[[[]]]",
        "s_lcm ZZ[x] 0 {} {}"
        | "s_lcm QQ[x] 0 {} {}"
        | "s_lcm ZZ[x,y] 0 {} {}"
        | "s_lcm QQ[x,y] 0 {} {}"
        | "s_lcm ZZ[x,y,z] 0 {} {}"
        | "s_lcm QQ[x,y,z] 0 {} {}" => "{}",
        _ => return None,
    };
    assert_eq!(
        old, "err:ZeroDivisionError",
        "obsolete #30680 adoption: {lhs}"
    );
    Some(expected)
}

fn same_vector_output(lhs: &str, want: &str, got: &str) -> bool {
    if want == got {
        return true;
    }
    // Raw recombination has no factor-order contract under D3. Only the
    // outer order is immaterial: signs, coefficients and multiplicities
    // must all match. Factor-list outputs still compare in exact order.
    if !lhs.starts_with("zz_zassenhaus ") || !want.starts_with('[') || !got.starts_with('[') {
        return false;
    }
    let (V::List(mut want), V::List(mut got)) = (parse(want), parse(got)) else {
        return false;
    };
    want.sort_unstable();
    got.sort_unstable();
    want == got
}

#[test]
#[ignore = "nightly: exhaustive stored polynomial vector corpus"]
fn sympy_vectors() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../bela-polys/tests/data/vectors.txt");
    let data = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read vector fixture {}: {error}", path.display()));
    std::panic::set_hook(Box::new(|_| {}));
    let lines: Vec<_> = data.lines().collect();
    let n = lines.len();
    // Profiling retains serial case/cache history. Ordinary tests distribute
    // independent exact-polynomial cases, never the numerical vector batches.
    let timed = std::env::var_os("BELA_POLYS_VECTOR_TIMINGS").is_some();
    let setting = |name: &str| {
        std::env::var(name)
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|n| *n > 0)
    };
    let budget = setting("RUST_TEST_THREADS")
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from));
    let threads = if timed {
        1
    } else {
        setting("BELA_POLYS_VECTOR_THREADS")
            .unwrap_or(4)
            .min(budget)
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let adopted = std::sync::atomic::AtomicUsize::new(0);
    let batches = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                let (next, lines, adopted) = (&next, &lines, &adopted);
                scope.spawn(move || {
                    let mut failures = vec![];
                    let mut timings = vec![];
                    loop {
                        let start = next.fetch_add(32, std::sync::atomic::Ordering::Relaxed);
                        if start >= lines.len() {
                            break;
                        }
                        for (offset, line) in
                            lines[start..lines.len().min(start + 32)].iter().enumerate()
                        {
                            let number = start + offset + 1;
                            let timer = timed.then(std::time::Instant::now);
                            let (lhs, old) = line.split_once(" => ").unwrap();
                            let want = if let Some(expected) = adopted_zero_lcm(lhs, old) {
                                adopted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                expected
                            } else {
                                old
                            };
                            let got =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    let mut parts = lhs.split(' ');
                                    let op = parts.next().unwrap();
                                    let k = parse_dom(parts.next().unwrap());
                                    let u: usize = parts.next().unwrap().parse().unwrap();
                                    let args: Vec<V> = parts.map(parse).collect();
                                    run(op, &k, u, &args)
                                }))
                                .unwrap_or_else(|e| {
                                    let msg = e
                                        .downcast_ref::<String>()
                                        .cloned()
                                        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                                        .unwrap_or_default();
                                    format!("panic: {msg}")
                                });
                            if let Some(timer) = timer {
                                timings.push((timer.elapsed(), number, lhs));
                            }
                            if !same_vector_output(lhs, want, &got) {
                                failures.push((
                                    number,
                                    format!("{lhs}\n   want {want}\n    got {got}"),
                                ));
                            }
                        }
                    }
                    (failures, timings)
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().expect("polynomial vector worker"))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        adopted.load(std::sync::atomic::Ordering::Relaxed),
        316,
        "review the exact #30680 vector manifest when changing the corpus"
    );
    let (mut failures, mut timings) = (vec![], vec![]);
    for (f, t) in batches {
        failures.extend(f);
        timings.extend(t);
    }
    failures.sort_by_key(|(line, _)| *line);
    let failures: Vec<_> = failures.into_iter().map(|(_, message)| message).collect();
    drop(std::panic::take_hook());
    if timed {
        let mut groups = std::collections::BTreeMap::new();
        for (elapsed, _, lhs) in &timings {
            let mut parts = lhs.split(' ');
            let key = (parts.next().unwrap(), parts.next().unwrap());
            let entry = groups.entry(key).or_insert((std::time::Duration::ZERO, 0));
            entry.0 += *elapsed;
            entry.1 += 1;
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|(_, (elapsed, _))| std::cmp::Reverse(*elapsed));
        eprintln!("\nSlowest 30 polynomial vector operation/domain groups ({n} cases):");
        for ((op, domain), (elapsed, count)) in groups.into_iter().take(30) {
            eprintln!(
                "{:9.4}s {count:6} cases  {op} {domain}",
                elapsed.as_secs_f64()
            );
        }
        timings.sort_by_key(|(elapsed, _, _)| std::cmp::Reverse(*elapsed));
        eprintln!("\nSlowest 30 individual polynomial vectors (data/vectors.txt line numbers):");
        for (elapsed, line, lhs) in timings.into_iter().take(30) {
            let preview: String = lhs.chars().take(160).collect();
            eprintln!("{:9.4}s line {line:6}  {preview}", elapsed.as_secs_f64());
        }
    }
    let shown: Vec<_> = failures.iter().take(15).collect();
    assert!(
        failures.is_empty(),
        "{} of {n} vectors differ:\n{}",
        failures.len(),
        shown
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}
