//! Local holds are a native carrier, not a parameter on the SymPy dialect.
use std::sync::Arc;

use bela_assumptions_typed::{declare_scripted_symbol, native_symbol};
use bela_core::traverse::has_where;
use bela_core::{Context, Error, Expr, Func, Node, Special};

use crate::op::{Lit, Op, Ty, kwonly, pos, posonly};
use crate::payload::{
    Attempt, BinaryOp, Exposure, OperandSide, Payload, PayloadSpec, PayloadType, Render, UnaryOp,
    ValueFlags, ValueProtocols,
};
use crate::{Ctx, Items, Result, Value};

const MAX_TEXT: usize = 16_384;

/// The held engine syntax is ordered and has not been evaluated. It is
/// deliberately not coerced implicitly to an Expr at an adapter boundary.
#[derive(Debug)]
pub struct HeldExpression {
    pub syntax: Expr,
    source: String,
    atom: bool,
}

fn held(p: &Payload) -> &HeldExpression {
    HELD_EXPRESSION
        .borrow(p)
        .expect("held expression descriptor")
}

fn render(p: &Payload, _: Render) -> Result<String> {
    Ok(held(p).source.clone())
}

fn no_truth(_: &Payload) -> Result<bool> {
    Err(Error::Type("a held expression has no truth value; call evaluate() first".into()).into())
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "HeldExpression",
    class: |_| None,
    identity: |p| Some(held(p) as *const HeldExpression as usize),
    c_kind: |_| 322,
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Ok(None),
    truth: Some(|p, _| no_truth(p)),
    hash: None,
    compare: None,
    binary: Some(compose),
    unary: Some(unary),
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static HELD_EXPRESSION: PayloadType<HeldExpression> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.HeldExpression",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| std::fmt::Debug::fmt(held(p), f),
    legacy_expr: |_| None,
    legacy_truth: Some(no_truth),
    context: |p, c| Ok(c.check(&held(p).syntax)?),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("HeldExpression"),
});

fn wrap(syntax: Expr, source: String, atom: bool) -> Result<Value> {
    if source.len() > MAX_TEXT {
        return Err(
            Error::InvalidArgument("held expression exceeds the text budget".into()).into(),
        );
    }
    Ok(HELD_EXPRESSION.value(Arc::new(HeldExpression {
        syntax,
        source,
        atom,
    })))
}

fn expression(c: &Context, v: &Value) -> Result<Option<Expr>> {
    let expr = match v {
        Value::Expr(e) => e.clone(),
        Value::Int(n) => c.integer(n.clone()),
        // Floats are opt-in in native: write Float(x) or exact("...").
        Value::Float(x) => return Err(crate::bind::floats::bare_float_error(*x).into()),
        _ => return Ok(None),
    };
    c.check(&expr)?;
    Ok(Some(expr))
}

fn is_atom(e: &Expr, text: &str) -> bool {
    // Only simple operands can be concatenated without grouping. A rational
    // or signed number is not an atom in source syntax for the power operator.
    matches!(
        e.node(),
        Node::Symbol(_) | Node::Number(_) | Node::Special(_)
    ) && !text.contains(['-', '+', '/', ' ', '*', '<', '>', '(', ')'])
}

pub static HOLD: Op = Op::function(
    "hold",
    "sympy_bela.ext.native.hold",
    &[pos("operand", Ty::Any)],
    Ty::Any,
    |c, args| {
        let value = args.value(0);
        if let Some(hold) = HELD_EXPRESSION.get(&value) {
            c.core.check(&hold.syntax)?;
            return Ok(value);
        }
        let e = expression(c.core, &value)?.ok_or_else(|| Error::Type(
            "hold requires a native expression or exact number; use Expression.parse(text, hold=True) for text".into()
        ))?;
        let text = bela_core::display::to_str(&e);
        let atom = is_atom(&e, &text);
        wrap(e, text, atom)
    },
);

