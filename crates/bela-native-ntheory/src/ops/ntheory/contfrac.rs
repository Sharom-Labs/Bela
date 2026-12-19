//! `continued_fraction_iterator` and `continued_fraction_convergents`
//! (`sympy.ntheory.continued_fraction`): SymPy's generators, run lazily
//! at each `next()` with the drawing adapter's host (SymPy's operators on
//! the terms, which may be any objects).
use bela_simplify::prelude::RadsimpContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use bela_core::{Error, Expr, Func, Node, Number};

use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
use crate::ops::n7_calls::{Arith, binary};
use crate::value::Value;

/// The deepest `x` whose `floor(x)` SymPy builds at its default recursion
/// limit (measured: `x/N`, `x` and `sqrt(x) + 1` fail at depths 983, 985
/// and 986 after passing 979, 981 and 982).
const FLOOR_DEPTH_LIMIT: u32 = 982;

pub static CONTINUED_FRACTION_ITERATOR: Op = Op::function(
    "continued_fraction_iterator",
    "sympy.ntheory.continued_fraction.continued_fraction_iterator",
    &[pos("x", Ty::Any)],
    Ty::Any,
    |_, a| {
        let start = a.value(0);
        // `None` before the first step, then the remaining `x`.
        let mut x: Option<Expr> = None;
        let mut done = false;
        Ok(Value::iter(move || {
            if done {
                return Ok(None);
            }
            crate::iter_ctx(|ctx| {
                let step = (|| -> Result<Option<Value>> {
                    let core = ctx.core;
                    let cur = match x.take() {
                        Some(cur) => {
                            // `x -= i; if not x: break; x = 1/x` of the
                            // previous step.
                            if !ctx.truthy(&Value::Expr(cur.clone()))? {
                                return Ok(None);
                            }
                            core.div(&core.one(), &cur)?
                        }
                        None => ctx.sympify_expr(&start)?,
                    };
                    // SymPy's `floor(x)` walks the tree of `x`, which
                    // grows by four levels a step, and fails with
                    // RecursionError at Python's limit (after about 245
                    // terms of a symbolic `x`); bela's construction is
                    // cached on the shared DAG, so the generator never
                    // ended.
                    if bela_core::recursion::tree_depth(&cur) > FLOOR_DEPTH_LIMIT {
                        return Err(NativeError::Core(bela_core::recursion::recursion_error()));
                    }
                    // `i = floor(x); yield i`
                    let i = core.func(Func::Floor, std::slice::from_ref(&cur))?;
                    x = Some(core.sub(&cur, &i)?);
                    Ok(Some(Value::Expr(i)))
                })();
                if !matches!(step, Ok(Some(_))) {
                    done = true;
                }
                step
            })
        }))
    },
);

/// The terms of `cf`, drawn one at a time.
enum Terms {
    /// A list's items, then (SymPy's repeating tail) its last item's items
    /// over and over.
    Items {
        head: Vec<Value>,
        cycle: Vec<Value>,
        i: usize,
    },
    /// A host generator, drawn with `next()`.
    Host(Value),
}

impl Terms {
    fn next(&mut self, ctx: &Ctx<'_>) -> Result<Option<Value>> {
        match self {
            Terms::Items { head, cycle, i } => {
                let k = *i;
                *i += 1;
                if k < head.len() {
                    return Ok(Some(head[k].clone()));
                }
                if cycle.is_empty() {
                    return Ok(None);
                }
                Ok(Some(cycle[(k - head.len()) % cycle.len()].clone()))
            }
            Terms::Host(g) => match ctx.host.take_items(g, 1) {
                Ok(Some(mut v)) => Ok(v.pop()),
                Ok(None) => Ok(None),
                Err(NativeError::Core(Error::StopIteration)) => Ok(None),
                Err(e) => Err(e),
            },
        }
    }
}

fn terms(ctx: &Ctx<'_>, cf: &Value) -> Result<Terms> {
    let list = |xs: &Vec<Value>| -> Result<Terms> {
        // `isinstance(cf[-1], list)`: an empty list's `cf[-1]` fails.
        let Some(last) = xs.last() else {
            return Err(NativeError::Core(Error::Index(
                "list index out of range".into(),
            )));
        };
        Ok(match last {
            Value::List(tail) => Terms::Items {
                head: xs[..xs.len() - 1].to_vec(),
                cycle: tail.clone(),
                i: 0,
            },
            _ => Terms::Items {
                head: xs.clone(),
                cycle: vec![],
                i: 0,
            },
        })
    };
    match cf {
        Value::List(xs) => list(xs),
        Value::Tuple(xs) => Ok(Terms::Items {
            head: xs.clone(),
            cycle: vec![],
            i: 0,
        }),
        v if ctx.host.is_generator(v) => Ok(Terms::Host(v.clone())),
        v => match ctx.items(v)? {
            Some(Items::Sequence(xs)) | Some(Items::Set(xs)) => Ok(Terms::Items {
                head: xs,
                cycle: vec![],
                i: 0,
            }),
            Some(Items::Mapping(kv)) => Ok(Terms::Items {
                head: kv.into_iter().map(|(k, _)| k).collect(),
                cycle: vec![],
                i: 0,
            }),
            None => Err(NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))),
        },
    }
}

