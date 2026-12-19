//! The shared native transform binder. Dialect transforms retain their own
//! calling conventions and result codecs.
use bela_core::assume::facts;
use bela_core::function::FunctionHead;
use bela_core::{Compound, Context, Error, Expr, Func, Node};
use bela_integrals::transforms::{Hints, TransformsContext, Value as Transform};

use crate::op::{Lit, Param, Ty, kwonly, pos, posonly, varkw};
use crate::{Args, Ctx, Items, Op, Result, Value, function_value};

const PARAMETERS: [Param; 9] = [
    posonly("self", Ty::Any),
    pos("kind", Ty::Any),
    crate::op::opt("variable", Ty::Any, Lit::None),
    kwonly("inverse", Ty::Any, Lit::Bool(false)),
    kwonly("convention", Ty::Any, Lit::None),
    kwonly("order", Ty::Any, Lit::None),
    kwonly("kernel", Ty::Any, Lit::None),
    kwonly("over", Ty::Any, Lit::None),
    kwonly("inverse_kernel", Ty::Any, Lit::None),
];
const PARAMS: [Param; 10] = [
    PARAMETERS[0],
    PARAMETERS[1],
    PARAMETERS[2],
    PARAMETERS[3],
    PARAMETERS[4],
    PARAMETERS[5],
    PARAMETERS[6],
    PARAMETERS[7],
    PARAMETERS[8],
    varkw("options"),
];

pub static EXPRESSION: Op = Op::function(
    "native.transform",
    "sympy_bela.Expression.transform",
    &PARAMS,
    Ty::Any,
    run,
);
pub static FUNCTION: Op = Op::method(
    "Function.transform",
    "sympy_bela.Function.transform",
    "NativeFunction",
    &PARAMS,
    Ty::Any,
    run,
);
crate::register_ops! { EXPRESSION, FUNCTION }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Laplace,
    Fourier,
    Mellin,
    Hankel,
    Z,
    Sine,
    Cosine,
    Custom,
}

const KINDS: &[(&str, Kind)] = &[
    ("laplace", Kind::Laplace),
    ("fourier", Kind::Fourier),
    ("mellin", Kind::Mellin),
    ("hankel", Kind::Hankel),
    ("z", Kind::Z),
    ("sine", Kind::Sine),
    ("cosine", Kind::Cosine),
];
impl Kind {
    fn keywords(self) -> &'static [usize] {
        match self {
            Self::Fourier => &[3, 4],
            Self::Hankel => &[3, 5],
            Self::Custom => &[3, 6, 7, 8],
            _ => &[3],
        }
    }
}
fn unsupported(what: &str) -> Error {
    Error::Unsupported(format!("cannot establish the native {what} transform"))
}

fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let candidate = a.value(1);
    let name = c.string_value(&candidate);
    let kind = if let Some(name) = &name {
        KINDS.iter().find_map(|(key, kind)| (*key == name).then_some(*kind)).ok_or_else(|| {
            let choices = KINDS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ");
            Error::InvalidArgument(format!("unknown transform kind {name}; valid kinds: {choices}; for a custom transform give a variable and kernel="))
        })?
    } else {
        Kind::Custom
    };
    let valid = kind.keywords();
    let invalid = a.varkw.first().map(|(key, _)| key.as_str()).or_else(|| {
        (4..PARAMETERS.len())
            .find(|i| !valid.contains(i) && a.given(*i).is_some())
            .map(|i| PARAMETERS[i].name)
    });
    if let Some(key) = invalid {
        let choices = valid
            .iter()
            .map(|&i| PARAMETERS[i].name)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Error::InvalidArgument(format!(
            "invalid transform keyword {key}; valid keywords: {choices}"
        ))
        .into());
    }
    let Value::Bool(inverse) = a.value(3) else {
        return Err(Error::Type("inverse= must be a bool".into()).into());
    };
    let cx = c.core;
    let out = cx.new_dummy(Some("s"), &[]);
    let coordinate = if kind == Kind::Custom {
        if !a.value(2).is_none() {
            return Err(Error::InvalidArgument(
                "give just one variable for a custom transform".into(),
            )
            .into());
        }
        Some(c.convert(&candidate)?)
    } else {
        a.opt_expr(c, 2)?
    };
    let input = a.value(0);
    let f = function_value::is_function(&input);
    let x = match (coordinate, f) {
        (Some(x), _) if matches!(x.node(), Node::Symbol(_)) => x,
        (None, true) => cx.new_dummy(Some("x"), &[]),
        _ => {
            return Err(
                Error::Type("transform needs an input symbol for an expression".into()).into(),
            );
        }
    };
    let expr = if f {
        c.sympify_expr(&function_value::call(
            c,
            &input,
            vec![Value::Expr(x.clone())],
            vec![],
        )?)?
    } else {
        c.convert(&input)?
    };
    let (body, domain) = match kind {
        Kind::Custom => custom(c, a, &expr, &x, &out, inverse)?,
        Kind::Z => z_transform(cx, &expr, &x, &out, inverse)?,
        _ => named(c, a, kind, &expr, &x, &out, inverse)?,
    };
    Ok(Value::Function(bela_core::raw::FunctionRef::Head(
        FunctionHead::formula_in_domain(cx, &[out], &body, domain)?,
    )))
}