pub static PARSE: Op = Op::function(
    "parse",
    "sympy_bela.Expression.parse",
    &[
        pos("text", Ty::Str),
        kwonly("hold", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, args| {
        let text = c
            .string_value(&args.value(0))
            .ok_or_else(|| Error::Type("parse requires math text".into()))?;
        let Value::Bool(keep) = args.value(1) else {
            return Err(Error::Type("hold must be bool".into()).into());
        };
        let syntax = bela_parsing::sympy::parse_held_with_scripts(
            c.core,
            &text,
            native_symbol,
            declare_scripted_symbol,
        )
        .map_err(|e| match e {
            bela_parsing::sympy::Fail::Core(e @ (Error::NameConflict(_) | Error::Name(_))) => e,
            e => Error::InvalidArgument(format!("invalid math input: {e}")),
        })?;
        if keep {
            let atom = is_atom(&syntax, &text);
            wrap(syntax, text, atom)
        } else {
            Ok(Value::Expr(release_native(c.core, &syntax)?))
        }
    },
);

/// Use the native construction rules when rebuilding a special function
/// with native-specific construction rules.
fn special_construction(e: &Expr) -> Option<bela_core::build::memo::profile::Scope> {
    has_where(e, |node| {
        if matches!(node.node(), Node::Func(Func::Bernoulli, args) if args.len() == 2) {
            return true;
        }
        matches!(
            node.node(),
            Node::Func(
                Func::Lowergamma
                    | Func::Zeta
                    | Func::Legendre
                    | Func::Laguerre
                    | Func::AssocLaguerre
                    | Func::Gegenbauer
                    | Func::EllipticPi
                    | Func::Erf
                    | Func::Ei
                    | Func::Si
                    | Func::Ci
                    | Func::LogIntegral,
                _
            )
        )
    })
    .then(bela_core::build::memo::profile::native)
}

// The compatibility `doit` sorts a derivative's variables. Native mixed
// partials are ordered operators; even on release, changing that order is
// not a proof. Keep an unresolved graph rather than canonicalizing it.
fn release_native(c: &Context, e: &Expr) -> Result<Expr> {
    c.check(e)?;
    let ordered_partials = bela_core::traverse::has_where(e, |node| {
        let Node::Compound(bela_core::Compound::Derivative, args) = node.node() else {
            return false;
        };
        let Some(first) = args.get(1).and_then(|pair| pair.args().first()) else {
            return false;
        };
        args[2..]
            .iter()
            .any(|pair| pair.args().first().is_some_and(|v| v != first))
    });
    if ordered_partials {
        Ok(e.clone())
    } else {
        let _profile = special_construction(e);
        Ok(c.doit(e)?)
    }
}

pub static EVALUATE: Op = Op::method(
    "HeldExpression.evaluate",
    "sympy_bela.ext.native.HeldExpression.evaluate",
    "HeldExpression",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, args| {
        let value = args.value(0);
        let held = HELD_EXPRESSION
            .get(&value)
            .ok_or_else(|| Error::Type("expected a held expression".into()))?;
        Ok(Value::Expr(release_native(c.core, &held.syntax)?))
    },
);

/// Release deferred operations without consulting a dialect method or its
/// global evaluation flags.
pub static EVALUATE_EXPRESSION: Op = Op::function(
    "native.evaluate",
    "sympy_bela.Expression.evaluate",
    &[posonly("e", Ty::Expr)],
    Ty::Expr,
    |c, args| {
        let e = args.expr(c, 0)?;
        Ok(Value::Expr(release_native(c.core, &e)?))
    },
);

/// The simultaneous substitution of `pairs` in `e`.
fn substitute_pairs(cx: &Context, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
    let _profile = special_construction(e);
    // A scalar placeholder in a declared angle would temporarily turn
    // sin(theta + 30 degrees) into sin(scalar + 30 degrees). Replace
    // symbol keys in scope in one pass without changing their kinds first.
    if pairs.iter().any(|(key, _)| key.has_units())
        && pairs
            .iter()
            .all(|(key, _)| matches!(key.node(), Node::Symbol(_)))
    {
        return Ok(cx.replace_free(e, pairs)?);
    }
    // The general path stands in a scalar placeholder product for each
    // key, which a vector, point or transform node cannot hold.
    if pairs
        .iter()
        .any(|(key, value)| structured(key) || structured(value))
    {
        if independent(cx, pairs) {
            // No replacement mentions any key: substituting in turn
            // gives the same simultaneous result and keeps each kind.
            let mut result = e.clone();
            for (key, value) in pairs {
                result = cx.subs(&result, key, value)?;
            }
            return Ok(result);
        }
        if pairs.iter().all(|(key, _)| structured(key)) {
            // Vector, point and transform keys match only literally, so
            // one structural pass is simultaneous (`{u: v, v: u}` swaps).
            return Ok(cx.replace_free(e, pairs)?);
        }
    }
    Ok(cx.subs_simultaneous_pairs(e, pairs)?)
}

/// A step left undefined at 0 (`heaviside(x)` without `at_zero=`) whose
/// argument the substitution makes exactly 0 raises, as calling
/// `heaviside(0)` does, instead of producing nan (native API design,
/// "Functions sweep").
fn reject_undefined_step(cx: &Context, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<()> {
    let undefined = has_where(e, |node| {
        matches!(
            node.node(),
            Node::Func(Func::Heaviside, args)
                if args.len() == 2
                    && matches!(args[1].node(), Node::Special(Special::NaN))
                    && substitute_pairs(cx, &args[0], pairs)
                        .is_ok_and(|value| value.is_zero())
        )
    });
    if undefined {
        return Err(Error::InvalidArgument(
            "heaviside(0) is undefined without at_zero=: the substitution makes the argument \
             of a step zero; give the value at 0 with heaviside(..., at_zero=...) (for example \
             at_zero=0, 1/2 or 1)"
                .into(),
        )
        .into());
    }
    Ok(())
}

pub static SUBSTITUTE: Op = Op::function(
    "native.substitute",
    "sympy_bela.Expression.substitute",
    &[posonly("e", Ty::Expr), pos("replacements", Ty::Any)],
    Ty::Expr,
    |c, args| {
        let mut e = args.expr(c, 0)?;
        let Some(Items::Mapping(items)) = c.items(&args.value(1))? else {
            return Err(Error::Type("substitute requires a mapping of expressions".into()).into());
        };
        // Functions replace functions first ({f: sin}); the rest are
        // expressions, substituted simultaneously.
        let mut expressions = Vec::with_capacity(items.len());
        for (key, value) in items {
            match crate::function_value::substitute_function(c, &e, &key, &value)? {
                Some(replaced) => e = replaced,
                None => expressions.push((key, value)),
            }
        }
        let patterns = expressions
            .into_iter()
            .map(|(key, value)| {
                let key = c.convert(&key)?;
                let value = c.convert(&value)?;
                Ok((bela_core::order::node_count(&key), key, value))
            })
            .collect::<Result<Vec<_>>>()?;
        // Whole matches win over nested matches, regardless of insertion
        // order; for equally large overlapping algebraic matches, use the
        // engine's expression sort key as the tie breaker.
        let mut keys = bela_core::order::SortKeys;
        let mut patterns = patterns
            .into_iter()
            .map(|(size, key, value)| (size, keys.key(&key), key, value))
            .collect::<Vec<_>>();
        patterns.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let pairs = patterns
            .into_iter()
            .map(|(_, _, key, value)| (key, value))
            .collect::<Vec<_>>();
        for (old, new) in &pairs {
            if old.has_units() || new.has_units() {
                use bela_core::dimension::units::{dimension, require_compatible_kinds};
                dimension(old)?.require_same(&dimension(new)?)?;
                require_compatible_kinds(old, new)?;
            }
        }
        reject_undefined_step(c.core, &e, &pairs)?;
        Ok(Value::Expr(substitute_pairs(c.core, &e, &pairs)?))
    },
);

/// A vector, point, transform or other non-number extension value.
fn structured(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(bela_core::Compound::Ext(head), _)
            if head.flags & bela_core::ext::flags::NOT_A_NUMBER != 0
    )
}

/// No replacement contains a key or a free symbol of one, so no key can
/// match inside a value already substituted.
fn independent(c: &Context, pairs: &[(Expr, Expr)]) -> bool {
    pairs.iter().all(|(key, _)| {
        let symbols = c.free_symbols(key);
        pairs.iter().all(|(_, value)| {
            !bela_core::traverse::has(value, key)
                && symbols.iter().all(|s| !bela_core::traverse::has(value, s))
        })
    })
}

pub static RATIONAL: Op = Op::function(
    "native.Rational",
    "sympy_bela.ext.native.Rational",
    &[
        posonly("text", Ty::Any),
        crate::op::opt("denominator", Ty::Any, Lit::None),
    ],
    Ty::Expr,
    |c, args| {
        let first = args.value(0);
        let denominator = args.value(1);
        if !denominator.is_none() {
            let integer = |v: &Value| match v {
                Value::Int(i) => Ok(i.clone()),
                Value::Expr(e) if let Some(bela_core::Number::Integer(i)) = e.as_number() => {
                    Ok(i.clone())
                }
                _ => Err(Error::Type(
                    "Rational requires exact integer numerator and denominator".into(),
                )),
            };
            let p = integer(&first)?;
            let q = integer(&denominator)?;
            if q.is_zero() {
                return Err(Error::InvalidArgument("denominator must not be zero".into()).into());
            }
            return Ok(Value::Expr(c.core.rational(p, q)?));
        }
        if let Value::Float(x) = first {
            let text = Value::Float(x).py_repr()?;
            return Err(Error::Type(format!(
                "Rational() does not take floats: write Rational(\"{text}\") for the decimal, \
                 or Rational.from_float({text}) for the float's exact binary value"
            ))
            .into());
        }
        let text = c.string(&first, "text")?;
        if text.len() > MAX_TEXT {
            return Err(
                Error::InvalidArgument("rational literal exceeds the text budget".into()).into(),
            );
        }
        let text = text.trim();
        let parts = text.split('/');
        if parts
            .clone()
            .any(|part| part.trim().contains(char::is_whitespace))
        {
            return Err(
                Error::InvalidArgument("whitespace within a rational literal".into()).into(),
            );
        }
        let (p, q) = super::slim_co1_numbers::fraction_literal(text)?.ok_or_else(|| {
            Error::InvalidArgument("expected an exact integer, fraction, or decimal literal".into())
        })?;
        Ok(Value::Expr(c.core.rational(p, q)?))
    },
);

fn operand(c: &Ctx<'_>, value: &Value) -> Result<Option<(Expr, String)>> {
    let (e, text, atom) = if let Some(hold) = HELD_EXPRESSION.get(value) {
        c.core.check(&hold.syntax)?;
        (hold.syntax.clone(), hold.source.clone(), hold.atom)
    } else {
        let Some(e) = expression(c.core, value)? else {
            return Ok(None);
        };
        let text = bela_core::display::to_str(&e);
        let atom = is_atom(&e, &text);
        (e, text, atom)
    };
    if bela_core::expr::classes::is_boolean(&e)
        || bela_core::expr::classes::is_relational(&e)
        || bela_core::set_node::is_set(&e)
    {
        return Ok(None);
    }
    Ok(Some((e, if atom { text } else { format!("({text})") })))
}

fn binary(c: &Ctx<'_>, left: &Value, right: &Value, op: &str) -> Result<Value> {
    let (Some((a, left)), Some((b, right))) = (operand(c, left)?, operand(c, right)?) else {
        return Ok(Value::NotImplemented);
    };
    let cx = c.core;
    let syntax = match op {
        "+" => cx.add_unevaluated(vec![a, b])?,
        "-" => cx.add_unevaluated(vec![a, cx.mul_unevaluated(vec![cx.integer(-1), b])?])?,
        "*" => cx.mul_unevaluated(vec![a, b])?,
        "/" => cx.mul_unevaluated(vec![a, cx.raw_pow(&b, &cx.integer(-1))])?,
        "**" => cx.raw_pow(&a, &b),
        _ => unreachable!("registered held operator"),
    };
    wrap(syntax, format!("{left} {op} {right}"), false)
}

fn compose(
    p: &Payload,
    c: &Ctx<'_>,
    other: &Value,
    op: BinaryOp,
    side: OperandSide,
) -> Result<Attempt<Value>> {
    let symbol = match op {
        BinaryOp::Add => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::TrueDiv => "/",
        BinaryOp::Pow => "**",
        _ => return Ok(Attempt::Declined),
    };
    let this = Value::Payload(p.clone());
    let (left, right) = match side {
        OperandSide::Left => (&this, other),
        OperandSide::Right => (other, &this),
    };
    match binary(c, left, right, symbol)? {
        Value::NotImplemented => Ok(Attempt::Declined),
        value => Ok(Attempt::Handled(value)),
    }
}

fn unary(p: &Payload, c: &Ctx<'_>, op: UnaryOp) -> Result<Attempt<Value>> {
    let this = Value::Payload(p.clone());
    match op {
        UnaryOp::Pos => Ok(Attempt::Handled(this)),
        UnaryOp::Neg => {
            let Some((e, text)) = operand(c, &this)? else {
                return Ok(Attempt::Declined);
            };
            Ok(Attempt::Handled(wrap(
                c.core.mul_unevaluated(vec![c.core.integer(-1), e])?,
                format!("-{text}"),
                false,
            )?))
        }
        _ => Ok(Attempt::Declined),
    }
}

crate::register_ops! { HOLD, PARSE, EVALUATE, EVALUATE_EXPRESSION, SUBSTITUTE, RATIONAL }
