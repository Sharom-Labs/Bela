//! Native `sinc(x, normalized=...)` and the classical functions
//! `haversine`, `inverse_haversine`, `versine` and `gudermannian`. The
//! classical ones are defined functions (`bela_core::defined_function`):
//! kept by name, and unfolded by every operation that needs their meaning.
use std::sync::OnceLock;

use bela_core::function::FunctionHead;
use bela_core::traverse::{has_float, has_where};
use bela_core::{Context, Expr, Func, Node, Result as CoreResult};

use crate::op::{Ty, kwonly_required, pos};
use crate::{Op, Value};

pub static SINC: Op = Op::function(
    "native.sinc",
    "sympy_bela.ext.native.sinc",
    &[pos("x", Ty::Basic), kwonly_required("normalized", Ty::Any)],
    Ty::Basic,
    |c, a| {
        let x = a.expr(c, 0)?;
        let Value::Bool(normalized) = a.value(1) else {
            return Err(bela_core::Error::Type(
                "sinc(): normalized must be True (sin(pi*x)/(pi*x)) or False (sin(x)/x)".into(),
            )
            .into());
        };
        let x = if normalized {
            c.core.mul([c.core.pi(), x])?
        } else {
            x
        };
        Ok(Value::Expr(c.core.func(Func::Sinc, &[x])?))
    },
)
.native_construction()
.missing_argument_hint(
    "pass normalized=False for sin(x)/x (SymPy) or normalized=True for sin(pi*x)/(pi*x) (NumPy)",
)
.source_documentation(Some(
    "The cardinal sine, 1 at x = 0. normalized=False gives sin(x)/x, normalized=True \
     gives sin(pi*x)/(pi*x); the keyword is required because conventions differ.",
));

fn half(c: &Context, x: &Expr) -> CoreResult<Expr> {
    c.mul([c.half(), x.clone()])
}

fn sin_half_squared(c: &Context, x: &Expr) -> CoreResult<Expr> {
    c.pow(&c.func(Func::Sin, &[half(c, x)?])?, &c.integer(2))
}

use bela_core::defined_function::UNCOMMON_TRIG;

/// How much heavier one application weighs than the ordinary count in
/// simplification's size measure (the unfamiliarity cost).
const UNFAMILIARITY: u32 = 2;

/// The defined functions of the `"uncommon_trig"` family. The definitions
/// are the numerically stable forms (versine as `2*sin(x/2)**2`, not
/// `1 - cos(x)`), which numerics and code generation inherit by unfolding.
const DEFINITIONS: [(&str, fn(&Context, &[Expr]) -> CoreResult<Expr>); 4] = [
    ("haversine", |c, a| sin_half_squared(c, &a[0])),
    ("versine", |c, a| {
        c.mul([c.integer(2), sin_half_squared(c, &a[0])?])
    }),
    ("inverse_haversine", |c, a| {
        c.mul([c.integer(2), c.func(Func::Asin, &[c.sqrt(&a[0])?])?])
    }),
    ("gudermannian", |c, a| {
        c.mul([
            c.integer(2),
            c.func(Func::Atan, &[c.func(Func::Tanh, &[half(c, &a[0])?])?])?,
        ])
    }),
];

/// The engine head of the uncommon trigonometric function `name`.
pub fn uncommon_trig_head(name: &str) -> &'static FunctionHead {
    static HEADS: OnceLock<Vec<FunctionHead>> = OnceLock::new();
    let heads = HEADS.get_or_init(|| {
        DEFINITIONS
            .iter()
            .map(|&(name, build)| {
                FunctionHead::defined(name, 1, build, Some(UNCOMMON_TRIG), UNFAMILIARITY)
                    .expect("a one-argument defined function")
            })
            .collect()
    });
    let i = DEFINITIONS
        .iter()
        .position(|(n, _)| *n == name)
        .expect("an uncommon trigonometric function");
    &heads[i]
}

/// The value of the uncommon trigonometric function `name` at a constant
/// exact `x` when its definition evaluates there to a closed form free of
/// trigonometric functions (`inverse_haversine(1)` is pi,
/// `haversine(pi)` is 1); `None` keeps the function by name.
fn exact_value(c: &Context, name: &str, x: &Expr) -> CoreResult<Option<Expr>> {
    // Floats stay folded, as defined functions keep them (numerics unfold).
    if !x.is_constant() || has_float(x) {
        return Ok(None);
    }
    let Some((_, build)) = DEFINITIONS.iter().find(|(n, _)| *n == name) else {
        return Ok(None);
    };
    let value = build(c, std::slice::from_ref(x))?;
    let trigonometric = has_where(&value, |node| {
        matches!(
            node.node(),
            Node::Func(
                Func::Sin | Func::Cos | Func::Asin | Func::Atan | Func::Tanh,
                _
            )
        )
    });
    Ok((!trigonometric).then_some(value))
}

macro_rules! classical {
    ($($name:ident, $text:literal, $doc:literal;)*) => {$(
        pub static $name: Op = Op::function(
            concat!("native.", $text),
            concat!("sympy_bela.ext.native.", $text),
            &[pos("x", Ty::Basic)],
            Ty::Basic,
            |c, a| {
                let x = a.expr(c, 0)?;
                if let Some(value) = exact_value(c.core, $text, &x)? {
                    return Ok(Value::Expr(value));
                }
                Ok(Value::Expr(c.core.apply(uncommon_trig_head($text), &[x])?))
            },
        )
        .native_construction()
        .source_documentation(Some($doc));
    )*};
}

classical! {
    HAVERSINE, "haversine", "The haversine, sin(x/2)**2 = (1 - cos(x))/2.";
    INVERSE_HAVERSINE, "inverse_haversine", "The inverse haversine, 2*arcsin(sqrt(x)).";
    VERSINE, "versine", "The versine, 1 - cos(x).";
    GUDERMANNIAN, "gudermannian", "The Gudermannian function, 2*arctan(tanh(x/2)), which equals arctan(sinh(x)) for real x.";
}

crate::register_ops! { SINC, HAVERSINE, INVERSE_HAVERSINE, VERSINE, GUDERMANNIAN }