pub static CONTINUED_FRACTION_CONVERGENTS: Op = Op::function(
    "continued_fraction_convergents",
    "sympy.ntheory.continued_fraction.continued_fraction_convergents",
    &[pos("cf", Ty::Any)],
    Ty::Any,
    |_, a| {
        let cf = a.value(0);
        let mut state: Option<(Terms, [Value; 4])> = None;
        let mut done = false;
        Ok(Value::iter(move || {
            if done {
                return Ok(None);
            }
            crate::iter_ctx(|ctx| {
                let step = (|| -> Result<Option<Value>> {
                    if state.is_none() {
                        let one = Value::Expr(ctx.core.one());
                        let zero = Value::Expr(ctx.core.zero());
                        // `p_2, q_2 = S.Zero, S.One; p_1, q_1 = S.One, S.Zero`
                        state = Some((terms(ctx, &cf)?, [zero.clone(), one.clone(), one, zero]));
                    }
                    let (ts, [p2, q2, p1, q1]) = state.as_mut().expect("set above");
                    let Some(a) = ts.next(ctx)? else {
                        return Ok(None);
                    };
                    // `p, q = a*p_1 + p_2, a*q_1 + q_2`
                    let p = binary(ctx, Arith::Add, &binary(ctx, Arith::Mul, &a, p1)?, p2)?;
                    let q = binary(ctx, Arith::Add, &binary(ctx, Arith::Mul, &a, q1)?, q2)?;
                    *p2 = std::mem::replace(p1, p.clone());
                    *q2 = std::mem::replace(q1, q.clone());
                    Ok(Some(ctx.host.div(ctx.core, &p, &q)?))
                })();
                if !matches!(step, Ok(Some(_))) {
                    done = true;
                }
                step
            })
        }))
    },
);

fn is_integer(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_)))
}

fn is_rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

fn is_half(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Rational(r))
        if r.numer().to_big() == 1.into() && r.denom().to_big() == 2.into())
}

/// `e.is_Pow and e.exp is S.Half and e.base.is_Integer`: the base.
fn integer_sqrt(e: &Expr) -> Option<Expr> {
    if !matches!(e.node(), Node::Pow(..)) {
        return None;
    }
    let args = e.args();
    (is_half(&args[1]) && is_integer(&args[0])).then(|| args[0].clone())
}

/// Every atom of `e` is a `Rational`.
fn rational_atoms(e: &Expr) -> bool {
    let args = e.args();
    if args.is_empty() {
        return is_rational(e);
    }
    args.iter().all(rational_atoms)
}

/// `(p, q)` of a `Rational`.
fn pq(ctx: &Ctx<'_>, e: &Expr) -> (Expr, Expr) {
    match e.as_number() {
        Some(Number::Rational(r)) => (
            ctx.core.integer(r.numer().clone()),
            ctx.core.integer(r.denom().clone()),
        ),
        _ => (e.clone(), ctx.core.one()),
    }
}

fn periodic(ctx: &Ctx<'_>, args: Vec<Expr>) -> Result<Value> {
    let args = args.into_iter().map(Value::Expr).collect();
    let b = crate::bind::bind(
        &super::CONTINUED_FRACTION_PERIODIC,
        args,
        Vec::<(&str, Value)>::new(),
    )?;
    super::CONTINUED_FRACTION_PERIODIC.run(ctx, &b)
}

