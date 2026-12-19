//! SymPy's unbound methods on an object of another class.
//!
//! `Pow.as_base_exp(x + y)` in SymPy runs `Pow`'s body on the sum, and
//! bela's adapters both name the operation (`Pow.as_base_exp`: the Python
//! class attribute is that operation's descriptor, C dispatches on the
//! name). Most class-named operations share one kernel, which follows the
//! receiver's own class; [`kernel`] gives the named class's body for a
//! receiver that is not an instance of the operation's class, and
//! [`crate::Op::run`] uses it before the shared kernel. An operation with
//! no entry here runs its shared kernel for every receiver.
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Kernel, Op};
use crate::value::Value;
use bela_core::{Compound, Expr, Node, Number};

use crate::ops::core_round4 as round4;
use crate::ops::core_shapes as shapes;

/// What the named class's body does with another class's object.
#[derive(Clone, Copy)]
enum Body {
    /// Its own port.
    Port(Kernel),
    /// It reads an attribute only its class has (`self.p`): AttributeError.
    Attribute(&'static str),
    /// It returns `self` (`Infinity.floor`).
    Receiver,
}

/// The named classes' bodies by operation. Operations without an entry run
/// their shared kernel for every receiver.
static BODIES: &[(&Op, Body)] = &[
    (&shapes::MUL_AS_NUMER_DENOM, Body::Port(mul_as_numer_denom)),
    (&shapes::POW_AS_NUMER_DENOM, Body::Port(pow_as_numer_denom)),
    (&shapes::MUL_AS_BASE_EXP, Body::Port(mul_as_base_exp)),
    (&shapes::POW_AS_BASE_EXP, Body::Port(pow_as_base_exp)),
    (
        &shapes::RATIONAL_AS_CONTENT_PRIMITIVE,
        Body::Port(rational_as_content_primitive),
    ),
    (&shapes::MUL_AS_REAL_IMAG, Body::Port(mul_as_real_imag)),
    (&shapes::ADD_AS_TWO_TERMS, Body::Port(add_as_two_terms)),
    (&shapes::MUL_AS_TWO_TERMS, Body::Port(mul_as_two_terms)),
    (&shapes::INTEGER_AS_NUMER_DENOM, Body::Port(self_one)),
    (
        &shapes::NUMBER_COULD_EXTRACT_MINUS_SIGN,
        Body::Port(number_could_extract_minus_sign),
    ),
    (
        &shapes::MUL_COULD_EXTRACT_MINUS_SIGN,
        Body::Port(mul_could_extract_minus_sign),
    ),
    (&shapes::RATIONAL_AS_NUMER_DENOM, Body::Attribute("p")),
    (&shapes::RATIONAL_FLOOR, Body::Attribute("p")),
    (&shapes::RATIONAL_CEILING, Body::Attribute("p")),
    (&shapes::FLOAT_FLOOR, Body::Attribute("_mpf_")),
    (&shapes::FLOAT_CEILING, Body::Attribute("_mpf_")),
    (&round4::M22, Body::Attribute("p")),
    (&round4::M28, Body::Attribute("expr")),
    (&shapes::INTEGER_FLOOR, Body::Port(integer_from_p)),
    (&shapes::INTEGER_CEILING, Body::Port(integer_from_p)),
    (&shapes::ADD_AS_COEFF_ADD, Body::Port(add_as_coeff_add)),
    (&shapes::MUL_AS_COEFF_MUL, Body::Port(mul_as_coeff_mul)),
    (&shapes::ADD_REMOVEO, Body::Port(add_remove_o)),
    (&shapes::POW_INVERSE, Body::Port(pow_inverse)),
    (&shapes::ADD_AS_REAL_IMAG, Body::Port(add_as_real_imag)),
    (&shapes::POW_AS_REAL_IMAG, Body::Port(pow_as_real_imag)),
    (
        &shapes::MUL_AS_CONTENT_PRIMITIVE,
        Body::Port(mul_as_content_primitive),
    ),
    (
        &shapes::POW_AS_CONTENT_PRIMITIVE,
        Body::Port(pow_as_content_primitive),
    ),
    (&round4::M24, Body::Port(mul_as_powers_dict)),
    (&round4::M9, Body::Receiver),
    (&round4::M10, Body::Receiver),
    (&round4::M11, Body::Receiver),
    (&round4::M12, Body::Receiver),
    (&round4::M13, Body::Receiver),
    (&round4::M14, Body::Receiver),
];

/// `op`'s own class body run on its receiver (`args[0]`) when that is an
/// expression of a class that is not (a subclass of) `op`'s class, else
/// None.
pub fn run(op: &Op, ctx: &Ctx<'_>, args: &Args) -> Option<Result<Value>> {
    let owner = op.receiver?;
    let body = BODIES
        .iter()
        .find(|(o, _)| std::ptr::eq(*o, op))
        .map(|(_, b)| b);
    let fdiff = match body {
        Some(_) => None,
        None => Some(fdiff_owner(op, owner)?),
    };
    let receiver = args.value(0);
    let Value::Expr(e) = &receiver else {
        return None;
    };
    if crate::object::value::mro(&receiver).contains(&owner) {
        return None;
    }
    let body = match (body, fdiff) {
        (Some(b), _) => b,
        (None, Some(f)) => return Some(foreign_fdiff(ctx, args, e, f)),
        (None, None) => return None,
    };
    Some(match body {
        Body::Port(k) => k(ctx, args),
        Body::Attribute(attr) => Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute '{attr}'",
            bela_core::order::class_name(e)
        ))
        .into()),
        Body::Receiver => Ok(receiver.clone()),
    })
}

