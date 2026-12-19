//! Tensor printer entrypoints. Arguments and settings are shared by adapters.
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static TORCH_CODE: Op = Op::function(
    "torch_code",
    "sympy.printing.pytorch.torch_code",
    &[
        pos("expr", Ty::Any),
        opt("requires_grad", Ty::Any, Lit::Bool(false)),
        opt("dtype", Ty::Any, Lit::Str("torch.float64")),
        varkw("settings"),
    ],
    Ty::Any,
    torch_code,
);
fn torch_code(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Unlike tensorflow_code, Torch forwards **settings to doprint, not
    // to the constructor. Only assign_to is accepted there.
    let mut assign_to = None;
    for (name, value) in &a.varkw {
        if name == "assign_to" {
            assign_to = Some(value);
        } else {
            return Err(Error::Type(format!(
                "CodePrinter.doprint() got an unexpected keyword argument '{name}'"
            ))
            .into());
        }
    }
    c.host.doprint(
        c.core,
        "sympy.printing.pytorch.TorchPrinter",
        &[
            ("requires_grad".into(), a.value(1)),
            ("dtype".into(), a.value(2)),
        ],
        &a.value(0),
        assign_to,
    )
}

pub static TENSORFLOW_CODE: Op = Op::function(
    "tensorflow_code",
    "sympy.printing.tensorflow.tensorflow_code",
    &[pos("expr", Ty::Any), varkw("settings")],
    Ty::Any,
    |c, a| {
        c.host.doprint(
            c.core,
            "sympy.printing.tensorflow.TensorflowPrinter",
            &a.varkw,
            &a.value(0),
            None,
        )
    },
);
crate::register_ops! { TORCH_CODE, TENSORFLOW_CODE }