// Bilateral Z transform on finite impulses, equivalently Laurent
// polynomials in the transform coordinate. Do not choose an annulus for a
// rational inverse: different convergence regions give different sequences.
fn z_transform(
    c: &Context,
    f: &Expr,
    x: &Expr,
    s: &Expr,
    inverse: bool,
) -> Result<(Expr, Option<Expr>)> {
    use bela_core::traverse::has;
    let finite =
        || unsupported("Z (expected finite impulses forward or a Laurent polynomial inverse)");
    let integer = |e: &Expr| {
        e.as_number()
            .and_then(|n| n.as_integer().and_then(|n| n.to_i64()))
    };
    let mut terms = Vec::new();
    for term in c.make_add_args(f) {
        if term.is_zero() {
            continue;
        }
        let (coefficient, dependent) = c.indep_mul(&term, x);
        let image = if inverse {
            let power = if dependent.is_one() {
                0
            } else if dependent == *x {
                1
            } else if let Node::Pow([base, exp]) = dependent.node()
                && base == x
            {
                integer(exp).ok_or_else(finite)?
            } else {
                return Err(finite().into());
            };
            c.func_r(
                Func::KroneckerDelta,
                vec![s.clone(), c.int_(power.checked_neg().ok_or_else(finite)?)],
            )?
        } else {
            let Node::Func(Func::KroneckerDelta, args) = dependent.node() else {
                return Err(finite().into());
            };
            let [a, b] = &args[..] else {
                return Err(finite().into());
            };
            let index = if a == x && !has(b, x) {
                b
            } else if b == x && !has(a, x) {
                a
            } else {
                return Err(finite().into());
            };
            if facts(index).integer() != Some(true) {
                return Err(finite().into());
            }
            c.pow(s, &c.neg(index)?)?
        };
        terms.push(c.mul([coefficient, image])?);
    }
    let body = c.add(terms)?;
    let base = if inverse {
        c.set_singleton(Compound::Integers)
    } else {
        c.set_singleton(Compound::Complexes)
    };
    let domain = if inverse {
        Some(base)
    } else {
        bela_native_base::function_domain::of_formula(c, std::slice::from_ref(s), &body, &|_| {
            None
        })?
    };
    Ok((body, domain))
}

fn positive(c: &Context) -> bela_core::Result<Expr> {
    c.interval(&c.zero(), &c.oo(), true, true)
}
fn real_part(c: &Context, e: &Expr) -> bela_core::Result<Expr> {
    c.func_r(Func::Re, vec![e.clone()])
}
fn domain(c: &Context, output: &Expr, base: Expr, conds: Vec<Expr>) -> bela_core::Result<Expr> {
    let guard = c.and_or(true, conds)?;
    if guard == c.boolean(true) {
        Ok(base)
    } else {
        c.set_rebuild(Compound::ConditionSet, vec![output.clone(), guard, base])
    }
}
fn lt(c: &Context, a: &Expr, b: &Expr) -> bela_core::Result<Expr> {
    c.relational(Compound::StrictLessThan, a, b)
}

fn fourier(c: &Ctx<'_>, v: &Value, inverse: bool) -> Result<(Expr, Expr)> {
    let cx = c.core;
    let two_pi = cx.mul([cx.int_(2), cx.pi()])?;
    let (a, b) = match c.string_value(v).as_deref() {
        Some("ordinary") => (cx.zero(), cx.neg(&two_pi)?),
        Some("angular") => (cx.one(), cx.int_(-1)),
        Some("angular_unitary") => (cx.zero(), cx.int_(-1)),
        Some("mathematica") => (cx.zero(), cx.one()),
        _ => match c.items(v)? {
            Some(Items::Sequence(v)) if v.len() == 2 => (c.convert(&v[0])?, c.convert(&v[1])?),
            _ => return Err(Error::InvalidArgument("Fourier transform requires convention= ordinary, angular, angular_unitary, mathematica or (a,b)".into()).into()),
        },
    };
    if facts(&a).real() != Some(true)
        || facts(&b).real() != Some(true)
        || facts(&b).zero() != Some(false)
    {
        return Err(Error::InvalidArgument(
            "a Fourier convention needs real a and real nonzero b".into(),
        )
        .into());
    }
    let exponent = cx.div(
        &cx.sub(&(if inverse { cx.neg(&a)? } else { a }), &cx.one())?,
        &cx.int_(2),
    )?;
    let abs_b = cx.func_r(Func::Abs, vec![b.clone()])?;
    let prefactor = cx.mul([
        cx.pow(&abs_b, &cx.rational(1, 2)?)?,
        cx.pow(&two_pi, &exponent)?,
    ])?;
    Ok((cx.div(&cx.neg(&b)?, &two_pi)?, prefactor))
}

