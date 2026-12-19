//! Native `maximum(*values)` and `minimum(*values)`, symbolic extrema that
//! stay unevaluated where the order is undecided (SymPy's `Max` and `Min`;
//! Python's `max` and `min` need a decided order).
use bela_core::{Error, Func};

use crate::op::{Ty, varargs};
use crate::{Op, Value};

macro_rules! extremum {
    ($name:ident, $f:ident, $text:literal, $doc:literal) => {
        pub static $name: Op = Op::function(
            concat!("native.", $text),
            concat!("sympy_bela.ext.native.", $text),
            &[varargs("values", Ty::Basic)],
            Ty::Basic,
            |c, a| {
                let values = a.varargs_exprs(c)?;
                if values.is_empty() {
                    return Err(
                        Error::Type(concat!($text, "() needs at least one value").into()).into(),
                    );
                }
                Ok(Value::Expr(c.core.func(Func::$f, &values)?))
            },
        )
        .native_construction()
        .source_documentation(Some($doc));
    };
}

extremum!(
    MAXIMUM,
    Max,
    "maximum",
    "The largest of the values, unevaluated where their order is undecided."
);
extremum!(
    MINIMUM,
    Min,
    "minimum",
    "The smallest of the values, unevaluated where their order is undecided."
);

crate::register_ops! { MAXIMUM, MINIMUM }