/// The existing attribute-only unbound-receiver policy, selected by its owner.
pub fn attribute_receiver(
    op: &Op,
    _ctx: &Ctx<'_>,
    args: &Args,
    attr: &str,
) -> Option<Result<Value>> {
    let owner = op.receiver?;
    let receiver = args.value(0);
    let Value::Expr(e) = &receiver else {
        return None;
    };
    if crate::object::value::mro(&receiver).contains(&owner) {
        return None;
    }
    Some(Err(bela_core::Error::Attribute(format!(
        "'{}' object has no attribute '{attr}'",
        bela_core::order::class_name(e)
    ))
    .into()))
}

fn pair(a: Expr, b: Expr) -> Value {
    Value::Tuple(vec![Value::Expr(a), Value::Expr(b)])
}

/// `Mul.as_real_imag(deep=True, **hints)`: the product's split over the
/// receiver's arguments, rebuilt with its class; None when the `ignore`
/// hint equals the remaining factor.
fn mul_as_real_imag(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let ignore = match crate::context::options::option(&a.varkw, "ignore") {
        Some(Value::Expr(i)) => Some(i),
        _ => None,
    };
    let c = ctx.core;
    Ok(
        match ctx.detached(|| c.mul_real_imag_foreign(&e, ignore))? {
            Some((r, i)) => pair(r, i),
            None => Value::None,
        },
    )
}

/// `Mul.as_numer_denom`: each argument's numerator and denominator, rebuilt
/// with the receiver's class.
fn mul_as_numer_denom(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    if e.args().is_empty() {
        // `numers, denoms = list(zip(*[...]))` of no arguments.
        return Err(unpack(0));
    }
    let (mut ns, mut ds) = (vec![], vec![]);
    for f in bela_core::order::sympy_args(&e) {
        let (n, d) = ctx.core.numer_denom(&f)?;
        ns.push(n);
        ds.push(d);
    }
    Ok(pair(
        ctx.core.func_call(&e, ns)?,
        ctx.core.func_call(&e, ds)?,
    ))
}

/// `Mul.as_base_exp`: the common exponent of the arguments' `as_base_exp`
/// with the bases rebuilt by the receiver's class, else `(self, 1)`; an
/// atom has no exponent (`(S.Half, None)`, a TypeError where its class
/// can't be built without arguments).
fn mul_as_base_exp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let (mut e1, mut bases, mut nc) = (None::<Expr>, vec![], 0);
    for m in bela_core::order::sympy_args(&e) {
        let (b, x) = ctx.core.base_exp(&m)?;
        if !bela_core::assume::commutes(&b) {
            nc += 1;
        }
        match &e1 {
            None => e1 = Some(x),
            Some(y) if *y != x || nc > 1 => return Ok(pair(e, ctx.core.integer(1))),
            Some(_) => {}
        }
        bases.push(b);
    }
    Ok(Value::Tuple(vec![
        Value::Expr(ctx.core.func_call(&e, bases)?),
        e1.map_or(Value::None, Value::Expr),
    ]))
}

/// `Pow.as_base_exp`: the two arguments, `(q, -e)` for a base `1/q`.
fn pow_as_base_exp(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let args = bela_core::order::sympy_args(&e);
    if args.len() != 2 {
        // `b, e = self.args`
        return Err(unpack(args.len()));
    }
    let (b, x) = (args[0].clone(), args[1].clone());
    if let Some(Number::Rational(r)) = b.as_number() {
        if r.numer().is_one() {
            let q = ctx.core.number(Number::Integer(r.denom().clone()));
            return Ok(pair(q, ctx.core.neg(&x)?));
        }
    }
    Ok(pair(b, x))
}

