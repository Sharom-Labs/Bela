//! Certified random-point checks; consistency evidence is never an equality proof.
use crate::{Step, Trace};
use bela_ball_eval::{Ball, Dyadic, Int, evaluate_at};
use bela_core::{Context, Expr, Func, Integer, Node, Number, hash::ExprMap};
#[derive(Clone, Debug)]
pub struct Sample {
    pub substitutions: Vec<(Expr, Expr)>,
    pub status: &'static str,
    pub bits: u32,
    pub reason: String,
}
#[derive(Clone, Debug)]
pub struct CheckedStep {
    pub index: usize,
    pub status: &'static str,
    pub samples: Vec<Sample>,
}
#[derive(Clone, Debug)]
pub struct Report {
    pub seed: u64,
    pub samples: u32,
    pub max_bits: u32,
    pub steps: Vec<CheckedStep>,
    pub truncated: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub seed: u64,
    pub samples: u32,
    pub max_bits: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            seed: 1729,
            samples: 4,
            max_bits: 512,
        }
    }
}
fn next(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *seed
}
fn substitute(c: &Context, e: &Expr, map: &ExprMap<Expr>) -> bela_core::Result<Expr> {
    substitute_depth(c, e, map, 0)
}
fn substitute_depth(
    c: &Context,
    e: &Expr,
    map: &ExprMap<Expr>,
    depth: usize,
) -> bela_core::Result<Expr> {
    if depth > 256 {
        return Err(bela_core::Error::Unsupported(
            "spot check depth budget".into(),
        ));
    }
    if let Some(value) = map.get(e) {
        return Ok(value.clone());
    }
    let args = e
        .args()
        .iter()
        .map(|a| substitute_depth(c, a, map, depth + 1))
        .collect::<bela_core::Result<Vec<_>>>()?;
    // Rebuild without invoking ordinary simplify; trig quotients lower to
    // supported real primitives. Their denominators are checked by ball div.
    if let Node::Func(f, _) = e.node() {
        if args.len() == 1 {
            let x = args[0].clone();
            let sin = c.intern(Node::Func(Func::Sin, vec![x.clone()].into_boxed_slice()));
            let cos = c.intern(Node::Func(Func::Cos, vec![x].into_boxed_slice()));
            let inv = |v: Expr| c.intern(Node::Pow([v, c.integer(-1)]));
            let mul = |a: Expr, b: Expr| c.intern(Node::Mul(vec![a, b].into_boxed_slice()));
            match f {
                Func::Tan => return Ok(mul(sin, inv(cos))),
                Func::Cot => return Ok(mul(cos, inv(sin))),
                Func::Sec => return Ok(inv(cos)),
                Func::Csc => return Ok(inv(sin)),
                _ => {}
            }
        }
    }
    Ok(match e.node() {
        Node::Add(_) => c.intern(Node::Add(args.into_boxed_slice())),
        Node::Mul(_) => c.intern(Node::Mul(args.into_boxed_slice())),
        Node::Pow(_) => c.intern(Node::Pow([args[0].clone(), args[1].clone()])),
        Node::Func(f, _) => c.intern(Node::Func(*f, args.into_boxed_slice())),
        _ if args.is_empty() => e.clone(),
        _ => {
            return Err(bela_core::Error::Unsupported(
                "spot check: unsupported compound".into(),
            ));
        }
    })
}
fn check_point(c: &Context, s: &Step, substitutions: Vec<(Expr, Expr)>, cap: u32) -> Sample {
    let map: ExprMap<Expr> = substitutions.iter().cloned().collect();
    let mut result = Sample {
        substitutions,
        status: "unknown",
        bits: 0,
        reason: String::new(),
    };
    let Ok(left) = substitute(c, &s.before, &map) else {
        result.reason = "unsupported input".into();
        return result;
    };
    let Ok(right) = substitute(c, &s.after, &map) else {
        result.reason = "unsupported output".into();
        return result;
    };
    let mut defined = vec![];
    for condition in &s.conditions {
        if let crate::Condition::Defined(e) = condition {
            let substituted = if e == &s.before {
                Ok(left.clone())
            } else if e == &s.after {
                Ok(right.clone())
            } else {
                substitute(c, e, &map)
            };
            match substituted {
                Ok(e) => defined.push(e),
                Err(_) => {
                    result.reason = "unsupported domain obligation".into();
                    return result;
                }
            }
        }
    }
    let mut bits = 64.min(cap);
    loop {
        result.bits = bits;
        // Endpoint-defined obligations normally check the very same balls
        // used for the equality. Reuse them at this point and precision, but
        // keep checking every obligation, in order, before comparing sides.
        let mut left_ball: Option<Ball> = None;
        let mut right_ball: Option<Ball> = None;
        if let Some(error) = defined.iter().find_map(|e| {
            let slot = if e == &left {
                &mut left_ball
            } else if e == &right {
                &mut right_ball
            } else {
                return evaluate_at(e, bits).err();
            };
            if slot.is_some() {
                return None;
            }
            match evaluate_at(e, bits) {
                Ok(ball) => {
                    *slot = Some(ball);
                    None
                }
                Err(error) => Some(error),
            }
        }) {
            result.reason = format!("could not certify domain obligation: {error}");
            if bits == cap {
                if matches!(error, bela_ball_eval::Failure::Ball(_)) {
                    result.status = "rejected";
                }
                return result;
            }
            bits = (bits * 2).min(cap);
            continue;
        }
        let evaluate = |e: &Expr, ball: Option<Ball>| ball.map_or_else(|| evaluate_at(e, bits), Ok);
        let balls = evaluate(&left, left_ball).and_then(|a| {
            if right == left {
                Ok((a.clone(), a))
            } else {
                evaluate(&right, right_ball).map(|b| (a, b))
            }
        });
        match balls {
            Ok((a, b)) => {
                match a.overlaps(&b) {
                    Ok(false) => {
                        result.status = "counterexample";
                        result.reason = "certified disjoint enclosures".into();
                        return result;
                    }
                    Ok(true) => {
                        // Demand a small absolute uncertainty; broad overlap
                        // is explicitly inconclusive, never a passed sample.
                        let tight = || -> bela_ball_eval::Result<bool> {
                            let bound = Dyadic::new(Int::from(1), -49)?;
                            Ok(a.radius().compare(&bound)? != std::cmp::Ordering::Greater
                                && b.radius().compare(&bound)? != std::cmp::Ordering::Greater)
                        };
                        if tight() == Ok(true) && (bits == cap || a.is_exact() && b.is_exact()) {
                            result.status = "consistent";
                            result.reason = "tight certified overlap at requested cap (or exact point); NOT an identity proof".into();
                            return result;
                        }
                    }
                    Err(_) => {}
                }
            }
            Err(error) => {
                result.reason = format!("domain/unsupported/budget: {error}");
            }
        }
        if bits == cap {
            if result.reason.is_empty() {
                result.reason = "precision cap: wide overlapping enclosures".into();
            }
            return result;
        }
        bits = (bits * 2).min(cap);
    }
}
/// No successful numerical report discharges the rule-precondition obligation.
pub fn check(c: &Context, trace: &Trace, options: Options) -> bela_core::Result<Report> {
    if options.samples == 0
        || options.samples > 32
        || !(16..=4096).contains(&options.max_bits)
        || trace.steps.len() > crate::MAX_STEPS
    {
        return Err(bela_core::Error::InvalidArgument(
            "invalid trace check budget".into(),
        ));
    }
    let mut rng = options.seed;
    let mut checked = vec![];
    let mut budget = 4096;
    for (index, step) in trace.steps.iter().enumerate() {
        let mut symbols = c.free_symbols(&step.before);
        symbols.extend(c.free_symbols(&step.after));
        let mut symbols: Vec<_> = symbols.into_iter().collect();
        symbols.sort_by_key(|s| (s.to_string(), format!("{:?}", s.node())));
        symbols.dedup();
        if symbols.len() > 32 || budget == 0 {
            checked.push(CheckedStep {
                index,
                status: "unknown",
                samples: vec![],
            });
            continue;
        }
        let mut samples = vec![];
        let mut admissible = 0;
        for _ in 0..options.samples * 4 {
            if budget == 0 {
                break;
            }
            budget -= 1;
            let mut substitutions = vec![];
            let mut supported = true;
            for symbol in &symbols {
                let f = bela_core::assume::facts(symbol);
                if !matches!(symbol.node(),Node::Symbol(meta) if meta.custom_assumptions().is_empty())
                {
                    supported = false;
                    break;
                }
                // Real sampling cannot satisfy a known non-real symbol.
                if f.real() == Some(false) {
                    supported = false;
                    break;
                }
                let mut n = (next(&mut rng) % 19) as i64 - 9;
                if f.positive() == Some(true) {
                    n = n.abs() + 1
                }
                if f.negative() == Some(true) {
                    n = -(n.abs() + 1)
                }
                if f.nonzero() == Some(true) && n == 0 {
                    n = 1
                }
                if f.zero() == Some(true) {
                    n = 0
                }
                let d = if f.integer() == Some(true) {
                    1
                } else {
                    (next(&mut rng) % 7 + 1) as i64
                };
                let value = c.intern(Node::Number(
                    Number::rational(Integer::from(n), Integer::from(d))
                        .expect("positive denominator"),
                ));
                if let Node::Symbol(meta) = symbol.node() {
                    if meta.assumptions().iter().any(|(fact, expected)| {
                        bela_core::assume::ask(&value, *fact) != Some(*expected)
                    }) {
                        supported = false;
                        break;
                    }
                }
                substitutions.push((symbol.clone(), value));
            }
            if !supported {
                continue;
            }
            let sample = check_point(c, step, substitutions, options.max_bits);
            let counterexample = sample.status == "counterexample";
            admissible += u32::from(sample.status == "consistent");
            samples.push(sample);
            if counterexample || admissible == options.samples {
                break;
            }
        }
        if samples.is_empty() {
            samples.push(Sample {
                substitutions: vec![],
                status: "unknown",
                bits: 0,
                reason: "unsupported/unsatisfied assumptions or sampling budget".into(),
            });
        }
        let status = if samples.iter().any(|s| s.status == "counterexample") {
            "counterexample"
        } else if admissible == options.samples {
            "consistent"
        } else {
            "unknown"
        };
        checked.push(CheckedStep {
            index,
            status,
            samples,
        });
    }
    Ok(Report {
        seed: options.seed,
        samples: options.samples,
        max_bits: options.max_bits,
        steps: checked,
        truncated: trace.truncated,
    })
}