fn named(
    c: &Ctx<'_>,
    a: &Args,
    kind: Kind,
    f: &Expr,
    x: &Expr,
    s: &Expr,
    inverse: bool,
) -> Result<(Expr, Option<Expr>)> {
    let cx = c.core;
    let head = match (kind, inverse) {
        (Kind::Laplace, false) => Func::LaplaceTransform,
        (Kind::Laplace, true) => Func::InverseLaplaceTransform,
        (Kind::Fourier, false) => Func::FourierTransform,
        (Kind::Fourier, true) => Func::InverseFourierTransform,
        (Kind::Mellin, false) => Func::MellinTransform,
        (Kind::Mellin, true) => Func::InverseMellinTransform,
        (Kind::Hankel, false) => Func::HankelTransform,
        (Kind::Hankel, true) => Func::InverseHankelTransform,
        (Kind::Sine, false) => Func::SineTransform,
        (Kind::Sine, true) => Func::InverseSineTransform,
        (Kind::Cosine, false) => Func::CosineTransform,
        (Kind::Cosine, true) => Func::InverseCosineTransform,
        _ => unreachable!(),
    };
    let tmp = if kind == Kind::Fourier {
        cx.real_dummy("k")
    } else {
        s.clone()
    };
    let mut args = vec![f.clone(), x.clone(), tmp.clone()];
    let fourier = if kind == Kind::Fourier {
        Some(fourier(c, &a.value(4), inverse)?)
    } else {
        None
    };
    if head == Func::InverseLaplaceTransform {
        args.push(bela_integrals::transforms::none_sentinel(cx, head));
    }
    if kind == Kind::Hankel {
        args.push(a.opt_expr(c, 5)?.unwrap_or_else(|| cx.zero()));
    }
    if head == Func::InverseMellinTransform {
        let (lo, hi) = mellin_strip(cx, &a.value(0))?.ok_or_else(|| Error::Unsupported("inverse Mellin needs a Function with a known fundamental strip from the forward transform".into()))?;
        args.extend([lo, hi]);
    }
    let call = cx.func_unevaluated(head, &args)?;
    let result = c.detached(|| {
        cx.transform_doit(
            &call,
            &Hints {
                noconds: Some(false),
                ..Hints::default()
            },
        )
    })?;
    let (mut body, mut conds) = match result {
        Transform::Plain(e) => (e, vec![]),
        Transform::Cond(e, cond) => (e, vec![cond]),
        Transform::Plane(e, plane, cond) => (e, vec![cond, lt(cx, &plane, &real_part(cx, s)?)?]),
        Transform::Strip(e, (lo, hi), cond) => {
            let re = real_part(cx, s)?;
            (e, vec![cond, lt(cx, &lo, &re)?, lt(cx, &re, &hi)?])
        }
    };
    if bela_core::traverse::has_node(
        &body,
        |e| matches!(e.node(), Node::Func(f, _) if f.is_transform()),
    ) {
        // Keep the unresolved transform without claiming a convergence set.
        if fourier.is_some() {
            return Err(unsupported("Fourier").into());
        }
        return Ok((body, None));
    }
    if head == Func::InverseLaplaceTransform {
        // The answer is for positive time, not a bilateral assertion that
        // the input was zero before t=0. Remove only the causal gate at t=0.
        let gate = cx.func_r(Func::Heaviside, vec![s.clone(), cx.rational(1, 2)?])?;
        body = cx.replace_free(&body, &[(gate, cx.one())])?;
    }
    if let Some((scale, prefactor)) = fourier {
        let point = cx.mul([scale, s.clone()])?;
        let rule = [(tmp, point)];
        body = cx.mul([prefactor, cx.replace_free(&body, &rule)?])?;
        for cond in &mut conds {
            *cond = cx.replace_free(cond, &rule)?;
        }
    }
    let base = match kind {
        Kind::Laplace | Kind::Mellin if !inverse => cx.set_singleton(Compound::Complexes),
        Kind::Fourier => cx.reals(),
        _ => positive(cx)?,
    };
    Ok((body, Some(domain(cx, s, base, conds)?)))
}

