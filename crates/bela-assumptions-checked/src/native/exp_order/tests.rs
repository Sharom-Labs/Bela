use super::*;
use serde_json::Value;
use std::time::Instant;
use bela_core::Context;

fn relation(ctx: &Context, vars: &[Expr], row: &Value, exponential: bool) -> Expr {
    let row = row.as_array().unwrap();
    let term = |i: usize| {
        let var = &vars[row[i].as_u64().unwrap() as usize];
        let c = ctx.integer(row[i + 1].as_i64().unwrap());
        let term = ctx.add_([var.clone(), c].into());
        if !exponential {
            term
        } else if term == ctx.zero() {
            ctx.one()
        } else {
            ctx.func_unevaluated(Func::Exp, &[term]).unwrap()
        }
    };
    let k = if row[4].as_bool().unwrap() {
        Compound::StrictLessThan
    } else {
        Compound::LessThan
    };
    ctx.logic_unevaluated(k, vec![term(0), term(2)]).unwrap()
}

fn fixtures(ctx: &Context) -> Vec<(Expr, Vec<Expr>, bool)> {
    let data: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/testdata/exp_order.json"
    )))
    .unwrap();
    let mut vars = vec![ctx.zero()];
    vars.extend(
        ["x", "y", "z", "w"].map(|name| ctx.symbol_with(name, &[(Fact::Real, true)]).unwrap()),
    );
    data.as_array()
        .unwrap()
        .iter()
        .map(|case| {
            (
                relation(ctx, &vars, &case["query"], true),
                case["premises"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|row| relation(ctx, &vars, row, false))
                    .collect(),
                case["answer"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[test]
fn corpus_and_timing() {
    let ctx = Context::new();
    let cases = fixtures(&ctx);
    let proofs: Vec<_> = cases
        .iter()
        .map(|(q, p, expected)| {
            let cert =
                super::super::ask(q, p).unwrap_or_else(|| panic!("missing certificate for {q}"));
            assert_eq!(cert.replay(), Some(*expected));
            cert
        })
        .collect();
    let rounds = 100;
    let start = Instant::now();
    for _ in 0..rounds {
        for (q, p, expected) in &cases {
            assert!(
                std::hint::black_box(super::super::ask(q, p)).is_some(),
                "{q}: {expected}"
            );
        }
    }
    let produce = start.elapsed();
    let start = Instant::now();
    for _ in 0..rounds {
        for cert in &proofs {
            assert!(std::hint::black_box(cert.replay()).is_some());
        }
    }
    eprintln!(
        "exp_order: {} cases, {} iterations: {:.2} us/ask incl. check, {:.2} us/replay",
        cases.len(),
        rounds,
        produce.as_secs_f64() * 1e6 / (rounds * cases.len()) as f64,
        start.elapsed().as_secs_f64() * 1e6 / (rounds * cases.len()) as f64
    );
}

#[test]
fn bad_context_and_corruption_fail_closed() {
    let ctx = Context::new();
    let mut cases = fixtures(&ctx);
    let (q, mut p, _) = cases.swap_remove(8);
    let cert = super::super::ask(&q, &p).unwrap();
    let Trace::ExpOrder(proof) = &cert.0 else {
        panic!("wrong trace")
    };
    assert_eq!(proof.sum.len(), 3);
    let mut wrong = cert.clone();
    wrong.1 += 1;
    assert_eq!(wrong.replay(), None);
    for corrupt in [0, 1, 2, 3, 4] {
        let mut bad = proof.clone();
        match corrupt {
            0 => bad.sum[0].0 = usize::MAX,
            1 => bad.sum[0].1 = rational(-1),
            2 => bad.model.fill(rational(0)),
            3 => bad.right.1 -= rational(1),
            _ => bad.negative = !bad.negative,
        }
        assert_eq!(bad.replay(), None);
    }
    assert!(super::super::ask(&q, &p[..2]).is_none());
    p.push(
        ctx.logic_unevaluated(Compound::StrictLessThan, vec![ctx.zero(), ctx.zero()])
            .unwrap(),
    );
    assert!(super::super::ask(&q, &p).is_none());
    assert!(super::super::ask(&q, &[Context::new().integer(3)]).is_none());
    let x = ctx.symbol("x");
    let exp = ctx.func_unevaluated(Func::Exp, &[x]).unwrap();
    let bad = ctx
        .logic_unevaluated(Compound::StrictLessThan, vec![ctx.one(), exp])
        .unwrap();
    assert!(super::super::ask(&bad, &[]).is_none());
}