/// `Pow.as_numer_denom` on another class: the receiver's `as_base_exp`
/// split, with SymPy's sign rules, rebuilt by the receiver's class.
fn pow_as_numer_denom(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    use bela_core::assume::{Fact, ask};
    let e = a.basic(ctx, 0)?;
    // (`Float(n, exp)` reads the exponent as a precision: not ported.)
    if matches!(e.as_number(), Some(Number::Float(_))) {
        return (crate::ops::expr_methods::EXPR_AS_NUMER_DENOM.kernel)(ctx, a);
    }
    let core = ctx.core;
    let one = core.integer(1);
    if !bela_core::assume::commutes(&e) {
        return Ok(pair(e, one));
    }
    // `self.as_base_exp()`: the receiver's own method.
    let (base, mut exp) = core.base_exp(&e)?;
    if base.is_one() {
        return Ok(pair(e, one));
    }
    let (mut n, mut d) = core.numer_denom(&base)?;
    let mut neg_exp = ask(&exp, Fact::Negative);
    if matches!(exp.node(), Node::Mul(_))
        && neg_exp != Some(true)
        && ask(&exp, Fact::Positive) != Some(true)
    {
        neg_exp = Some(core.has_minus_sign(&exp)?);
    }
    let int_exp = ask(&exp, Fact::Integer) == Some(true);
    if !(ask(&d, Fact::ExtendedReal) == Some(true) || int_exp) {
        n = base.clone();
        d = one.clone();
    }
    match ask(&d, Fact::Nonpositive) {
        Some(true) => {
            n = core.neg(&n)?;
            d = core.neg(&d)?;
        }
        None if !int_exp => {
            n = base.clone();
            d = one.clone();
        }
        _ => {}
    }
    if neg_exp == Some(true) {
        std::mem::swap(&mut n, &mut d);
        exp = core.neg(&exp)?;
    }
    let build = |x: &Expr| core.func_call(&e, vec![x.clone(), exp.clone()]);
    if ask(&exp, Fact::Infinite) == Some(true) {
        if n.is_one() && !d.is_one() {
            return Ok(pair(n, build(&d)?));
        }
        if !n.is_one() && d.is_one() {
            return Ok(pair(build(&n)?, d));
        }
    }
    Ok(pair(build(&n)?, build(&d)?))
}

/// `Rational.as_content_primitive`: `(self, 1)` for a positive receiver,
/// `(-self, -1)` for another nonzero one, `(1, self)` for zero.
fn rational_as_content_primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let core = ctx.core;
    if e.is_zero() {
        return Ok(pair(core.integer(1), e));
    }
    if bela_core::assume::ask(&e, bela_core::assume::Fact::Positive) == Some(true) {
        return Ok(pair(e, core.integer(1)));
    }
    Ok(pair(core.neg(&e)?, core.integer(-1)))
}

/// Python's ValueError for unpacking `n` values into two names.
fn unpack(n: usize) -> crate::error::NativeError {
    bela_core::Error::InvalidArgument(if n < 2 {
        format!("not enough values to unpack (expected 2, got {n})")
    } else {
        format!("too many values to unpack (expected 2, got {n})")
    })
    .into()
}

/// `Add.as_two_terms`: `self.args[0], self._new_rawargs(*self.args[1:])`;
/// only a product also has `_new_rawargs`.
fn add_as_two_terms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let mut args = bela_core::order::sympy_args(&e);
    if args.is_empty() {
        return Err(bela_core::Error::Index("tuple index out of range".into()).into());
    }
    if !matches!(e.node(), Node::Mul(_)) {
        return Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute '_new_rawargs'",
            bela_core::order::class_name(&e)
        ))
        .into());
    }
    let first = args.remove(0);
    let rest = if args.len() == 1 {
        args.remove(0)
    } else {
        ctx.core.mul_unevaluated(args)?
    };
    Ok(pair(first, rest))
}

/// `Mul.as_two_terms`: `(1, self)` for one argument, the two arguments, else
/// `self.args[0], self._new_rawargs(*self.args[1:])` (a sum's).
fn mul_as_two_terms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let mut args = bela_core::order::sympy_args(&e);
    match args.len() {
        0 => Err(bela_core::Error::Index("tuple index out of range".into()).into()),
        1 => Ok(pair(ctx.core.integer(1), e)),
        2 => Ok(pair(args[0].clone(), args[1].clone())),
        _ if matches!(e.node(), Node::Add(_)) => {
            let first = args.remove(0);
            Ok(pair(first, ctx.core.add_unevaluated(args)?))
        }
        _ => Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute '_new_rawargs'",
            bela_core::order::class_name(&e)
        ))
        .into()),
    }
}

