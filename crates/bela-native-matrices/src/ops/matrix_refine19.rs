//! Matrix refinement's applyfunc composition and source-local closures.
//! Scaffolded with `just new-op --class` for both source owners.
use crate::object::{attr, base, callable, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};

const BASE_MODULE: &str = "sympy.matrices.matrixbase";
const COMMON_MODULE: &str = "sympy.matrices.common";

pub static MATRIXBASE_REFINE: Op = Op::method(
    "MatrixBase.refine",
    "sympy.matrices.matrixbase.MatrixBase.refine",
    "MatrixBase",
    &[
        pos("self", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        refine(
            c,
            a,
            BASE_MODULE,
            "MatrixBase.refine.<locals>.<lambda>",
            &BASE_ELEMENT,
        )
    },
)
.borrow_objects();
pub static MATRIXOPERATIONS_REFINE: Op = Op::method(
    "MatrixOperations.refine",
    "sympy.matrices.common.MatrixOperations.refine",
    "MatrixOperations",
    &[
        pos("self", Ty::Any),
        opt("assumptions", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        refine(
            c,
            a,
            COMMON_MODULE,
            "MatrixOperations.refine.<locals>.<lambda>",
            &COMMON_ELEMENT,
        )
    },
)
.borrow_objects();

/// Pass the source closure to the receiver's actual applyfunc, not a snapshot.
fn refine(
    c: &Ctx<'_>,
    a: &Args,
    module: &'static str,
    qualname: &'static str,
    op: &'static Op,
) -> Result<Value> {
    let callback = callable::function(callable::Function {
        op,
        captures: Value::Tuple(vec![a.value(1)]),
        capture_names: &["assumptions"],
        defaults: vec![],
        name: "<lambda>",
        qualname,
        module,
    });
    attr::call(c, &a.value(0), "applyfunc", vec![callback])
}

/// Source-local lambda: resolve refine when called, with assumptions retained.
fn element(c: &Ctx<'_>, a: &Args, module: &'static str) -> Result<Value> {
    let assumptions = slot::get_item(c, &a.value(0), &Value::int(0))?;
    base::call_global(
        c,
        module,
        "refine",
        vec![a.value(1), assumptions],
        vec![],
        |c, args| {
            let op = &bela_native_matrix_support::parallel::refs::REFINE;
            op.run(c, &crate::bind::<String>(op, args, vec![])?)
        },
    )
}

pub static BASE_ELEMENT: Op = Op::function(
    "_matrixbase_refine19_element",
    "sympy.matrices.matrixbase.MatrixBase.refine.<locals>.<lambda>",
    &[pos("captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| element(c, a, BASE_MODULE),
)
.borrow_objects();
pub static COMMON_ELEMENT: Op = Op::function(
    "_matrixoperations_refine19_element",
    "sympy.matrices.common.MatrixOperations.refine.<locals>.<lambda>",
    &[pos("captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| element(c, a, COMMON_MODULE),
)
.borrow_objects();

crate::register_ops! { MATRIXBASE_REFINE, MATRIXOPERATIONS_REFINE, BASE_ELEMENT, COMMON_ELEMENT, }
