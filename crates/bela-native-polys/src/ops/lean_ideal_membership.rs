//! Native-only transport and Lean 4 rendering for exact ideal membership.
use std::collections::HashSet;

use crate::Items;
use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::{Ctx, Result, Value};
use num_traits::One;
use bela_core::{Context, Error, Expr, Node, Number};
use bela_polys::domain::{Coef, Dom, PResult, PolyError};
use bela_polys::groebner::lift::{MAX_WORK, Outcome, Work, add, lift, multiply};
use bela_polys::groebner::{GPoly, MonomOrder};

const ORDER: MonomOrder = MonomOrder::Grevlex;

pub static IDEAL_MEMBERSHIP: Op = Op::function(
    "ideal_membership",
    "sympy_bela.ext.ideal_membership",
    &[
        pos("hypotheses", Ty::Any),
        pos("goal", Ty::Basic),
        pos("variables", Ty::Any),
        kwonly("domain", Ty::Str, Lit::Str("QQ")),
        kwonly("hypothesis_names", Ty::Any, Lit::None),
        kwonly("variable_names", Ty::Any, Lit::None),
        kwonly("budget", Ty::Int, Lit::Int(100_000)),
    ],
    Ty::Any,
    |c, a| {
        let hypotheses = expressions(c, &a.value(0))?;
        let goal = a.basic(c, 1)?;
        let variables = expressions(c, &a.value(2))?;
        let domain = match c.string(&a.value(3), "domain")?.as_str() {
            "QQ" => Dom::QQ,
            "ZZ" => Dom::ZZ,
            _ => return Err(Error::InvalidArgument("domain must be QQ or ZZ".into()).into()),
        };
        let budget = usize::try_from(a.int(c, 6)?)
            .ok()
            .filter(|n| *n <= MAX_WORK)
            .ok_or_else(|| Error::InvalidArgument(format!("budget must be in 0..={MAX_WORK}")))?;
        if hypotheses.len() > 128 || variables.len() > 64 {
            return Ok(packet(Outcome::Unknown("budget"), c.core, &[], &[], &[]));
        }
        let mut symbols = HashSet::new();
        let variable_defaults = variables
            .iter()
            .map(|v| match v.node() {
                Node::Symbol(symbol) if bela_core::assume::commutes(v) && symbols.insert(v) => {
                    Ok(symbol.name().to_owned())
                }
                _ => Err(Error::InvalidArgument(
                    "variables must be distinct commutative symbols".into(),
                )),
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut locals = HashSet::new();
        let names = |v: Value,
                     defaults: Vec<String>,
                     locals: &mut HashSet<String>|
         -> Result<Vec<String>> {
            let explicit = !matches!(v, Value::None);
            let names = if explicit {
                let names = ordered(c, &v)?
                    .iter()
                    .map(|s| c.string(s, "Lean local name"))
                    .collect::<Result<Vec<_>>>()?;
                if names.len() != defaults.len() {
                    return Err(
                        Error::InvalidArgument("wrong number of Lean local names".into()).into(),
                    );
                }
                names
            } else {
                defaults
            };
            names
                .into_iter()
                .map(|s| {
                    let mut cs = s.bytes();
                    if s.len() > 128
                        || !cs
                            .next()
                            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                        || !cs.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'\'')
                        || s == "_"
                        || !locals.insert(s.clone())
                    {
                        return Err(Error::InvalidArgument(
                            "invalid or duplicate Lean local name".into(),
                        )
                        .into());
                    }
                    // Lean's quoted identifiers denote the same names but also
                    // work when a local happens to be a Lean keyword.
                    Ok(format!("«{s}»"))
                })
                .collect()
        };
        let vn = names(a.value(5), variable_defaults, &mut locals)?;
        let default_hypotheses = matches!(a.value(4), Value::None);
        let mut hn = names(
            a.value(4),
            (1..=hypotheses.len()).map(|i| format!("h{i}")).collect(),
            &mut locals,
        )?;
        if default_hypotheses {
            hn = (1..=hypotheses.len()).map(|i| format!("h{i}")).collect();
        }
        let result = c.detached_value(|| {
            let mut work = Work::new(budget);
            let parse = |e, work: &mut Work| polynomial(e, &variables, &domain, work, 0);
            let hyps = hypotheses
                .iter()
                .map(|e| parse(e, &mut work))
                .collect::<PResult<Vec<_>>>()?;
            let goal = parse(&goal, &mut work)?;
            lift(&hyps, &goal, &domain, ORDER, &mut work)
        })?;
        let answer = match result {
            Ok(answer) => answer,
            Err(e) if Work::is_exhausted(&e) => Outcome::Unknown("budget"),
            Err(PolyError::Other(message)) => return Err(Error::Runtime(message).into()),
            Err(e) => return Err(Error::InvalidArgument(e.to_string()).into()),
        };
        Ok(packet(answer, c.core, &variables, &vn, &hn))
    },
);
crate::register_ops! { IDEAL_MEMBERSHIP }

fn ordered(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    if let Value::Expr(e) = v
        && matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _))
    {
        return Ok(e.args().iter().cloned().map(Value::Expr).collect());
    }
    match c.items(v)? {
        Some(Items::Sequence(values)) => Ok(values),
        _ => Err(Error::Type("expected an ordered sequence".into()).into()),
    }
}

