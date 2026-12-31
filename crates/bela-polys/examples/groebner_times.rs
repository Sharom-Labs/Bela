//! Times of the reduced Groebner basis of one system, in degree reverse
//! lexicographic order unless another one is named.
//!
//! `groebner_times SYSTEM P ALGORITHM [ORDER [REPEAT]]`: the system is `katsura-n`,
//! `cyclic-n`, `eco-n`, `noon-n`, or a file with one polynomial a line, its
//! terms as `coefficient:exponent,exponent,...` with spaces between them; `P`
//! is a prime, or 0 for the rational numbers; the algorithm is `buchberger`,
//! `f5b`, or `default`. The time is that of one of `REPEAT` runs;
//! 0 prints the basis instead, a polynomial a line, as a file has it.
use std::time::Instant;

use bela_polys::domain::{Coef, Dom};
use bela_polys::ff::FFDom;
use bela_polys::groebnertools::{Method, buchberger, f5b, groebner};
use bela_polys::rings::{Gen, MonomialOrder, PolyRing, SPoly};
use num_bigint::BigInt;
use num_rational::BigRational;

#[path = "../src/f4/tests/systems.rs"]
mod systems;

type Rational = Vec<Vec<(Vec<usize>, BigRational)>>;

fn read(name: &str) -> Rational {
    let family = |f: fn(usize) -> systems::System, n: &str| {
        f(n.parse().expect("a size"))
            .into_iter()
            .map(|p| {
                p.into_iter()
                    .map(|(m, c)| (m, BigRational::from_integer(c.into())))
                    .collect()
            })
            .collect()
    };
    match name.split_once('-') {
        Some(("katsura", n)) => family(systems::katsura, n),
        Some(("cyclic", n)) => family(systems::cyclic, n),
        Some(("eco", n)) => family(systems::eco, n),
        Some(("noon", n)) => family(systems::noon, n),
        _ => std::fs::read_to_string(name)
            .expect("a file of polynomials")
            .lines()
            .map(|line| {
                line.split_whitespace()
                    .map(|term| {
                        let (c, m) = term.split_once(':').expect("a term");
                        let m = m.split(',').map(|e| e.parse().expect("an exponent"));
                        (m.collect(), c.parse().expect("a coefficient"))
                    })
                    .collect()
            })
            .collect(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let system = read(&args[1]);
    let p: u64 = args[2].parse().expect("a prime or 0");
    let order = args.get(4).map_or(MonomialOrder::Grevlex, |o| {
        MonomialOrder::from_name(o).expect("an order")
    });
    let dom = match p {
        0 => Dom::QQ,
        _ => Dom::FF(FFDom::new(p.into(), true).into()),
    };
    let symbols = (0..system[0][0].0.len()).map(|i| Gen::named(&format!("x{i}")));
    let ring = PolyRing::with_order(symbols.collect(), dom.clone(), order);
    let polys: Vec<SPoly> = system
        .into_iter()
        .map(|f| {
            SPoly::from_terms(
                &ring,
                f.into_iter().map(|(m, c)| {
                    let part = |n: &BigInt| {
                        let n = Coef::Int(n.clone());
                        dom.convert_from(&n, &Dom::ZZ).expect("a residue")
                    };
                    let c = dom.quo(&part(c.numer()), &part(c.denom()));
                    (m, c.expect("a prime that divides no denominator"))
                }),
            )
        })
        .collect();
    let repeat: u32 = args.get(5).map_or(1, |n| n.parse().expect("a number"));
    let mut basis = vec![];
    let start = Instant::now();
    for _ in 0..repeat.max(1) {
        basis = match args[3].as_str() {
            "buchberger" => buchberger(&polys, &ring),
            "f5b" => f5b(&polys, &ring),
            _ => groebner(&polys, &ring, Method::Buchberger),
        }
        .expect("a basis");
    }
    let time = start.elapsed().as_secs_f64() / f64::from(repeat);
    if repeat == 0 {
        for f in &basis {
            let term = |(m, c): (Vec<usize>, Coef)| {
                let m: Vec<String> = m.iter().map(usize::to_string).collect();
                let c = match c {
                    Coef::Mod(c) => c.to_string(),
                    Coef::Rat(c) => c.to_string(),
                    c => format!("{c:?}"),
                };
                format!("{c}:{}", m.join(","))
            };
            let terms: Vec<String> = f.ordered_terms().into_iter().map(term).collect();
            println!("{}", terms.join(" "));
        }
        return;
    }
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    for (m, c) in basis.iter().flat_map(|f| f.ordered_terms()) {
        for b in format!("{m:?}{c:?}").bytes() {
            digest = (digest ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    println!(
        "{} {} {} {time:.6} s, {} polynomials, {} terms, {digest:016x}",
        args[1],
        args[2],
        args[3],
        basis.len(),
        basis.iter().map(|f| f.terms.len()).sum::<usize>(),
    );
}
