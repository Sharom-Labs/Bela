//! Exact guarded contractions. Match concrete shapes, never sampled identities.
use crate::rules::Edge;
use bela_assumptions_checked::rewrite_guards::{Goal, prove, rational};
use bela_core::{Context, Expr, Func, Node};

fn fun(e: &Expr, f: Func) -> Option<&Expr> {
    match e.node() {
        Node::Func(g, a) if *g == f && a.len() == 1 => Some(&a[0]),
        _ => None,
    }
}
fn unary(c: &Context, f: Func, x: &Expr) -> Option<Expr> {
    c.func(f, std::slice::from_ref(x)).ok()
}
fn scale(c: &Context, x: &Expr, n: i64) -> Option<Expr> {
    c.mul([c.integer(n), x.clone()]).ok()
}
fn terms(e: &Expr) -> &[Expr] {
    if let Node::Add(a) = e.node() {
        a
    } else {
        std::slice::from_ref(e)
    }
}
fn split(e: &Expr) -> (i64, &[Expr]) {
    if let Node::Mul(a) = e.node() {
        if let Some((n, 1)) = a.first().and_then(rational) {
            return (n, &a[1..]);
        }
        return (1, a);
    }
    (1, std::slice::from_ref(e))
}
fn edge(rule: &'static str, value: Expr, domain: &[&Expr]) -> Option<Edge> {
    Some(Edge {
        rule,
        value,
        proofs: domain
            .iter()
            .map(|e| prove(Goal::TotalReal((*e).clone())))
            .collect::<Option<_>>()?,
    })
}
fn power_arg(x: &Expr, f: Func, exponent: i64) -> Option<&Expr> {
    let Node::Pow([base, p]) = x.node() else {
        return None;
    };
    (rational(p) == Some((exponent, 1))).then_some(())?;
    fun(base, f)
}
fn term(e: &Expr, n: i64) -> Option<&Expr> {
    let (k, a) = split(e);
    match a {
        [x] if k == n => Some(x),
        _ => None,
    }
}
fn find_term(e: &Expr, n: i64) -> Option<&Expr> {
    terms(e).iter().find_map(|x| term(x, n))
}
fn angles(c: &Context, e: &Expr) -> Option<Edge> {
    if let [a, b] = terms(e) {
        for (a, b) in [(a, b), (b, a)] {
            if let (Some(x), Some(y)) = (power_arg(a, Func::Sin, 2), power_arg(b, Func::Cos, 2))
                && x == y
            {
                // The identity is entire in its angle. Also admit a
                // plain scalar symbol without assuming it is real, but
                // not an unevaluated angle with possible poles.
                return edge("trans.pythagorean", c.one(), &[x]).or_else(|| {
                    Some(Edge {
                        rule: "trans.pythagorean",
                        value: c.one(),
                        proofs: vec![prove(Goal::FiniteScalarSymbol(x.clone()))?],
                    })
                });
            }
        }
        if let (Some(x), Some(y)) = (
            find_term(e, 3).and_then(|e| fun(e, Func::Sin)),
            find_term(e, -4).and_then(|e| power_arg(e, Func::Sin, 3)),
        ) && x == y
        {
            return edge(
                "trans.triple-sin",
                unary(c, Func::Sin, &scale(c, x, 3)?)?,
                &[x],
            );
        }
        if let Some(result) = pairing(c, a, b) {
            return Some(result);
        }
        if let Some(result) = pairing(c, b, a) {
            return Some(result);
        }
        if let Some(result) = sum_pair(c, a, b) {
            return Some(result);
        }
        if let Some(result) = sum_pair(c, b, a) {
            return Some(result);
        }
    }
    if terms(e).len() == 3
        && terms(e).iter().any(|t| rational(t) == Some((1, 1)))
        && let (Some(x), Some(y)) = (
            find_term(e, 8).and_then(|e| power_arg(e, Func::Cos, 4)),
            find_term(e, -8).and_then(|e| power_arg(e, Func::Cos, 2)),
        )
        && x == y
    {
        return edge(
            "trans.quadruple-cos",
            unary(c, Func::Cos, &scale(c, x, 4)?)?,
            &[x],
        );
    }
    let (k, args) = split(e);
    if let [a, b] = args {
        if k == 2 {
            for (a, b) in [(a, b), (b, a)] {
                if let (Some(x), Some(y)) = (fun(a, Func::Sin), fun(b, Func::Cos))
                    && x == y
                {
                    return edge(
                        "trans.double-sin",
                        unary(c, Func::Sin, &scale(c, x, 2)?)?,
                        &[x],
                    );
                }
            }
        }
        if k == 1 {
            for (f, g, both, sign) in [
                (Func::Cos, Func::Cos, Func::Cos, 1),
                (Func::Sin, Func::Sin, Func::Cos, -1),
                (Func::Sin, Func::Cos, Func::Sin, 1),
            ] {
                for (a, b) in [(a, b), (b, a)] {
                    if let (Some(x), Some(y)) = (fun(a, f), fun(b, g)) {
                        let plus = unary(c, both, &c.add([x.clone(), y.clone()]).ok()?)?;
                        let minus = unary(c, both, &c.add([x.clone(), scale(c, y, -1)?]).ok()?)?;
                        let sum = if sign < 0 {
                            c.add([minus, scale(c, &plus, -1)?]).ok()?
                        } else {
                            c.add([plus, minus]).ok()?
                        };
                        return edge(
                            "trans.product-to-sum",
                            c.mul([c.half(), sum]).ok()?,
                            &[x, y],
                        );
                    }
                }
            }
        }
    }
    None
}
fn pairing(c: &Context, a: &Expr, b: &Expr) -> Option<Edge> {
    let (1, [a1, a2]) = split(a) else {
        return None;
    };
    let (k, [b1, b2]) = split(b) else {
        return None;
    };
    for (f, g, k_expected) in [
        (Func::Sin, Func::Cos, -1),
        (Func::Sin, Func::Cos, 1),
        (Func::Sinh, Func::Cosh, -1),
        (Func::Sinh, Func::Cosh, 1),
    ] {
        if k != k_expected {
            continue;
        }
        for (a1, a2) in [(a1, a2), (a2, a1)] {
            for (b1, b2) in [(b1, b2), (b2, b1)] {
                if let (Some(x), Some(y), Some(u), Some(v)) =
                    (fun(a1, f), fun(a2, g), fun(b1, g), fun(b2, f))
                    && x == u
                    && y == v
                {
                    let arg = c.add([x.clone(), scale(c, y, k)?]).ok()?;
                    return edge("trans.angle-pair", unary(c, f, &arg)?, &[x, y]);
                }
            }
        }
    }
    None
}
fn half_combine(c: &Context, x: &Expr, y: &Expr, sign: i64) -> Option<Expr> {
    let sum = c
        .add(
            terms(x).iter().cloned().chain(
                terms(y)
                    .iter()
                    .map(|t| scale(c, t, sign))
                    .collect::<Option<Vec<_>>>()?,
            ),
        )
        .ok()?;
    c.add(
        terms(&sum)
            .iter()
            .map(|t| c.mul([c.half(), t.clone()]).ok())
            .collect::<Option<Vec<_>>>()?,
    )
    .ok()
}
fn sum_pair(c: &Context, a: &Expr, b: &Expr) -> Option<Edge> {
    if let (Some(x), Some(y)) = (fun(a, Func::Sin), fun(b, Func::Sin)) {
        let u = half_combine(c, x, y, 1)?;
        let v = half_combine(c, x, y, -1)?;
        return edge(
            "trans.sin-sum",
            c.mul([
                c.integer(2),
                unary(c, Func::Sin, &u)?,
                unary(c, Func::Cos, &v)?,
            ])
            .ok()?,
            &[x, y],
        );
    }
    let x = fun(a, Func::Cos)?;
    let y = fun(term(b, -1)?, Func::Cos)?;
    let u = half_combine(c, x, y, 1)?;
    let v = half_combine(c, x, y, -1)?;
    edge(
        "trans.cos-difference",
        c.mul([
            c.integer(-2),
            unary(c, Func::Sin, &u)?,
            unary(c, Func::Sin, &v)?,
        ])
        .ok()?,
        &[x, y],
    )
}

