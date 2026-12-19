//! Checks against SymPy: `expected.txt` holds the output of SymPy 1.14's
//! `rootisolation` on the cases below, one `name => item | item ...` line
//! each, and every line produced here must match it.

use std::collections::HashMap;
use std::fmt::Display;
use std::time::Instant;

use num_bigint::BigInt;
use num_rational::BigRational;

use super::*;
use bela_polys::densearith::{dup_add_ground, dup_mul, dup_pow};
use bela_polys::domain::{Coef, Dom};
use bela_polys::orthopolys::{dup_chebyshevt, dup_legendre};

fn zz(c: &[i64]) -> Vec<Coef> {
    c.iter().map(|&a| Coef::int(a)).collect()
}

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

fn qi(n: i64) -> BigRational {
    q(n, 1)
}

/// `f` with coefficients `n/d` over `QQ`.
fn qq(c: &[(i64, i64)]) -> Vec<Coef> {
    c.iter().map(|&(n, d)| Coef::Rat(q(n, d))).collect()
}

fn big(n: BigInt) -> Coef {
    Coef::Int(n)
}

fn mul(fs: &[Vec<Coef>], k: &Dom) -> Vec<Coef> {
    fs.iter().fold(vec![k.one()], |a, f| dup_mul(&a, f, k))
}

fn iv((s, t): &Interval) -> String {
    format!("({s}, {t})")
}

fn pt((x, y): &Point) -> String {
    format!("({x}, {y})")
}

fn indices(ind: &Indices) -> String {
    let items: Vec<String> = ind.iter().map(|(i, k)| format!("({i}, {k})")).collect();
    format!("[{}]", items.join(", "))
}

fn opt<T: Display>(x: Option<T>) -> String {
    x.map_or("None".into(), |x| x.to_string())
}

fn mobius_args(r: &RealInterval) -> String {
    let ([a, b, c, d], neg, _) = r.args();
    let neg = if neg { "True" } else { "False" };
    format!("({a}, {b}, {c}, {d}, {neg})")
}

struct Out(Vec<String>);

impl Out {
    fn show<I: IntoIterator<Item = String>>(&mut self, name: &str, items: I) {
        let items: Vec<String> = items.into_iter().collect();
        self.0.push(format!("{name} => {}", items.join(" | ")));
    }
}

fn real_cases() -> Vec<(&'static str, Vec<Coef>, Dom)> {
    let z = Dom::ZZ;
    let wil = mul(&(1..=12).map(|i| zz(&[1, -i])).collect::<Vec<_>>(), &z);
    let ten30 = BigInt::from(10).pow(30);
    vec![
        ("c1", zz(&[1, 0, 1, 3]), Dom::ZZ),
        ("leg4", dup_legendre(4, &Dom::QQ).unwrap(), Dom::QQ),
        ("c3", zz(&[1, 0, 0, 0, -5, 12]), Dom::ZZ),
        ("c4", zz(&[4, 0, 16, 12, 0, 7]), Dom::ZZ),
        ("c5", zz(&[1, 0, -1, 0, -2]), Dom::ZZ),
        ("c6", zz(&[1, 0, -4, 1, 1]), Dom::ZZ),
        (
            "c7",
            qq(&[(1, 1), (-1, 3), (-3, 1), (1, 1), (0, 1)]),
            Dom::QQ,
        ),
        ("cheb9", dup_chebyshevt(9, &z), Dom::ZZ),
        ("wil", dup_add_ground(&wil, &z.one(), &z), Dom::ZZ),
        (
            "big",
            vec![big(ten30), Coef::int(0), Coef::int(-7), Coef::int(1)],
            Dom::ZZ,
        ),
    ]
}

fn complex_cases() -> Vec<(&'static str, Vec<Coef>, Dom)> {
    vec![
        ("k1", zz(&[1, 0, 10, 1]), Dom::ZZ),
        ("k2", zz(&[1, 0, 0, 0, -5, 12]), Dom::ZZ),
        ("k3", zz(&[1, 0, 0, 0, 1]), Dom::ZZ),
        ("k4", zz(&[1, 0, 0, 0, 0, -1, 1]), Dom::ZZ),
        ("k5", zz(&[1, 0, 0, 0, 0, 0, 0, 0, 0, -2, 3]), Dom::ZZ),
        ("k6", zz(&[4, 0, 16, 12, 0, 7]), Dom::ZZ),
        ("k7", zz(&[1, -3, 5, -15, 4, -12]), Dom::ZZ),
        ("k8", qq(&[(1, 1), (0, 1), (0, 1), (1, 2), (1, 3)]), Dom::QQ),
    ]
}

