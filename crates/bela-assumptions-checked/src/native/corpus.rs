use super::ask;
use serde_json::Value;
use std::collections::BTreeSet;
use std::time::Instant;
use bela_core::{Compound, Context, Expr, Func, assume::Fact};

fn expr(ctx: &Context, value: &Value) -> Expr {
    if let Some(n) = value.as_i64() {
        return ctx.integer(n);
    }
    if let Some(s) = value.as_str() {
        return ctx.symbol_with(s, &[(Fact::Real, true)]).unwrap();
    }
    let row = value.as_array().unwrap();
    let op = row[0].as_str().unwrap();
    let args = &row[1..];
    if op == "rat" {
        return ctx
            .rational(args[0].as_i64().unwrap(), args[1].as_i64().unwrap())
            .unwrap();
    }
    let xs: Vec<_> = args.iter().map(|arg| expr(ctx, arg)).collect();
    match op {
        "add" => ctx.add_(xs),
        "mul" => ctx.mul_(xs),
        "pow" => ctx.pow_unevaluated(&xs[0], &xs[1]).unwrap(),
        "sqrt" => ctx
            .pow_unevaluated(&xs[0], &ctx.rational(1, 2).unwrap())
            .unwrap(),
        "log" | "exp" | "abs" | "min" | "max" => {
            let f = match op {
                "log" => Func::Log,
                "exp" => Func::Exp,
                "abs" => Func::Abs,
                "min" => Func::Min,
                _ => Func::Max,
            };
            ctx.func_unevaluated(f, &xs).unwrap()
        }
        _ => {
            let k = match op {
                "lt" => Compound::StrictLessThan,
                "le" => Compound::LessThan,
                "eq" => Compound::Equality,
                "ne" => Compound::Unequality,
                _ => panic!("unknown op {op}"),
            };
            ctx.logic_unevaluated(k, xs).unwrap()
        }
    }
}

#[test]
fn mined_corpus_and_timing() {
    let ctx = Context::new();
    let fixtures: Vec<Value> =
        serde_json::from_str(include_str!("../../testdata/native_order.json")).unwrap();
    assert!(fixtures.len() >= 300);
    assert_eq!(
        fixtures
            .iter()
            .map(|v| v["id"].as_str().unwrap())
            .collect::<BTreeSet<_>>()
            .len(),
        fixtures.len()
    );
    let cases: Vec<_> = fixtures
        .iter()
        .map(|fixture| {
            let query = expr(&ctx, &fixture["query"]);
            let facts: Vec<_> = fixture["premises"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| expr(&ctx, p))
                .collect();
            (
                fixture["id"].as_str().unwrap(),
                query,
                facts,
                fixture["answer"].as_bool().unwrap(),
            )
        })
        .collect();
    let start = Instant::now();
    let results: Vec<_> = cases.iter().map(|(_, q, p, _)| ask(q, p)).collect();
    let produce = start.elapsed();
    let start = Instant::now();
    let replay: Vec<_> = results
        .iter()
        .map(|c| c.as_ref().and_then(|p| p.replay()))
        .collect();
    let checked = start.elapsed();
    let mut wrong = 0;
    let mut missing = 0;
    let mut yes = 0;
    for ((id, q, p, expected), got) in cases.iter().zip(&replay) {
        match got {
            Some(v) if v == expected => yes += usize::from(*v),
            Some(_) => {
                wrong += 1;
                eprintln!("{id}: wrong: {q}: {got:?}, want {expected}, facts {p:?}");
            }
            None => {
                missing += 1;
                eprintln!("{id}: missing: {q}, facts {p:?}");
            }
        }
    }
    let n = cases.len();
    eprintln!(
        "native corpus: {n} cases; {} true, {} false, {missing} missing, {wrong} wrong; {:.1} us/ask (with check), {:.1} us/replay",
        yes,
        n - yes - missing - wrong,
        produce.as_secs_f64() * 1e6 / n as f64,
        checked.as_secs_f64() * 1e6 / n as f64
    );
    assert_eq!((missing, wrong), (0, 0));
}