pub static CONTINUED_FRACTION: Op = Op::function(
    "continued_fraction",
    "sympy.ntheory.continued_fraction.continued_fraction",
    &[pos("a", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let core = ctx.core;
        let e = ctx.strict_sympify(&a.value(0))?;
        if rational_atoms(&e) {
            if is_integer(&e) {
                return periodic(ctx, vec![e, core.one(), core.zero()]);
            }
            if is_rational(&e) {
                let (p, q) = pq(ctx, &e);
                return periodic(ctx, vec![p, q, core.zero()]);
            }
            if let Some(b) = integer_sqrt(&e) {
                return periodic(ctx, vec![core.zero(), core.one(), b]);
            }
            let args = e.args();
            if matches!(e.node(), Node::Mul(..))
                && args.len() == 2
                && is_rational(&args[0])
                && let Some(b) = integer_sqrt(&args[1])
            {
                let (p, q) = pq(ctx, &args[0]);
                return periodic(ctx, vec![core.zero(), q, b, p]);
            }
            let (p, d) = core.numer_denom(&core.expand(&e)?)?;
            if is_integer(&d) {
                if is_rational(&p) {
                    return periodic(ctx, vec![p, d]);
                }
                let pa = p.args();
                let (x, bc) = if matches!(p.node(), Node::Add(..)) && pa.len() == 2 {
                    (pa[0].clone(), pa[1].clone())
                } else {
                    (core.zero(), p.clone())
                };
                if is_integer(&x) {
                    let ba = bc.args();
                    let pair = if matches!(bc.node(), Node::Mul(..)) && ba.len() == 2 {
                        Some((ba[0].clone(), ba[1].clone()))
                    } else if matches!(bc.node(), Node::Pow(..)) {
                        Some((core.one(), bc.clone()))
                    } else {
                        None
                    };
                    if let Some((b, c)) = pair
                        && is_integer(&b)
                        && let Some(c) = integer_sqrt(&c)
                    {
                        return periodic(ctx, vec![x, d, c, b]);
                    }
                }
            }
        }
        Err(NativeError::Core(Error::InvalidArgument(format!(
            "expecting a rational or quadratic irrational, not {}",
            ctx.host.to_str(&Value::Expr(e))?
        ))))
    },
);

/// The last convergent of the terms (`S.Zero` for none).
fn last_convergent(ctx: &Ctx<'_>, terms: &[Value]) -> Result<Value> {
    let one = Value::Expr(ctx.core.one());
    let zero = Value::Expr(ctx.core.zero());
    let (mut p2, mut q2, mut p1, mut q1) = (zero.clone(), one.clone(), one, zero.clone());
    let mut last = zero;
    for a in terms {
        let p = binary(ctx, Arith::Add, &binary(ctx, Arith::Mul, a, &p1)?, &p2)?;
        let q = binary(ctx, Arith::Add, &binary(ctx, Arith::Mul, a, &q1)?, &q2)?;
        p2 = std::mem::replace(&mut p1, p.clone());
        q2 = std::mem::replace(&mut q1, q.clone());
        last = ctx.host.div(ctx.core, &p, &q)?;
    }
    Ok(last)
}

pub static CONTINUED_FRACTION_REDUCE: Op = Op::function(
    "continued_fraction_reduce",
    "sympy.ntheory.continued_fraction.continued_fraction_reduce",
    &[pos("cf", Ty::Any)],
    Ty::Any,
    |ctx, a| continued_fraction_reduce(ctx, &a.value(0)),
);

fn continued_fraction_reduce(ctx: &Ctx<'_>, cf: &Value) -> Result<Value> {
    let core = ctx.core;
    let x = core.dummy(Some("x"), &[], None)?;
    // `untillist(cf)`: the terms up to the first list, which is the period.
    let mut head: Vec<Value> = vec![];
    let mut period: Vec<Value> = vec![];
    let mut ts = match cf {
        // A list's items as given (a trailing list stays one item).
        Value::List(xs) => Terms::Items {
            head: xs.clone(),
            cycle: vec![],
            i: 0,
        },
        v => terms(ctx, v)?,
    };
    while let Some(t) = ts.next(ctx)? {
        if let Value::List(items) = &t {
            period.extend(items.iter().cloned());
            head.push(Value::Expr(x.clone()));
            break;
        }
        head.push(t);
    }
    let a = last_convergent(ctx, &head)?;
    let rv = if period.is_empty() {
        a
    } else {
        let y = core.dummy(Some("y"), &[], None)?;
        period.push(Value::Expr(y.clone()));
        let r = continued_fraction_reduce(ctx, &Value::List(period))?;
        let eq = binary(ctx, Arith::Sub, &r, &Value::Expr(y.clone()))?;
        let b = crate::bind::bind(
            crate::ops::n7_calls::solve(),
            vec![eq, Value::Expr(y)],
            Vec::<(&str, Value)>::new(),
        )?;
        let mut solns = match crate::ops::n7_calls::solve().run(ctx, &b)? {
            Value::List(xs) => xs,
            v => vec![v],
        };
        // `solns.sort()`: an insertion sort by `<` (stable, as Python's).
        for i in 1..solns.len() {
            let mut j = i;
            while j > 0 && ctx.host.compare("<", &solns[j], &solns[j - 1])? {
                solns.swap(j, j - 1);
                j -= 1;
            }
        }
        let last = solns
            .last()
            .ok_or_else(|| NativeError::Core(Error::Index("list index out of range".into())))?;
        let pure = ctx.sympify_expr(last)?;
        let a = ctx.sympify_expr(&a)?;
        Value::Expr(core.radsimp(&core.subs(&a, &x, &pure)?, true, 4)?)
    };
    let Value::Expr(e) = &rv else {
        return Ok(rv);
    };
    if !matches!(e.node(), Node::Add(..)) {
        return Ok(rv);
    }
    let f = core.factor_terms_pub(e)?;
    let minus_one =
        |c: &Expr| matches!(c.as_number(), Some(Number::Integer(i)) if i.to_i64() == Some(-1));
    if matches!(f.node(), Node::Mul(..)) && f.args().first().is_some_and(minus_one) {
        return Ok(Value::Expr(core.mul(f.args().iter().cloned())?));
    }
    Ok(Value::Expr(f))
}
