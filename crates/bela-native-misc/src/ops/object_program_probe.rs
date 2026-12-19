//! Private executable-object-program transport probe.
use crate::Op;
use crate::object::program::{Expr, Program, Statement};
use crate::op::{Ty, pos};

static CALL: Program = Program {
    native_body: None,
    runtime_owner: None,
    parameters: 1,
    locals: 0,
    body: &[Statement::Return(Expr::Call(&Expr::Argument(0), &[]))],
};
pub static CALL0: Op = Op::function(
    "_obj_program_call0",
    "sympy_bela._runtime.obj_program_call0",
    &[pos("function", Ty::Callable)],
    Ty::Any,
    |c, a| CALL.run(c, &[a.value(0)]),
)
.with_object_program(&CALL)
.borrow_objects();
crate::register_ops! { CALL0 }