/// `Integer.as_numer_denom`: `(self, 1)`.
fn self_one(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(pair(a.basic(ctx, 0)?, ctx.core.integer(1)))
}

/// `Number.could_extract_minus_sign`: `bool(self.is_extended_negative)`.
fn number_could_extract_minus_sign(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    Ok(Value::Bool(
        bela_core::assume::ask(&e, bela_core::assume::Fact::ExtendedNegative) == Some(true),
    ))
}

/// `Mul.could_extract_minus_sign`: False when `self == -self`, else whether
/// the first argument is a negative Number (`c.is_Number and
/// c.is_extended_negative`: False for a non-Number).
fn mul_could_extract_minus_sign(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    if ctx.core.neg(&e)? == e {
        return Ok(Value::Bool(false));
    }
    let args = bela_core::order::sympy_args(&e);
    let Some(c) = args.first() else {
        return Err(bela_core::Error::Index("tuple index out of range".into()).into());
    };
    Ok(match c.as_number() {
        Some(_) => match bela_core::assume::ask(c, bela_core::assume::Fact::ExtendedNegative) {
            Some(b) => Value::Bool(b),
            None => Value::None,
        },
        None => Value::Bool(false),
    })
}

fn attribute(e: &Expr, attr: &str) -> crate::error::NativeError {
    bela_core::Error::Attribute(format!(
        "'{}' object has no attribute '{attr}'",
        bela_core::order::class_name(e)
    ))
    .into()
}

/// SymPy's `is_Number`: numbers and `oo`, `-oo`, `nan`.
fn is_number_class(e: &Expr) -> bool {
    e.as_number().is_some() || matches!(e.node(), Node::Special(s) if s.is_number_class())
}

/// SymPy's `is_Rational`.
fn is_rational_class(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

/// `self._new_rawargs(*args)`: only sums and products have it (an
/// unevaluated rebuild; no arguments give the identity, one gives itself).
fn new_rawargs(ctx: &Ctx<'_>, e: &Expr, args: Vec<Expr>) -> Result<Expr> {
    Ok(match e.node() {
        Node::Mul(_) => ctx.core.mul_unevaluated(args)?,
        Node::Add(_) => ctx.core.add_unevaluated(args)?,
        _ => return Err(attribute(e, "_new_rawargs")),
    })
}

fn first_arg(e: &Expr) -> Result<(Expr, Vec<Expr>)> {
    let mut args = bela_core::order::sympy_args(e);
    if args.is_empty() {
        return Err(bela_core::Error::Index("tuple index out of range".into()).into());
    }
    let first = args.remove(0);
    Ok((first, args))
}

/// `Integer.floor`/`Integer.ceiling`: `Integer(self.p)`.
fn integer_from_p(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    match e.as_number() {
        Some(Number::Rational(r)) => Ok(Value::Expr(
            ctx.core.number(Number::Integer(r.numer().clone())),
        )),
        _ => Err(attribute(&e, "p")),
    }
}

/// `Add.as_coeff_Add(rational=False)`: a leading Number and the rest
/// (`self._new_rawargs`), else `(0, self)`.
fn add_as_coeff_add(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let rational = a.truthy(ctx, 1)?;
    let (coeff, rest) = first_arg(&e)?;
    if (is_number_class(&coeff) && !rational) || is_rational_class(&coeff) {
        let rest = new_rawargs(ctx, &e, rest)?;
        return Ok(pair(coeff, rest));
    }
    Ok(pair(ctx.core.integer(0), e))
}

/// `Mul.as_coeff_Mul(rational=False)`.
fn mul_as_coeff_mul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    use bela_core::assume::{Fact, ask};
    let e = a.basic(ctx, 0)?;
    let rational = a.truthy(ctx, 1)?;
    let (coeff, mut rest) = first_arg(&e)?;
    if is_number_class(&coeff) {
        if !rational || is_rational_class(&coeff) {
            if rest.len() == 1 {
                return Ok(pair(coeff, rest.remove(0)));
            }
            let rest = new_rawargs(ctx, &e, rest)?;
            return Ok(pair(coeff, rest));
        }
        if ask(&coeff, Fact::ExtendedNegative) == Some(true) {
            rest.insert(0, ctx.core.neg(&coeff)?);
            let rest = new_rawargs(ctx, &e, rest)?;
            return Ok(pair(ctx.core.integer(-1), rest));
        }
    }
    Ok(pair(ctx.core.integer(1), e))
}

