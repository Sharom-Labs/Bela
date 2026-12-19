//! Internal descriptors for the legacy C control conventions. Unlike the
//! public Python methods, these take already-built expression nodes rather
//! than dispatching through a runtime class or reading mutable attributes.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_physics::control::{ControlClass as Class, Properness, TfmOp, has_state};
use bela_physics::prelude::*;

macro_rules! entry {
    ($name:ident, $op:literal, [$($arg:literal),*], $body:expr) => {
        pub static $name: Op = Op::function(concat!("_c_control_", $op),
            concat!("sympy_bela._internal.c_control.", $op), &[$(pos($arg, Ty::Any)),*], Ty::Any, $body);
    };
}

fn output(e: bela_core::Result<Expr>) -> Result<Value> {
    Ok(Value::Expr(e?))
}

fn exprs(c: &Ctx<'_>, a: &Args, index: usize) -> Result<Vec<Expr>> {
    let Value::Tuple(values) = a.value(index) else {
        return Err(Error::Type("expected a tuple of expressions".into()).into());
    };
    values.iter().map(|v| c.basic(v)).collect()
}

entry!(TF_NEW, "tf_new", ["num", "den", "var"], |c, a| output(
    c.core
        .control_tf(a.basic(c, 0)?, a.basic(c, 1)?, a.basic(c, 2)?)
));
entry!(TF_RATIONAL, "tf_rational", ["expression", "var"], |c, a| {
    output(
        c.core
            .control_tf_from_rational(&a.basic(c, 0)?, &a.basic(c, 1)?),
    )
});
entry!(
    TF_COEFFICIENTS,
    "tf_coefficients",
    ["nums", "dens", "var"],
    |c, a| output(c.core.control_tf_from_coeff_lists(
        &exprs(c, a, 0)?,
        &exprs(c, a, 1)?,
        &a.basic(c, 2)?
    ))
);
entry!(
    TF_ZPK,
    "tf_zpk",
    ["zeros", "poles", "gain", "var"],
    |c, a| output(c.core.control_tf_from_zpk(
        &exprs(c, a, 0)?,
        &exprs(c, a, 1)?,
        &a.basic(c, 2)?,
        &a.basic(c, 3)?
    ))
);
entry!(TF_POW, "tf_pow", ["system", "exponent"], |c, a| output(
    c.core.control_tf_pow(&a.basic(c, 0)?, &a.basic(c, 1)?)
));
entry!(NEG, "neg", ["system"], |c, a| output(
    c.core.control_neg(&a.basic(c, 0)?)
));
entry!(TF_EVALF, "tf_evalf", ["system", "prec"], |c, a| {
    Ok(c.core
        .control_tf_evalf(&a.basic(c, 0)?, a.int(c, 1)?)?
        .map_or(Value::None, Value::Expr))
});
entry!(
    TF_PROPERNESS,
    "tf_properness",
    ["system", "kind"],
    |c, a| {
        let properness = match a.int(c, 1)? {
            0 => Properness::Proper,
            1 => Properness::StrictlyProper,
            2 => Properness::Biproper,
            k => return Err(Error::InvalidArgument(format!("unknown properness kind {k}")).into()),
        };
        Ok(Value::Bool(
            c.core.control_tf_properness(&a.basic(c, 0)?, properness)?,
        ))
    }
);

macro_rules! connection {
    ($name:ident, $label:literal, $class:ident) => {
        entry!($name, $label, ["systems"], |c, a| output(
            c.core.control_new(Class::$class, exprs(c, a, 0)?)
        ));
    };
}
connection!(SERIES, "series", Series);
connection!(PARALLEL, "parallel", Parallel);
connection!(MIMO_SERIES, "mimo_series", MIMOSeries);
connection!(MIMO_PARALLEL, "mimo_parallel", MIMOParallel);

macro_rules! feedback {
    ($name:ident, $label:literal, $class:ident) => {
        entry!($name, $label, ["sys1", "sys2", "sign"], |c, a| output(
            c.core.control_new(
                Class::$class,
                vec![a.basic(c, 0)?, a.basic(c, 1)?, c.core.integer(a.int(c, 2)?)]
            )
        ));
    };
}
feedback!(FEEDBACK, "feedback", Feedback);
feedback!(MIMO_FEEDBACK, "mimo_feedback", MIMOFeedback);