fn run_real(out: &mut Out) {
    let (eps, thousandth) = (q(1, 100), q(1, 1000));
    for (name, f, k) in real_cases() {
        let ivs = |v: Vec<Interval>| v.iter().map(iv).collect::<Vec<_>>();
        let sqf = |eps, inf, sup, fast| {
            ivs(dup_isolate_real_roots_sqf(&f, &k, eps, inf, sup, fast).unwrap())
        };
        out.show(&format!("sqf {name}"), sqf(None, None, None, false));
        out.show(&format!("sqf_fast {name}"), sqf(None, None, None, true));
        out.show(
            &format!("sqf_eps {name}"),
            sqf(Some(&eps), None, None, false),
        );
        out.show(
            &format!("sqf_bounds {name}"),
            sqf(None, Some(&q(-3, 2)), Some(&qi(1)), false),
        );
        let bb = dup_isolate_real_roots_sqf_blackbox(&f, &k, None, None, None, false).unwrap();
        out.show(
            &format!("bb_size {name}"),
            bb.iter().map(|r| r.refine_size(&thousandth).to_string()),
        );
        out.show(
            &format!("bb_step {name}"),
            bb.iter().map(|r| {
                let s = r.refine_step(3);
                format!("{s}{}", mobius_args(&s))
            }),
        );
        out.show(
            &format!("count {name}"),
            [
                dup_count_real_roots(&f, &k, None, None).unwrap(),
                dup_count_real_roots(&f, &k, Some(&qi(-1)), Some(&qi(2))).unwrap(),
                dup_count_real_roots(&f, &k, Some(&qi(0)), None).unwrap(),
            ]
            .map(|c| c.to_string()),
        );
        let (lo, hi) = ((qi(-1), qi(-1)), (qi(1), qi(2)));
        out.show(
            &format!("ccount {name}"),
            [
                dup_count_complex_roots(&f, &k, None, None, Exclude::Nothing).unwrap(),
                dup_count_complex_roots(&f, &k, Some(&lo), Some(&hi), Exclude::Nothing).unwrap(),
            ]
            .map(|c| c.to_string()),
        );
        let lmq = match k {
            Dom::ZZ => opt(dup_root_upper_bound(&f, &k).unwrap()),
            _ => "None".into(),
        };
        out.show(
            &format!("bounds {name}"),
            [
                lmq,
                dup_cauchy_upper_bound(&f, &k).unwrap().to_string(),
                dup_mignotte_sep_bound_squared(&f, &k).unwrap().to_string(),
            ],
        );
    }
}

fn run_complex(out: &mut Out) {
    let strs = |v: &[ComplexInterval]| v.iter().map(|c| c.to_string()).collect::<Vec<_>>();
    for (name, f, k) in complex_cases() {
        let cs = dup_isolate_complex_roots_sqf_blackbox(&f, &k, None, None, None).unwrap();
        out.show(&format!("cplx {name}"), strs(&cs));
        let e = dup_isolate_complex_roots_sqf_blackbox(&f, &k, Some(&q(1, 10)), None, None);
        out.show(&format!("cplx_eps {name}"), strs(&e.unwrap()));
        let b = dup_isolate_complex_roots_sqf_blackbox(&f, &k, None, Some(&q(-1, 2)), Some(&qi(3)));
        out.show(&format!("cplx_inf {name}"), strs(&b.unwrap()));
        let d = q(1, 100);
        out.show(
            &format!("cplx_size {name}"),
            cs.iter()
                .map(|c| c.refine_size(&d, &d).unwrap().to_string()),
        );
        out.show(
            &format!("cplx_size2 {name}"),
            cs.iter()
                .map(|c| c.refine_size(&q(1, 1000), &q(1, 20)).unwrap().to_string()),
        );
        out.show(
            &format!("cplx_step {name}"),
            cs.iter().map(|c| c.refine_step(4).unwrap().to_string()),
        );
        let boxes = [
            None,
            Some(((qi(0), qi(0)), (qi(2), qi(2)))),
            Some(((qi(-1), qi(-1)), (qi(1), qi(1)))),
        ];
        out.show(
            &format!("ccount {name}"),
            boxes.iter().map(|b| {
                let (lo, hi) = (b.as_ref().map(|b| &b.0), b.as_ref().map(|b| &b.1));
                dup_count_complex_roots(&f, &k, lo, hi, Exclude::Nothing)
                    .unwrap()
                    .to_string()
            }),
        );
    }
}