/// `Add.removeO`: `self._new_rawargs` of the arguments that are not
/// `Order`s.
fn add_remove_o(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let args = bela_core::order::sympy_args(&e)
        .into_iter()
        .filter(|x| bela_core::order::class_name(x) != "Order")
        .collect();
    Ok(Value::Expr(new_rawargs(ctx, &e, args)?))
}

/// `Pow.inverse`: reads `self.base`, which only `exp` also has.
fn pow_inverse(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    if matches!(e.node(), Node::Func(bela_core::Func::Exp, _)) {
        return (shapes::POW_INVERSE.kernel)(ctx, a);
    }
    Err(attribute(&e, "base"))
}

/// `Add.as_real_imag(deep=True, **hints)`: each argument's split, rebuilt
/// with the receiver's class (`self.func`); no hint is read.
fn add_as_real_imag(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let deep = a.truthy(ctx, 1)?;
    let c = ctx.core;
    let (mut re, mut im) = (vec![], vec![]);
    for t in bela_core::order::sympy_args(&e) {
        let (r, i) = ctx.detached(|| c.as_real_imag_deep(&t, deep))?;
        re.push(r);
        im.push(i);
    }
    Ok(pair(c.func_call(&e, re)?, c.func_call(&e, im)?))
}

/// `Pow.as_real_imag`: its first read is `self.exp`, which only `exp`
/// also has (and whose body is then the power's).
fn pow_as_real_imag(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    if matches!(e.node(), Node::Func(bela_core::Func::Exp, _)) {
        return (shapes::POW_AS_REAL_IMAG.kernel)(ctx, a);
    }
    Err(attribute(&e, "exp"))
}

/// `Mul.as_content_primitive(radical, clear)`: the product of the
/// arguments' contents, and the receiver's class (`self.func`) of their
/// primitive parts other than 1.
fn mul_as_content_primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let (radical, clear) = (a.truthy(ctx, 1)?, a.truthy(ctx, 2)?);
    let core = ctx.core;
    let (mut coef, mut args) = (core.integer(1), vec![]);
    for t in bela_core::order::sympy_args(&e) {
        let (c, p) = ctx.detached(|| core.content_primitive(&t, radical, clear))?;
        coef = core.mul([coef, c])?;
        if !p.is_one() {
            args.push(p);
        }
    }
    Ok(pair(coef, core.func_call(&e, args)?))
}

/// `Pow.as_content_primitive(radical, clear)` on the receiver's own
/// `as_base_exp`, rebuilt with its class (`self.func(b, e)`).
fn pow_as_content_primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let (radical, clear) = (a.truthy(ctx, 1)?, a.truthy(ctx, 2)?);
    let core = ctx.core;
    let build = |b: &Expr, x: &Expr| core.func_call(&e, vec![b.clone(), x.clone()]);
    let (b, x) = core.base_exp(&e)?;
    let (bc, bp) = ctx.detached(|| core.content_primitive(&b, radical, clear))?;
    let b = core.keep_coeff_with(&bc, &bp, true, false);
    let (ce, pe) = ctx.detached(|| core.content_primitive(&x, radical, clear))?;
    if is_rational_class(&b) {
        // `h, t = pe.as_coeff_Add()`
        let (h, t) = match pe.node() {
            Node::Add(_) => {
                let (first, rest) = first_arg(&pe)?;
                if is_number_class(&first) {
                    (first, core.add_unevaluated(rest)?)
                } else {
                    (core.integer(0), pe.clone())
                }
            }
            _ if is_number_class(&pe) => (pe.clone(), core.integer(0)),
            _ => (core.integer(0), pe.clone()),
        };
        if is_rational_class(&h) && !b.is_zero() {
            let ceh = core.mul([ce.clone(), h])?;
            let mut c = build(&b, &ceh)?;
            let mut r = core.integer(0);
            let q = match ceh.as_number() {
                Some(Number::Rational(v)) => core.number(Number::Integer(v.denom().clone())),
                _ => core.integer(1),
            };
            if !is_rational_class(&c) {
                // `iceh, r = divmod(ceh.p, ceh.q)`
                if let Some(Number::Rational(v)) = ceh.as_number() {
                    let (iceh, m) = v.numer().div_mod_floor(v.denom());
                    r = core.number(Number::Integer(m));
                    c = build(&b, &core.number(Number::Integer(iceh)))?;
                }
            }
            let shift = core.div(&core.div(&r, &ce)?, &q)?;
            let rest = core.keep_coeff_with(&ce, &core.add([t, shift])?, true, false);
            return Ok(pair(c, build(&b, &rest)?));
        }
    }
    let x = core.keep_coeff_with(&ce, &pe, true, false);
    if is_rational_class(&x) && matches!(b.node(), Node::Mul(_)) {
        let (h, t) = ctx.detached(|| core.content_primitive(&b, radical, clear))?;
        let hx = build(&h, &x)?;
        // `c, m = hx.as_coeff_Mul()`
        let (c, m) = match hx.node() {
            Node::Mul(_) => {
                let (first, rest) = first_arg(&hx)?;
                if is_number_class(&first) {
                    let m = if rest.len() == 1 {
                        rest[0].clone()
                    } else {
                        core.mul_unevaluated(rest)?
                    };
                    (first, m)
                } else {
                    (core.integer(1), hx.clone())
                }
            }
            _ if is_number_class(&hx) => (hx.clone(), core.integer(1)),
            _ => (core.integer(1), hx.clone()),
        };
        let (m, me) = core.base_exp(&m)?;
        if m.is_one() || me == x {
            let base = core.keep_coeff_with(&m, &t, true, false);
            return Ok(pair(c, build(&base, &x)?));
        }
    }
    Ok(pair(core.integer(1), build(&b, &x)?))
}

