//! `f(...).fdiff(argindex)`: the derivative of a function application
//! with respect to its argument number `argindex` (from 1).

use bela_core::{Compound, Error, Expr, Func, Node, Special};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;

pub mod combinatorial;
pub mod elementary;
pub mod special;

/// `<class>.fdiff(self, argindex)` of the class `$cls` in
/// `sympy.functions.<$module>`: `$argindex` is SymPy's parameter (its
/// default differs by class), `$raising` the argument numbers SymPy's
/// method refuses with `ArgumentIndexError`.
macro_rules! fn_fdiff {
    ($stat:ident, $module:literal, $cls:literal, $argindex:expr, $raising:expr) => {
        pub static $stat: Op = Op::method(
            concat!($cls, ".fdiff"),
            concat!("sympy.functions.", $module, ".", $cls, ".fdiff"),
            $cls,
            &[pos("self", Ty::Basic), $argindex],
            Ty::Any,
            |ctx, a| crate::ops::functions::fdiff::fdiff(ctx, a, $raising),
        )
        .foreign_receiver(crate::kernel::foreign_receiver);
    };
}
pub(crate) use fn_fdiff;

/// SymPy's `ArgumentIndexError(e, argindex)`.
fn argument_index_error(e: &Expr, argindex: &str) -> NativeError {
    NativeError::Core(Error::InvalidArgument(format!(
        "{}{argindex} for Function {e}",
        bela_core::ARGUMENT_INDEX_ERROR
    )))
}

/// Which argument numbers a class's `fdiff` accepts.
#[derive(Clone, Copy)]
pub enum Indices {
    /// Every argument but these (and none past the last).
    Except(&'static [i64]),
    /// The method never looks at `argindex` (`catalan`, `elliptic_k`):
    /// always the derivative in the first argument.
    Ignored,
}

pub fn fdiff(ctx: &Ctx<'_>, a: &Args, indices: Indices) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let given = a.value(1);
    let c = ctx.core;
    // `exp(x)` is the power `E**x`, its own derivative.
    let exp =
        matches!(e.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(Special::E)));
    let count = if exp { 1 } else { e.args().len() as i64 };
    let func = match e.node() {
        Node::Func(f, _) => Some(*f),
        _ => None,
    };
    let number = ctx.index(&given, "argindex");
    match (func, &number) {
        // `zeta(s)` is `zeta(s, 1)`: SymPy differentiates only in its
        // second argument, `-s*zeta(s + 1, a)`.
        (Some(Func::Zeta), Ok(2)) if count == 1 => {
            let s = e.args()[0].clone();
            return Ok(Value::Expr(ctx.detached(|| {
                let next = c.func(Func::Zeta, &[c.add([s.clone(), c.integer(1)])?])?;
                c.neg(&c.mul([s, next])?)
            })?));
        }
        // `multigamma(x, p).fdiff(2)` is `multigamma(x, p)` times a sum of
        // digammas, the factor built anew (so evaluated) as SymPy's
        // `self.func(x, p)` is.
        (Some(Func::Multigamma), Ok(2)) if count == 2 => {
            return Ok(Value::Expr(ctx.detached(|| {
                let d = c.function_fdiff(&e, 1)?;
                let Node::Mul(factors) = d.node() else {
                    return Ok(d);
                };
                let value = c.func(Func::Multigamma, e.args())?;
                c.mul(factors.iter().map(|f| match *f == e {
                    true => value.clone(),
                    false => f.clone(),
                }))
            })?));
        }
        // Any other argument number is a parameter position `(set, i)`
        // to SymPy, which subscripts it.
        (Some(Func::Meijerg), Ok(i)) if *i != 3 => {
            return Err(NativeError::Core(Error::Type(
                "'int' object is not subscriptable".into(),
            )));
        }
        _ => {}
    }
    let index = match indices {
        Indices::Ignored => 1,
        Indices::Except(raising) => match number {
            Ok(i) if (1..=count).contains(&i) && !raising.contains(&i) => i,
            Ok(i) => return Err(argument_index_error(&e, &i.to_string())),
            Err(_) => return Err(argument_index_error(&e, &ctx.host.to_str(&given)?)),
        },
    };
    if exp {
        return Ok(Value::Expr(e));
    }
    let d = ctx.detached(|| c.function_fdiff(&e, (index - 1) as usize))?;
    // `SingularityFunction.fdiff` has no branch (so gives `None`) for an
    // exponent outside its rules, where the engine leaves a derivative.
    if func == Some(Func::SingularityFunction)
        && matches!(d.node(), Node::Compound(Compound::Derivative, _))
    {
        return Ok(Value::None);
    }
    Ok(Value::Expr(d))
}