fn run_lists(out: &mut Out) {
    bela_polys_factor::install();
    let z = Dom::ZZ;
    let mults = |v: Vec<(Interval, usize)>| {
        v.iter()
            .map(|(i, k)| format!("({}, {k})", iv(i)))
            .collect::<Vec<_>>()
    };
    let f = mul(
        &[
            dup_pow(&zz(&[1, -1]), 2, &z),
            dup_pow(&zz(&[1, 0, -2]), 3, &z),
            zz(&[1, 0, 0]),
            zz(&[1, 3]),
        ],
        &z,
    );
    out.show(
        "nonsqf",
        mults(dup_isolate_real_roots(&f, &z, None, None, None, false).unwrap()),
    );
    let r = dup_isolate_real_roots(
        &f,
        &z,
        Some(&q(1, 10)),
        Some(&qi(-2)),
        Some(&q(3, 2)),
        false,
    );
    out.show("nonsqf_eps", mults(r.unwrap()));
    let f = dup_pow(&zz(&[1, 0, 0, -2]), 2, &z);
    out.show(
        "nonsqf1",
        mults(dup_isolate_real_roots(&f, &z, None, None, None, false).unwrap()),
    );

    let qd = Dom::QQ;
    let polys = vec![
        qq(&[(1, 1), (0, 1), (-2, 1)]),
        qq(&[(1, 1), (0, 1), (-1, 1), (0, 1)]),
        qq(&[(1, 1), (-2, 1), (1, 1)]),
        qq(&[(1, 1), (0, 1), (-9, 4)]),
    ];
    let lst = |v: Vec<(Interval, Indices)>| {
        v.iter()
            .map(|(i, ind)| format!("({}, {})", iv(i), indices(ind)))
            .collect::<Vec<_>>()
    };
    let l = |eps, inf, sup, strict, fast| {
        lst(dup_isolate_real_roots_list(&polys, &qd, eps, inf, sup, strict, fast).unwrap())
    };
    out.show("list", l(None, None, None, false, false));
    out.show("list_strict", l(None, None, None, true, false));
    out.show(
        "list_eps",
        l(Some(&q(1, 50)), Some(&qi(-1)), Some(&qi(2)), false, true),
    );

    let f = zz(&[1, 0, -3]);
    let rf =
        |s: i64, t: i64, eps: Option<&BigRational>, steps, disjoint: Option<&BigRational>, fast| {
            iv(&dup_refine_real_root(&f, &qi(s), &qi(t), &z, eps, steps, disjoint, fast).unwrap())
        };
    out.show(
        "refine",
        [
            rf(1, 2, Some(&q(1, 100)), None, None, false),
            rf(-2, -1, None, Some(5), None, false),
            rf(1, 2, Some(&q(1, 100)), Some(3), None, false),
            rf(-2, -1, None, None, Some(&q(-3, 2)), false),
            rf(1, 2, Some(&q(1, 1_000_000)), None, None, true),
        ],
    );
}

fn run_bounds(out: &mut Out) {
    let z = Dom::ZZ;
    let two1100 = BigInt::from(2).pow(1100);
    let three700 = BigInt::from(3).pow(700);
    let polys = [
        zz(&[1, -2, 1, -3]),
        zz(&[3, 0, -100, 1, 0, -7]),
        vec![
            Coef::int(1),
            Coef::int(0),
            Coef::int(0),
            big(-BigInt::from(10).pow(40)),
            Coef::int(3),
        ],
        vec![big(two1100), big(-three700), Coef::int(0), Coef::int(5)],
    ];
    for f in &polys {
        out.show(
            "lmq",
            [
                opt(dup_root_upper_bound(f, &z).unwrap()),
                opt(dup_root_lower_bound(f, &z).unwrap()),
            ],
        );
    }
    let s = dup_sturm(&qq(&[(1, 1), (-2, 1), (1, 1), (-3, 1)]), &Dom::QQ).unwrap();
    out.show(
        "sturm",
        s.iter().map(|p| {
            let cs: Vec<String> = p.iter().map(|c| c.to_string()).collect();
            format!("[{}]", cs.join(", "))
        }),
    );
    let c = dup_cauchy_lower_bound(&qq(&[(3, 1), (0, 1), (2, 1), (7, 1)]), &Dom::QQ).unwrap();
    out.show("cauchy_lower", [c.to_string()]);
    assert!(dup_cauchy_lower_bound(&zz(&[3, 0, 2, 7]), &z).is_err());
}

