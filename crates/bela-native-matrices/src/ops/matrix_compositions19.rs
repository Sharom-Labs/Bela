//! Matrix single-return forwarding compositions, scaffolded with new-op --class.
use crate::object::{attr, defaults};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};

pub static MATRIXBASE_BERKOWITZ_CHARPOLY: Op = Op::method(
    "MatrixBase.berkowitz_charpoly",
    "sympy.matrices.matrixbase.MatrixBase.berkowitz_charpoly",
    "MatrixBase",
    &[
        pos("self", Ty::Any),
        opt(
            "x",
            Ty::Any,
            Lit::Captured("sympy.matrices._aliases", "_lambda"),
        ),
        opt(
            "simplify",
            Ty::Any,
            Lit::Captured("sympy.matrices.utilities", "_simplify"),
        ),
    ],
    Ty::Any,
    matrixbase_berkowitz_charpoly,
)
.borrow_objects();

fn matrixbase_berkowitz_charpoly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = if !c.host.exports_containers() && a.given(1).is_none() {
        // A standalone native process owns its own captured Dummy. Do not
        // depend on the runtime default store having been populated by Python.
        const MODULE: &str = "sympy_bela.native.matrix_compositions19";
        if !defaults::is_captured(MODULE, "_LAMBDA") {
            defaults::capture(
                MODULE,
                "_LAMBDA",
                Value::Expr(c.core.dummy(Some("lambda"), &[], None)?),
            );
        }
        defaults::captured(MODULE, "_LAMBDA")
    } else {
        a.value(1)
    };
    // Source ignores simplify, including explicitly supplied noncallables.
    attr::call_kw(c, &a.value(0), "charpoly", vec![], vec![("x".into(), x)])
}

crate::register_ops! { MATRIXBASE_BERKOWITZ_CHARPOLY, }