fn expressions(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    ordered(c, v)?.iter().map(|x| c.basic(x)).collect()
}

fn constant(n: usize, c: Coef) -> GPoly {
    GPoly::new(vec![(vec![0; n], c)], &Dom::QQ, ORDER)
}
fn polynomial(
    e: &Expr,
    vars: &[Expr],
    domain: &Dom,
    work: &mut Work,
    depth: usize,
) -> PResult<GPoly> {
    if depth > 128 {
        return Err(Work::exhausted());
    }
    work.charge(1)?;
    let invalid = || {
        PolyError::Value(
            "expected a polynomial in the declared variables with exact coefficients".into(),
        )
    };
    let recurse = |e, work: &mut Work| polynomial(e, vars, domain, work, depth + 1);
    let n = vars.len();
    let out = match e.node() {
        Node::Number(number) => {
            let q = number.to_big_rational().ok_or_else(invalid)?;
            if *domain == Dom::ZZ && !q.denom().is_one() {
                return Err(invalid());
            }
            constant(n, Coef::Rat(q))
        }
        Node::Symbol(_) => {
            let i = vars.iter().position(|v| v == e).ok_or_else(invalid)?;
            let mut m = vec![0; n];
            m[i] = 1;
            GPoly {
                terms: vec![(m, Dom::QQ.one())],
            }
        }
        Node::Add(args) => {
            let mut sum = GPoly { terms: vec![] };
            for a in args {
                sum = add(sum, recurse(a, work)?, ORDER, work)?;
            }
            sum
        }
        Node::Mul(args) => {
            let mut product = constant(n, Dom::QQ.one());
            for a in args {
                product = multiply(&product, &recurse(a, work)?, ORDER, work)?;
            }
            product
        }
        Node::Pow([b, p]) => {
            let Node::Number(Number::Integer(power)) = p.node() else {
                return Err(invalid());
            };
            if power.is_negative() {
                return Err(invalid());
            }
            let mut power = power.to_u32().ok_or_else(Work::exhausted)?;
            let mut b = recurse(b, work)?;
            let mut result = constant(n, Dom::QQ.one());
            while power != 0 {
                if power & 1 != 0 {
                    result = multiply(&result, &b, ORDER, work)?;
                }
                power >>= 1;
                if power != 0 {
                    b = multiply(&b, &b, ORDER, work)?;
                }
            }
            result
        }
        _ => return Err(invalid()),
    };
    work.check(&out)?;
    Ok(out)
}

fn as_expr(c: &Context, p: &GPoly, vars: &[Expr]) -> Expr {
    c.add_(
        p.terms
            .iter()
            .map(|(m, coef)| {
                let v = match coef {
                    Coef::Rat(q) => c.number(Number::from_big_rational(q.clone())),
                    Coef::Int(z) => c.integer(z.clone()),
                    _ => unreachable!("QQ/ZZ lift"),
                };
                let mut factors = vec![v];
                factors.extend(
                    m.iter()
                        .zip(vars)
                        .filter(|(e, _)| **e != 0)
                        .map(|(e, v)| c.pow_(v, &c.integer(i64::from(*e)))),
                );
                c.mul_(factors)
            })
            .collect(),
    )
}

fn lean_poly(p: &GPoly, vars: &[String]) -> String {
    p.terms
        .iter()
        .map(|(m, coefficient)| {
            let number = match coefficient {
                Coef::Rat(q) if !q.denom().is_one() => {
                    format!("({} / {} : ℚ)", q.numer(), q.denom())
                }
                _ => format!("({coefficient})"),
            };
            let mut factors = vec![number];
            factors.extend(m.iter().zip(vars).filter(|(e, _)| **e != 0).map(|(e, v)| {
                if *e == 1 {
                    v.clone()
                } else {
                    format!("{v} ^ {e}")
                }
            }));
            factors.join(" * ")
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

fn packet(answer: Outcome, c: &Context, vars: &[Expr], vn: &[String], hn: &[String]) -> Value {
    let (status, reason, cofactors, lean) = match answer {
        Outcome::Member(row) => {
            let terms = row
                .iter()
                .zip(hn)
                .filter(|(p, _)| !p.is_zero())
                .map(|(p, h)| format!("({}) * {h}", lean_poly(p, vn)))
                .collect::<Vec<_>>();
            let combination = if terms.is_empty() {
                "0".into()
            } else {
                terms.join(" + ")
            };
            (
                "member",
                Value::None,
                Value::Tuple(
                    row.iter()
                        .map(|p| Value::Expr(as_expr(c, p, vars)))
                        .collect(),
                ),
                Value::Str(format!("linear_combination {combination}").into()),
            )
        }
        Outcome::NotMember => ("not_member", Value::None, Value::None, Value::None),
        Outcome::Unknown(reason) => (
            "unknown",
            Value::Str(reason.into()),
            Value::None,
            Value::None,
        ),
    };
    Value::Dict(vec![
        (Value::Str("schema".into()), Value::int(1)),
        (Value::Str("status".into()), Value::Str(status.into())),
        (Value::Str("reason".into()), reason),
        (Value::Str("cofactors".into()), cofactors),
        (Value::Str("lean".into()), lean),
    ])
}