/// `Mul.as_powers_dict`: the arguments' `as_powers_dict` summed per base
/// in a `defaultdict(int)` (`-oo` gives Python int exponents).
fn mul_as_powers_dict(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    enum Exp {
        Int(i64),
        Expr(Expr),
    }
    let e = a.basic(ctx, 0)?;
    let core = ctx.core;
    let mut d: Vec<(Expr, Exp)> = vec![];
    for t in bela_core::order::sympy_args(&e) {
        let items = if matches!(
            t.node(),
            Node::Special(bela_core::Special::NegativeInfinity)
        ) {
            vec![
                (core.integer(-1), Exp::Int(1)),
                (core.special(bela_core::Special::Infinity), Exp::Int(1)),
            ]
        } else {
            core.as_powers_dict(&t)
                .into_iter()
                .map(|(b, x)| (b, Exp::Expr(x)))
                .collect()
        };
        for (b, x) in items {
            match d.iter_mut().find(|(k, _)| *k == b) {
                None => d.push((b, x)),
                Some((_, old)) => {
                    *old = match (&*old, x) {
                        (Exp::Int(m), Exp::Int(n)) => Exp::Int(m + n),
                        (Exp::Int(m), Exp::Expr(y)) => Exp::Expr(core.add([core.integer(*m), y])?),
                        (Exp::Expr(y), Exp::Int(n)) => {
                            Exp::Expr(core.add([y.clone(), core.integer(n)])?)
                        }
                        (Exp::Expr(y), Exp::Expr(z)) => Exp::Expr(core.add([y.clone(), z])?),
                    }
                }
            }
        }
    }
    let items = d
        .into_iter()
        .map(|(b, x)| {
            let v = match x {
                Exp::Int(n) => Value::Int(bela_core::Integer::from(n)),
                Exp::Expr(y) => Value::Expr(y),
            };
            (Value::Expr(b), v)
        })
        .collect();
    ctx.host.int_defaultdict(items)
}

/// Function classes with supported named `fdiff` bodies. Unary classes use
/// a formula in `self.args[0]` (and `self`); multi-argument classes select
/// their argument-reading shape explicitly.
fn fdiff_owner(op: &Op, owner: &str) -> Option<bela_core::Func> {
    if !op.name.ends_with(".fdiff") || !op.sympy.starts_with("sympy.functions.") {
        return None;
    }
    let f = bela_core::Func::from_name(owner)?;
    if f == bela_core::Func::Polygamma {
        return Some(f);
    }
    // `DiracDelta.fdiff` builds `self.func(self.args[0], k + 1)`; other
    // classes with optional arguments unpack a fixed count (`zeta`).
    use bela_core::Func::{Heaviside, LambertW, Log};
    let optional = matches!(f, Heaviside | LambertW | Log);
    ((f.arity() == 1 && (f.max_arity() == 1 || optional)) || f == Heaviside).then_some(f)
}