fn hyperbolic(c: &Context, e: &Expr) -> Option<Edge> {
    if let [a, b] = terms(e) {
        for (a, b) in [(a, b), (b, a)] {
            if let (Some(x), Some(y)) = (fun(a, Func::Cosh), fun(b, Func::Sinh))
                && x == y
            {
                return edge("trans.cosh-plus-sinh", unary(c, Func::Exp, x)?, &[x]);
            }
            if let (Some(x), Some(y)) =
                (fun(a, Func::Exp), fun(term(b, -1).unwrap_or(b), Func::Sinh))
                && x == y
                && split(b).0 == -1
            {
                return edge("trans.exp-minus-sinh", unary(c, Func::Cosh, x)?, &[x]);
            }
            if let Some(x) = power_arg(a, Func::Cosh, 2)
                && power_arg(term(b, -1).unwrap_or(b), Func::Sinh, 2) == Some(x)
                && split(b).0 == -1
            {
                return edge("trans.hyperbolic-invariant", c.one(), &[x]);
            }
            if let (Some(arg), (-1, [b1, b2])) = (fun(a, Func::Cosh), split(b))
                && let (Some(x), Some(y)) = (fun(b1, Func::Cosh), fun(b2, Func::Cosh))
                && c.add([x.clone(), y.clone()]).ok()? == *arg
            {
                return edge(
                    "trans.cosh-difference",
                    c.mul([unary(c, Func::Sinh, x)?, unary(c, Func::Sinh, y)?])
                        .ok()?,
                    &[x, y],
                );
            }
        }
    }
    if let Node::Mul(a) = e.node() {
        if let [a, b] = &**a {
            for (a, b) in [(a, b), (b, a)] {
                if let Node::Pow([den, p]) = b.node()
                    && rational(p) == Some((-1, 1))
                    && let ([da, db], [na, nb]) = (terms(den), terms(a))
                {
                    for (da, db) in [(da, db), (db, da)] {
                        for (na, nb) in [(na, nb), (nb, na)] {
                            if rational(db) == Some((1, 1))
                                && rational(nb) == Some((-1, 1))
                                && da == na
                                && let Some(x) = fun(da, Func::Exp)
                            {
                                let half = c.mul([c.half(), x.clone()]).ok()?;
                                let mut result =
                                    edge("trans.exp-quotient", unary(c, Func::Tanh, &half)?, &[x])?;
                                result.proofs.push(prove(Goal::PositiveReal(den.clone()))?);
                                return Some(result);
                            }
                        }
                    }
                }
            }
        }
        let args = a
            .iter()
            .map(|v| fun(v, Func::Exp))
            .collect::<Option<Vec<_>>>()?;
        let x = c.add(args.iter().map(|e| (*e).clone())).ok()?;
        return edge("trans.combine-exp", unary(c, Func::Exp, &x)?, &args);
    }
    None
}
fn logs(c: &Context, e: &Expr) -> Option<Edge> {
    if let [a, b] = terms(e)
        && let (Some(x), Some(y)) = (fun(a, Func::Log), fun(b, Func::Log))
    {
        return Some(Edge {
            rule: "trans.log-product",
            value: unary(c, Func::Log, &c.mul([x.clone(), y.clone()]).ok()?)?,
            proofs: vec![
                prove(Goal::PositiveReal(x.clone()))?,
                prove(Goal::PositiveReal(y.clone()))?,
            ],
        });
    }
    if let Some(a) = fun(e, Func::Log) {
        if let Some(x) = fun(a, Func::Exp) {
            return edge("trans.log-exp", x.clone(), &[x]);
        }
        if let Node::Pow([x, y]) = a.node() {
            return Some(Edge {
                rule: "trans.log-power",
                value: c.mul([y.clone(), unary(c, Func::Log, x)?]).ok()?,
                proofs: vec![
                    prove(Goal::PositiveReal(x.clone()))?,
                    prove(Goal::TotalReal(y.clone()))?,
                ],
            });
        }
    }
    if let Some(a) = fun(e, Func::Exp)
        && let Some(x) = fun(a, Func::Log)
    {
        return Some(Edge {
            rule: "trans.exp-log",
            value: x.clone(),
            proofs: vec![prove(Goal::PositiveReal(x.clone()))?],
        });
    }
    if let Node::Pow([base, z]) = e.node()
        && let Node::Pow([x, y]) = base.node()
    {
        return Some(Edge {
            rule: "trans.nested-power",
            value: c.pow(x, &c.mul([y.clone(), z.clone()]).ok()?).ok()?,
            proofs: vec![
                prove(Goal::PositiveReal(x.clone()))?,
                prove(Goal::TotalReal(y.clone()))?,
                prove(Goal::TotalReal(z.clone()))?,
            ],
        });
    }
    None
}
pub(crate) fn candidate(c: &Context, e: &Expr) -> Option<Edge> {
    angles(c, e)
        .or_else(|| hyperbolic(c, e))
        .or_else(|| logs(c, e))
}