entry!(DOIT, "doit", ["system", "cancel", "expand"], |c, a| {
    let sys = a.basic(c, 0)?;
    let kind = Class::of_expr(&sys);
    let cancel = c.truthy(&a.value(1))?;
    let expand = c.truthy(&a.value(2))?;
    output(
        if has_state(&sys) || matches!(kind, Some(Class::MIMOSeries | Class::MIMOParallel)) {
            c.core.control_doit(&sys)
        } else if kind == Some(Class::MIMOFeedback) {
            c.core.control_mimo_feedback_eval(&sys, cancel, expand)
        } else {
            c.core.control_siso_doit(&sys, cancel, expand)
        },
    )
});

entry!(
    TFM_FROM_MATRIX,
    "tfm_from_matrix",
    ["matrix", "variable"],
    |c, a| output(
        c.core
            .control_tfm_from_rational(&a.basic(c, 0)?, &a.basic(c, 1)?)
    )
);
entry!(TFM_MATRIX, "tfm_matrix", ["system"], |c, a| output(
    c.core.control_matrix_of(&a.basic(c, 0)?)
));
entry!(TFM_OP, "tfm_op", ["system", "operation"], |c, a| {
    let op = match a.int(c, 1)? {
        0 => TfmOp::Neg,
        1 => TfmOp::Transpose,
        2 => TfmOp::Simplify,
        3 => TfmOp::Expand,
        k => {
            return Err(
                Error::InvalidArgument(format!("unknown TransferFunctionMatrix op {k}")).into(),
            );
        }
    };
    output(c.core.control_tfm_op(&a.basic(c, 0)?, op))
});
entry!(
    TFM_EVAL_FREQUENCY,
    "tfm_eval_frequency",
    ["system", "other"],
    |c, a| output(
        c.core
            .control_tfm_eval_frequency(&a.basic(c, 0)?, &a.basic(c, 1)?)
    )
);
entry!(
    MIMO_SENSITIVITY,
    "mimo_sensitivity",
    ["feedback"],
    |c, a| {
        let m = c.core.control_mimo_sensitivity(&a.basic(c, 0)?)?;
        Ok(Value::Expr(bela_core::matrix_node::from_matrix(
            c.core, &m,
        )))
    }
);

entry!(SS_NEW, "ss_new", ["A", "B", "C", "D"], |c, a| output(
    c.core.control_new(
        Class::StateSpace,
        (0..4).map(|i| a.basic(c, i)).collect::<Result<Vec<_>>>()?
    )
));
entry!(SS_MATRIX, "ss_matrix", ["system", "which"], |c, a| {
    let ms = c.core.control_ss_matrices(&a.basic(c, 0)?)?;
    let i = a.int(c, 1)?;
    Ok(ms.get(i as usize).map_or(Value::None, |m| {
        Value::Expr(bela_core::matrix_node::from_matrix(c.core, m))
    }))
});
entry!(SS_NEG, "ss_neg", ["system"], |c, a| output(
    c.core.control_ss_neg(&a.basic(c, 0)?)
));
macro_rules! ss_binary {
    ($name:ident, $label:literal, $method:ident) => {
        entry!($name, $label, ["left", "right"], |c, a| output(
            c.core.$method(&a.basic(c, 0)?, &a.basic(c, 1)?)
        ));
    };
}
ss_binary!(SS_ADD, "ss_add", control_ss_add);
ss_binary!(SS_MUL, "ss_mul", control_ss_mul);
ss_binary!(SS_APPEND, "ss_append", control_ss_append);
entry!(
    SS_FEEDBACK,
    "ss_feedback",
    ["sys1", "sys2", "sign"],
    |c, a| output(c.core.control_state_feedback(&[
        a.basic(c, 0)?,
        a.basic(c, 1)?,
        c.core.integer(a.int(c, 2)?)
    ]))
);
entry!(
    SS_KALMAN_MATRIX,
    "ss_kalman_matrix",
    ["system", "observable"],
    |c, a| output(
        c.core
            .control_ss_kalman_matrix(&a.basic(c, 0)?, c.truthy(&a.value(1))?)
    )
);
entry!(
    SS_SUBSPACE,
    "ss_subspace",
    ["system", "observable"],
    |c, a| {
        let basis = c
            .core
            .control_ss_subspace(&a.basic(c, 0)?, c.truthy(&a.value(1))?)?;
        output(c.core.tuple(&basis))
    }
);
entry!(
    SS_IS_KALMAN,
    "ss_is_kalman",
    ["system", "observable"],
    |c, a| Ok(Value::Bool(
        c.core
            .control_ss_is_kalman(&a.basic(c, 0)?, c.truthy(&a.value(1))?)?
    ))
);