fn run_all_roots(out: &mut Out) {
    let z = Dom::ZZ;
    let corners = |(a, b): &(Point, Point)| format!("({}, {})", pt(a), pt(b));
    let (r, c) =
        dup_isolate_all_roots_sqf(&zz(&[1, 0, 0, 0, -5, 12]), &z, None, None, None, false).unwrap();
    out.show("all_sqf", r.iter().map(iv).chain(c.iter().map(corners)));
    let f = dup_pow(&zz(&[1, 0, 1, 1]), 2, &z);
    let (r, c) = dup_isolate_all_roots(&f, &z, None, None, None, false).unwrap();
    out.show(
        "all",
        r.iter()
            .map(|(i, k)| format!("({}, {k})", iv(i)))
            .chain(c.iter().map(|(i, k)| format!("({}, {k})", corners(i)))),
    );

    let cs = dup_isolate_complex_roots_sqf_blackbox(
        &zz(&[1, 0, 0, 0, 0, 0, 0, 0, 0, -2, 3]),
        &z,
        None,
        None,
        None,
    )
    .unwrap();
    let cs2 = dup_isolate_complex_roots_sqf_blackbox(
        &zz(&[101, 0, 0, 0, 0, 0, 0, 0, 0, -202, 300]),
        &z,
        None,
        None,
        None,
    )
    .unwrap();
    let (i, j) = (cs.last().unwrap(), cs2.last().unwrap());
    let (a, b) = i.refine_disjoint(j).unwrap();
    out.show("cdisjoint", [i, j, &a, &b].map(|c| c.to_string()));
    let (ri, rj) = (
        RootInterval::Complex(i.clone()),
        RootInterval::Complex(j.clone()),
    );
    let (ra, rb) = ri.refine_disjoint(&rj).unwrap();
    assert_eq!(
        (ra, rb),
        (RootInterval::Complex(a), RootInterval::Complex(b))
    );

    let rs = dup_isolate_real_roots_sqf_blackbox(&zz(&[1, 0, -3, 1]), &z, None, None, None, false)
        .unwrap();
    let f2 = qq(&[(1, 1), (0, 1), (-3, 1), (11, 10)]);
    let rs2 = dup_isolate_real_roots_sqf_blackbox(&f2, &Dom::QQ, None, None, None, false).unwrap();
    let (a, b) = rs[1].refine_disjoint(&rs2[1]);
    out.show(
        "rdisjoint",
        [
            rs[1].to_string(),
            rs2[1].to_string(),
            a.to_string(),
            b.to_string(),
            mobius_args(&a),
            mobius_args(&b),
        ],
    );
}

fn run_legendre(out: &mut Out) {
    let f = dup_legendre(64, &Dom::QQ).unwrap();
    let start = Instant::now();
    let r = dup_isolate_real_roots_sqf(&f, &Dom::QQ, None, None, None, false).unwrap();
    let took = start.elapsed();
    out.show("leg64", r.iter().map(iv));
    assert!(took.as_secs_f64() < 1.0, "legendre(64) took {took:?}");
}

#[test]
fn rootisolation_matches_sympy() {
    let mut out = Out(vec![]);
    run_real(&mut out);
    run_complex(&mut out);
    run_lists(&mut out);
    run_bounds(&mut out);
    run_all_roots(&mut out);
    run_legendre(&mut out);

    let expected = include_str!("expected.txt");
    let mut want: HashMap<&str, Vec<&str>> = HashMap::new();
    for line in expected.lines() {
        let (k, v) = line.split_once(" => ").unwrap_or((line, ""));
        want.entry(k).or_default().push(v);
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut failures = vec![];
    for line in &out.0 {
        let (k, v) = line.split_once(" => ").unwrap();
        let n = seen.entry(k.to_string()).or_default();
        let w = want.get(k).and_then(|w| w.get(*n)).copied();
        *n += 1;
        if w != Some(v) {
            failures.push(format!(
                "{k}\n  got  {v}\n  want {}",
                w.unwrap_or("<missing>")
            ));
        }
    }
    assert_eq!(out.0.len(), expected.lines().count(), "line count");
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn py_log2_matches_python() {
    use super::bounds::py_log2;
    // math.log(n, 2) from CPython.
    assert_eq!(py_log2(&BigInt::from(8)), 3.0);
    assert_eq!(py_log2(&(BigInt::from(1) << 29)), 29.000000000000004);
    assert_eq!(py_log2(&BigInt::from(1000)), 9.965784284662087);
    assert_eq!(
        py_log2(&((BigInt::from(1) << 2000) + 7)),
        1999.9999999999998
    );
    assert_eq!(py_log2(&BigInt::from(3).pow(1000)), 1584.9625007211562);
}

#[test]
fn real_interval_rejects_straddling_zero() {
    assert!(RealInterval::new(&qi(-1), &qi(1), &[1.into(), 0.into(), (-2).into()]).is_err());
}
