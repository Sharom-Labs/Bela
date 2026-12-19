//! Resumable traversal frames. Every held object is in generator locals.
use super::*;
use crate::object::generator;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    All,
    Small,
    Large,
    Range,
}
pub fn all(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(make(a, Kind::All))
}
pub fn small(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(make(a, Kind::Small))
}
pub fn large(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(make(a, Kind::Large))
}
pub fn range(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(make(a, Kind::Range))
}
fn make(a: &Args, kind: Kind) -> Value {
    let (lb, ub) = match kind {
        Kind::All => (Value::None, Value::None),
        Kind::Small => (Value::None, a.value(2)),
        Kind::Large => (a.value(2), Value::None),
        Kind::Range => (a.value(2), a.value(3)),
    };
    let mut initialized = false;
    let mut resume = false;
    generator::generator(vec![a.value(0), a.value(1), lb, ub], move |c, locals| {
        let o = locals[0].clone();
        let lb = locals[2].clone();
        let ub = locals[3].clone();
        if !initialized {
            initialized = true;
            if kind != Kind::All {
                put(c, &o, "discarded", num(0))?;
            }
            if matches!(kind, Kind::Small | Kind::Range) && cmp(c, "<=", &ub, &num(0))? {
                return Ok(None);
            }
            if matches!(kind, Kind::Large | Kind::Range) && cmp(c, ">=", &lb, &sum(c, &locals[1])?)?
            {
                return Ok(None);
            }
            call(c, &o, "_initialize_enumeration", vec![locals[1].clone()])?;
            if matches!(kind, Kind::Large | Kind::Range) {
                call_lazy(c, &o, "decrement_part_large", || {
                    Ok(vec![call(c, &o, "top_part", vec![])?, num(0), lb.clone()])
                })?;
            }
        }
        loop {
            if resume {
                resume = false;
                if !decrease(c, &o, kind, &lb, &ub)? {
                    return Ok(None);
                }
            }
            let mut good = true;
            while c.truthy(&call(c, &o, "spread_part_multiplicity", vec![])?)? {
                if matches!(kind, Kind::Small | Kind::Range) {
                    trace_msg(c, &o, "spread 1")?;
                }
                if matches!(kind, Kind::Large | Kind::Range) {
                    let result = call_lazy(c, &o, "decrement_part_large", || {
                        Ok(vec![call(c, &o, "top_part", vec![])?, num(0), lb.clone()])
                    })?;
                    if !c.truthy(&result)? {
                        if kind == Kind::Range {
                            trace_msg(c, &o, "  Discarding (large cons)")?;
                        }
                        aug(c, &o, "discarded", Arith::Add, &num(1))?;
                        good = false;
                        break;
                    }
                }
                if matches!(kind, Kind::Small | Kind::Range)
                    && cmp(c, ">=", &get(c, &o, "lpart")?, &ub)?
                {
                    aug(c, &o, "discarded", Arith::Add, &num(1))?;
                    good = false;
                    trace_msg(
                        c,
                        &o,
                        if kind == Kind::Small {
                            "  Discarding"
                        } else {
                            "  Discarding small cons"
                        },
                    )?;
                    put(c, &o, "lpart", sub(c, &ub, &num(2))?)?;
                    break;
                }
            }
            resume = true;
            if good {
                // Fresh outer list, shared frame and component-stack references.
                return Ok(Some(fresh(vec![
                    get(c, &o, "f")?,
                    get(c, &o, "lpart")?,
                    get(c, &o, "pstack")?,
                ])));
            }
        }
    })
}
fn decrease(c: &Ctx<'_>, o: &Value, kind: Kind, lb: &Value, ub: &Value) -> Result<bool> {
    let method = match kind {
        Kind::All => "decrement_part",
        Kind::Small => "decrement_part_small",
        Kind::Large => "decrement_part_large",
        Kind::Range => "decrement_part_range",
    };
    loop {
        let result = call_lazy(c, o, method, || {
            let mut args = vec![call(c, o, "top_part", vec![])?];
            match kind {
                Kind::All => {}
                Kind::Small => args.push(ub.clone()),
                Kind::Large => args.extend([num(1), lb.clone()]),
                Kind::Range => args.extend([lb.clone(), ub.clone()]),
            }
            Ok(args)
        })?;
        if c.truthy(&result)? {
            break;
        }
        if matches!(kind, Kind::Small | Kind::Range) {
            trace_msg(c, o, "Failed decrement, going to backtrack")?;
        }
        if cmp(c, "==", &get(c, o, "lpart")?, &num(0))? {
            return Ok(false);
        }
        aug(c, o, "lpart", Arith::Sub, &num(1))?;
        if matches!(kind, Kind::Small | Kind::Range) {
            trace_msg(c, o, "Backtracked to")?;
        }
    }
    if matches!(kind, Kind::Small | Kind::Range) {
        trace_msg(c, o, "decrement ok, about to expand")?;
    }
    Ok(true)
}