/// `<cls>.fdiff(receiver, argindex)` for a receiver of another class.
/// The unary formula substitutes `cls(receiver.args[0])` with the receiver
/// where the body uses `self` (`tan.fdiff(sin(x))` is `sin(x)**2 + 1`).
fn foreign_fdiff(ctx: &Ctx<'_>, a: &Args, e: &Expr, f: bela_core::Func) -> Result<Value> {
    use bela_core::Func::{Cot, Erfcinv, Erfinv, Exp, Gamma, Heaviside, LambertW, Log, Sinc, Tan};
    if f == bela_core::Func::Polygamma {
        return foreign_fdiff_slice_two(ctx, a, e, f, 2);
    }
    let core = ctx.core;
    let given = a.value(1);
    let args = bela_core::order::sympy_args(e);
    // `self.args[:k]`: a class with optional arguments (`LambertW(x, k)`)
    // reads the receiver's second argument too; `log` reads only the
    // first, and `Heaviside.fdiff` is `DiracDelta(self.args[0])`.
    let k = match f {
        Log | Heaviside => 1,
        _ => args.len().clamp(1, f.max_arity()),
    };
    // The class's formula in dummies, then the receiver's arguments put in
    // (evaluating, as SymPy builds the formula from them); an atom has no
    // `args[0]`, so a formula that reads it is an IndexError, one in `self`
    // alone (`tan`'s `1 + self**2`) still answers.
    let dummies = (0..k)
        .map(|_| core.dummy(Some("a"), &[], None))
        .collect::<bela_core::Result<Vec<_>>>()?;
    let g = core.func_unevaluated(f, &dummies)?;
    let bound =
        crate::bind::bind::<String>(a.op, vec![Value::Expr(g.clone()), given.clone()], vec![])?;
    let d = match (a.op.kernel)(ctx, &bound) {
        Ok(Value::Expr(d)) => d,
        Ok(other) => return Ok(other),
        // `LambertW` and `sinc` read `self.args[0]` before `argindex`.
        Err(_) if args.is_empty() && matches!(f, LambertW | Sinc) => {
            return Err(bela_core::Error::Index("tuple index out of range".into()).into());
        }
        // `ArgumentIndexError(self, argindex)` names the receiver.
        Err(_) => {
            return Err(bela_core::Error::InvalidArgument(format!(
                "{}{} for Function {}",
                bela_core::ARGUMENT_INDEX_ERROR,
                ctx.host.to_str(&given)?,
                ctx.host.to_str(&Value::Expr(e.clone()))?
            ))
            .into());
        }
    };
    let index_error = || -> crate::error::NativeError {
        bela_core::Error::Index("tuple index out of range".into()).into()
    };
    // A Piecewise receiver's `args[0]` is an `ExprCondPair`, no `Expr`: the
    // class's formula fails at its first Python operator on it.
    if let Some(a0) = args.first()
        && matches!(a0.node(), Node::Compound(Compound::ExprCondPair, _))
        && let Some(err) = expr_cond_pair_fdiff_error(f)
    {
        return Err(err.into());
    }
    // Only `tan`, `cot` and `exp` use `self` itself; `gamma`, `erfinv` and
    // `erfcinv` rebuild `self.func(self.args[0])` (the receiver only when
    // that is its one argument); the others build `cls(self.args[0])`.
    let mut map = bela_core::hash::ExprMap::default();
    let replacement = match f {
        Tan | Cot | Exp => Some(e.clone()),
        Gamma | Erfinv | Erfcinv if args.len() == 1 => Some(e.clone()),
        Gamma | Erfinv | Erfcinv => match args.first() {
            None => return Err(index_error()),
            Some(_) if bela_core::order::class_name(e) == "Pow" => {
                return Err(bela_core::Error::Type(
                    "Pow.__new__() missing 1 required positional argument: 'e'".into(),
                )
                .into());
            }
            Some(a0) => Some(core.func_call(e, vec![a0.clone()])?),
        },
        // Explicit owning-class applications already rebuild when the
        // dummy arguments are filled. Do not evaluate an unused constructor.
        _ => None,
    };
    if let Some(r) = replacement {
        map.insert(g, r);
    }
    for (dm, arg) in dummies.iter().zip(&args) {
        map.insert(dm.clone(), arg.clone());
    }
    let out = bela_core::subs::xreplace(std::slice::from_ref(&d), &map)?
        .pop()
        .expect("one root");
    let free = core.free_symbols(&out);
    if dummies.iter().any(|dm| free.contains(dm)) {
        return Err(index_error());
    }
    Ok(Value::Expr(out))
}