fn mellin_strip(c: &Context, input: &Value) -> Result<Option<(Expr, Expr)>> {
    let Value::Function(bela_core::raw::FunctionRef::Head(head)) = input else {
        return Ok(None);
    };
    let Some(set) = head.defined_function().and_then(|d| d.domain()) else {
        return Ok(None);
    };
    let Node::Compound(Compound::ConditionSet, args) = set.node() else {
        return Ok(None);
    };
    let [symbol, cond, base] = &args[..] else {
        return Ok(None);
    };
    if base != &c.set_singleton(Compound::Complexes) {
        return Ok(None);
    }
    let re = real_part(c, symbol)?;
    let mut lo = None;
    let mut hi = None;
    let predicates = match cond.node() {
        Node::Compound(Compound::And, items) => items.as_ref(),
        _ => std::slice::from_ref(cond),
    };
    // Recover a fundamental strip only from direct strict bounds. A bound
    // nested inside an Or, or another condition on the contour variable,
    // does not describe a full vertical strip.
    for term in predicates {
        if !bela_core::traverse::has(term, symbol) {
            return Ok(None);
        }
        let Node::Compound(op @ (Compound::StrictLessThan | Compound::StrictGreaterThan), sides) =
            term.node()
        else {
            return Ok(None);
        };
        let [a, b] = &sides[..] else { return Ok(None) };
        let (a, b) = if *op == Compound::StrictLessThan {
            (a, b)
        } else {
            (b, a)
        };
        if a == &re && hi.is_none() && !bela_core::traverse::has(b, symbol) {
            hi = Some(b.clone());
        } else if b == &re && lo.is_none() && !bela_core::traverse::has(a, symbol) {
            lo = Some(a.clone());
        } else {
            return Ok(None);
        }
    }
    if lo.is_none() && hi.is_none() {
        return Ok(None);
    }
    Ok(Some((
        lo.unwrap_or_else(|| c.neg_oo()),
        hi.unwrap_or_else(|| c.oo()),
    )))
}

fn custom(
    c: &Ctx<'_>,
    a: &Args,
    f: &Expr,
    x: &Expr,
    s: &Expr,
    inverse: bool,
) -> Result<(Expr, Option<Expr>)> {
    let cx = c.core;
    let kernel = a.value(if inverse { 8 } else { 6 });
    if !c.host.is_callable(&kernel) {
        return Err(Error::InvalidArgument(
            if inverse {
                "custom inverse requires inverse_kernel="
            } else {
                "custom transform requires kernel="
            }
            .into(),
        )
        .into());
    }
    let value = c.host.call_native_view(
        &kernel,
        vec![Value::Expr(s.clone()), Value::Expr(x.clone())],
    )?;
    let g = cx.mul([f.clone(), c.sympify_expr(&value)?])?;
    let over = a.value(7);
    let bounds = if let Some(Items::Sequence(v)) = c.items(&over)? {
        let [lo, hi] = &v[..] else {
            return Err(
                Error::InvalidArgument("over= needs two endpoints or a domain".into()).into(),
            );
        };
        (c.convert(lo)?, c.convert(hi)?, false)
    } else {
        let set = c.convert(&over)?;
        match set.node() {
                Node::Compound(Compound::Reals, _) => (cx.neg_oo(), cx.oo(), false),
                Node::Compound(Compound::Integers, _) => (cx.neg_oo(), cx.oo(), true),
                Node::Compound(Compound::Interval, v) if v.len() >= 2 => {
                    (v[0].clone(), v[1].clone(), false)
                }
                Node::Compound(Compound::Range, v) if v.len() == 3 && v[2].is_one() => {
                    (v[0].clone(), cx.sub(&v[1], &cx.one())?, true)
                }
                _ => return Err(Error::Unsupported(
                    "custom transform over= needs Reals, an interval, a pair, Integers, or a unit-step Range"
                        .into(),
                )
                .into()),
            }
    };
    let limit = cx.tuple(&[x.clone(), bounds.0, bounds.1])?;
    let result = if bounds.2 {
        cx.intern(Node::Compound(Compound::Sum, vec![g, limit].into()))
    } else {
        c.detached(|| bela_integrals::integrate(cx, &g, &[limit]))?
    };
    Ok((result, None))
}