/// The error of `<cls>.fdiff` whose `self.args[0]` is an `ExprCondPair`
/// (a Piecewise receiver): the first operator of the class's formula, for
/// the classes whose formula starts with Python arithmetic on it or an
/// `Expr` method (`z**2` in `1/sqrt(1 - z**2)`, `z - 1` in `acosh`, `1/z`
/// in `log`, `extract_multiplicatively` in `polygamma`).
fn expr_cond_pair_fdiff_error(f: bela_core::Func) -> Option<bela_core::Error> {
    use bela_core::Func::{
        Acos, Acosh, Acot, Acoth, Acsc, Acsch, Asec, Asech, Asin, Asinh, Atan, Atanh, Digamma, Erf,
        Erfc, Erfi, Gamma, Log, LogGamma,
    };
    let binary = |op: &str, l: &str, r: &str| {
        Some(bela_core::Error::Type(format!(
            "unsupported operand type(s) for {op}: '{l}' and '{r}'"
        )))
    };
    match f {
        Asin | Acos | Atan | Acot | Asec | Acsc | Asinh | Atanh | Acoth | Asech | Acsch | Erf
        | Erfc | Erfi => binary("** or pow()", "ExprCondPair", "int"),
        Acosh => binary("-", "ExprCondPair", "int"),
        Log => binary("/", "int", "ExprCondPair"),
        Gamma | LogGamma | Digamma => Some(bela_core::Error::Attribute(
            "'ExprCondPair' object has no attribute 'extract_multiplicatively'".into(),
        )),
        _ => None,
    }
}

/// Bodies that first check one argument index, then unpack `self.args[:2]`
/// and build an explicit owning-class formula (not `self.func`). In
/// particular `polygamma.fdiff(e, 2)` is `polygamma(e.args[0] + 1, e.args[1])`.
fn foreign_fdiff_slice_two(
    ctx: &Ctx<'_>,
    a: &Args,
    e: &Expr,
    function: bela_core::Func,
    index: i64,
) -> Result<Value> {
    let given = a.value(1);
    let canonical_index = Value::Int(bela_core::Integer::from(index));
    // Python compares `argindex == 2`, rather than requiring __index__ or
    // narrowing to a machine integer. Equal floats work; huge integers fail
    // with ArgumentIndexError, before any receiver argument is inspected.
    if !ctx.host.eq(&given, &canonical_index)? {
        return Err(bela_core::Error::InvalidArgument(format!(
            "{}{} for Function {}",
            bela_core::ARGUMENT_INDEX_ERROR,
            ctx.host.to_str(&given)?,
            ctx.host.to_str(&Value::Expr(e.clone()))?
        ))
        .into());
    }
    let actual = bela_core::order::sympy_args(e);
    if actual.len() < 2 {
        return Err(unpack(actual.len()));
    }
    if matches!(
        actual[0].node(),
        Node::Compound(
            bela_core::Compound::Tuple | bela_core::Compound::TupleArg,
            _
        )
    ) {
        // Parameter tuples are Basic containers, not arithmetic Exprs.
        let class = bela_core::order::class_name(&actual[0]);
        return Err(bela_core::Error::Type(format!(
            "unsupported operand type(s) for +: '{class}' and 'int'"
        ))
        .into());
    }
    let core = ctx.core;
    let dummies = (0..2)
        .map(|_| core.dummy(Some("a"), &[], None))
        .collect::<bela_core::Result<Vec<_>>>()?;
    let application = core.func_unevaluated(function, &dummies)?;
    let bound = crate::bind::bind::<String>(
        a.op,
        vec![Value::Expr(application), canonical_index],
        vec![],
    )?;
    let Value::Expr(formula) = (a.op.kernel)(ctx, &bound)? else {
        return Err(bela_core::Error::Type("fdiff formula is not an expression".into()).into());
    };
    // The source uses Python `n + 1`, not an unrestricted Add constructor.
    // In particular a hypergeometric parameter tuple cannot be added to 1.
    let next_order = crate::raw_ops::binary(
        ctx,
        crate::Arith::Add,
        &Value::Expr(actual[0].clone()),
        &Value::int(1),
    )?;
    let shifted_dummy = core.add(vec![dummies[0].clone(), core.integer(1)])?;
    let mut replacements: bela_core::hash::ExprMap<Expr> = dummies
        .into_iter()
        .zip(actual.into_iter().take(2))
        .collect();
    replacements.insert(shifted_dummy, ctx.basic(&next_order)?);
    let result = bela_core::subs::xreplace(&[formula], &replacements)?
        .pop()
        .expect("one root");
    Ok(Value::Expr(result))
}
