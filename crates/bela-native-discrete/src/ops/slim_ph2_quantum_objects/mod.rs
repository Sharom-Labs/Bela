//! Quantum constructor, method and view policy over registered class metadata.
use super::slim_ph2_quantum::argument;
use crate::object::{attr, base, iter};
use crate::op::{Lit, Ty, opt, pos, varargs, varkw};
use crate::ops::quantum::value;
use crate::{Ctx, Op, Result, Value};
use bela_core::opaque::OpaqueClass;
use bela_core::{Error, Expr};
use bela_physics::{
    prelude::*,
    quantum::{self as q, Opts, QArg, QRole},
};
fn class(c: &Ctx<'_>, value: &Value) -> Result<OpaqueClass> {
    if let Value::Class(name) | Value::Str(name) = value {
        if let Some(role) = QRole::from_name(name.rsplit('.').next().unwrap_or(name)) {
            if let Some(class) = q::registry::builtin(role) {
                return Ok(class);
            }
        }
    }
    c.host
        .quantum_class(value)?
        .ok_or_else(|| Error::Type("not a quantum class".into()).into())
}
fn label(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    if let Some(text) = c.string_value(value) {
        return Ok(c.core.symbol(&text));
    }
    if let Some(e) = c.host.try_convert(c.core, value)? {
        return Ok(c.core.import(&e)?);
    }
    if c.host.is_list_tuple(value)? {
        let cursor = iter::of(c, value)?;
        let mut labels = Vec::new();
        loop {
            let v = match &cursor {
                Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)()?,
                _ => c.host.next_object(&cursor)?,
            };
            let Some(v) = v else {
                break;
            };
            labels.push(label(c, &v)?);
        }
        return Ok(c.core.tuple(&labels)?);
    }
    c.sympify_expr(value)
}
fn opts(c: &Ctx<'_>, a: &crate::Args) -> Result<Opts> {
    a.varkw
        .iter()
        .map(|(k, v)| Ok((k.clone(), argument(c, v)?)))
        .collect()
}
fn is_none(c: &Ctx<'_>, v: &Value) -> bool {
    v.is_none() || c.host.same_object(v, &Value::None)
}
pub(super) fn result(c: &Ctx<'_>, arg: QArg) -> Result<Value> {
    match arg {
        QArg::Class(class) => {
            let native = if c.host.exports_containers() {
                Value::None
            } else {
                value(QArg::Class(class.clone()))?
            };
            c.host.expression_class_value(&class, native)
        }
        QArg::List(xs) => Ok(Value::Tuple(
            xs.into_iter()
                .map(|v| result(c, v))
                .collect::<Result<_>>()?,
        )),
        QArg::Set(xs) => Ok(Value::Set(
            xs.into_iter()
                .map(|v| result(c, v))
                .collect::<Result<_>>()?,
        )),
        arg => value(arg),
    }
}
pub static SEQUENCE: Op = Op::function(
    "_q_sympify_sequence",
    "sympy_bela._runtime._q_sympify_sequence",
    &[pos("seq", Ty::Any)],
    Ty::Any,
    |c, a| {
        let cursor = iter::of(c, &a.value(0))?;
        let mut values = Vec::new();
        loop {
            let v = match &cursor {
                Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)()?,
                _ => c.host.next_object(&cursor)?,
            };
            let Some(v) = v else {
                break;
            };
            values.push(Value::Expr(label(c, &v)?));
        }
        Ok(Value::List(values))
    },
)
.borrow_objects();
pub static NEW: Op = Op::function(
    "_q_new",
    "sympy_bela._runtime._q_new",
    &[pos("cls", Ty::Any), pos("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    |c, a| {
        let class = class(c, &a.value(0))?;
        let args = c.host.tuple_items(&a.value(1))?;
        let info = q::registry::class_info(&class);
        if info
            .as_ref()
            .is_some_and(|i| i.is(QRole::QubitState) && !i.defines("_eval_args"))
        {
            let args = args
                .iter()
                .map(|v| argument(c, v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(c.core.qubit_new(
                &class,
                &args,
                &opts(c, a)?,
            )?));
        }
        if info.as_ref().is_some_and(|i| i.is(QRole::CoupledSpinState)) {
            let args = args
                .iter()
                .map(|v| argument(c, v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(c.core.coupled_spin_state_new(&class, &args)?));
        }
        let role = info.map(|i| i.role());
        if matches!(role, Some(QRole::Commutator | QRole::AntiCommutator))
            && args.len() == 2
            && !(c.truthy(&args[0])? && c.truthy(&args[1])?)
        {
            return Ok(Value::Expr(c.core.zero()));
        }
        let args = args
            .iter()
            .map(|v| -> Result<Expr> {
                match role {
                    Some(QRole::TensorProduct) => {
                        let value = c.sympify(v)?;
                        if is_none(c, &value) {
                            c.host.raw_expression(c.core, &value)
                        } else {
                            c.convert(&value)
                        }
                    }
                    Some(
                        QRole::InnerProduct
                        | QRole::OuterProduct
                        | QRole::Commutator
                        | QRole::AntiCommutator
                        | QRole::ComplexSpace
                        | QRole::TensorPowerHilbertSpace
                        | QRole::Wigner3j
                        | QRole::CG
                        | QRole::Wigner6j
                        | QRole::Wigner9j
                        | QRole::Wigner3jFn
                        | QRole::WignerD,
                    ) => c.sympify_expr(v),
                    Some(
                        QRole::L2
                        | QRole::TensorProductHilbertSpace
                        | QRole::DirectSumHilbertSpace
                        | QRole::HilbertSpace
                        | QRole::FockSpace,
                    ) => {
                        if let Some(e) = c.host.try_convert(c.core, v)? {
                            Ok(c.core.import(&e)?)
                        } else {
                            Err(Error::Type(format!(
                                "Hilbert spaces can only be combined with other Hilbert spaces: {}",
                                c.host.repr(v).unwrap_or_default()
                            ))
                            .into())
                        }
                    }
                    _ => label(c, v),
                }
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(c.core.q_new(&class, args)?))
    },
)
.borrow_objects();
pub static RAW: Op = Op::function(
    "_q_raw",
    "sympy_bela._runtime._q_raw",
    &[pos("cls", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let class = class(c, &a.value(0))?;
        let args = c
            .host
            .tuple_items(&a.value(1))?
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(c.core.opaque(&class, &args)?))
    },
)
.borrow_objects();
pub static ATTR: Op = Op::function(
    "_q_attr",
    "sympy_bela._runtime._q_attr",
    &[pos("obj", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    |c, a| {
        let e = c.convert(&a.value(0))?;
        let name = c.string(&a.value(1), "name")?;
        Ok(match name.as_str() {
            "label" => Value::Tuple(c.core.q_label(&e)?.into_iter().map(Value::Expr).collect()),
            "hilbert_space" => Value::Expr(c.core.q_hilbert_space(&e)?),
            "dual" => Value::Expr(c.core.q_dual(&e)?),
            "dimension" => Value::Expr(c.core.hilbert_dimension(&e)?),
            "doit" => Value::Expr(c.core.doit(&e)?),
            "coupled_jn" | "coupled_n" => {
                let (n, jn) = q::spin::coupled::coupled_of(&e)?;
                if name == "coupled_jn" {
                    Value::List(jn.into_iter().map(Value::Expr).collect())
                } else {
                    Value::List(
                        n.into_iter()
                            .map(|(a, b)| {
                                Value::Tuple(vec![
                                    Value::List(a.into_iter().map(Value::int).collect()),
                                    Value::List(b.into_iter().map(Value::int).collect()),
                                ])
                            })
                            .collect(),
                    )
                }
            }
            _ => return Err(Error::Attribute(name).into()),
        })
    },
)
.borrow_objects();
pub static DUAL_CLASS: Op = Op::function(
    "_q_dual_class",
    "sympy_bela._runtime._q_dual_class",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, a| {
        let class = class(c, &a.value(0))?;
        let info = q::registry::class_info(&class)
            .ok_or_else(|| Error::Type("not a quantum class".into()))?;
        let dual = c.core.q_dual_class(&info)?;
        result(c, QArg::Class(dual))
    },
)
.borrow_objects();
pub static DEFAULT_ARGS: Op = Op::function(
    "_q_default_args",
    "sympy_bela._runtime._q_default_args",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, a| {
        let class = class(c, &a.value(0))?;
        let info = q::registry::class_info(&class)
            .ok_or_else(|| Error::Type("not a quantum class".into()))?;
        Ok(Value::List(
            c.core
                .q_default_args(&info)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ))
    },
)
.borrow_objects();
pub static METHOD: Op = Op::function(
    "_q_method",
    "sympy_bela._runtime._q_method",
    &[
        pos("obj", Ty::Any),
        pos("name", Ty::Str),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let obj = a.value(0);
        let e = c.convert(&obj)?;
        let name = c.string(&a.value(1), "name")?;
        let args = a
            .varargs
            .iter()
            .map(|v| argument(c, v))
            .collect::<Result<Vec<_>>>()?;
        match c.core.q_native_method(&e, &name, &args, &opts(c, a)?) {
            Some(value) => result(c, value?),
            None => {
                let cls = c.host.class_of(&obj)?;
                let cls_name = c.string(&attr::get(c, &cls, "__name__")?, "__name__")?;
                Err(
                    Error::Attribute(format!("'{cls_name}' object has no attribute '{name}'"))
                        .into(),
                )
            }
        }
    },
)
.borrow_objects();
pub static DISPATCH: Op = Op::function(
    "_q_dispatch",
    "sympy_bela._runtime._q_dispatch",
    &[
        pos("obj", Ty::Any),
        pos("basename", Ty::Str),
        pos("arg", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let e = c.convert(&a.value(0))?;
        let name = c.string(&a.value(1), "basename")?;
        let arg = argument(c, &a.value(2))?;
        result(c, c.core.q_dispatch(&e, &name, &arg, &opts(c, a)?)?)
    },
)
.borrow_objects();
pub static CALL: Op = Op::function(
    "_q_call",
    "sympy_bela._runtime._q_call",
    &[
        pos("name", Ty::Str),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "name")?;
        let arg = |i: usize| -> Result<Expr> {
            c.sympify_expr(
                a.varargs
                    .get(i)
                    .ok_or_else(|| Error::Index("tuple index out of range".into()))?,
            )
        };
        let opts = opts(c, a)?;
        let result = match name.as_str() {
            "dagger" | "dagger_raw" if a.varargs.first().is_some_and(|v| is_none(c, v)) => {
                let none = c.host.raw_expression(c.core, &a.varargs[0])?;
                c.core.func_unevaluated(bela_core::Func::Adjoint, &[none])
            }
            "dagger" => c.core.q_dagger(&arg(0)?),
            "dagger_raw" => c
                .core
                .func_unevaluated(bela_core::Func::Adjoint, &[arg(0)?]),
            "hilbert_mul" => c.core.hilbert_mul(&arg(0)?, &arg(1)?),
            "hilbert_add" => c.core.hilbert_add(&arg(0)?, &arg(1)?),
            "hilbert_pow" => c.core.hilbert_pow(&arg(0)?, &arg(1)?),
            "expand_tensorproduct" => c.core.tensor_product_expand(&arg(0)?),
            "expand_commutator" => c.core.commutator_expand(&arg(0)?),
            "represent" => c.core.represent(&arg(0)?, &opts),
            "matrix_tensor_product" => {
                let matrix_base = base::global_value(
                    c,
                    "sympy.matrices",
                    "MatrixBase",
                    Value::Class("MatrixBase".into()),
                )?;
                let matrices = a
                    .varargs
                    .iter()
                    .map(|v| {
                        if c.host.is_expression(v)? || c.host.instance_of(v, &matrix_base)? {
                            c.sympify_expr(v)
                        } else {
                            c.host.raw_expression(c.core, v)
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                c.core.matrix_tensor_product(&matrices)
            }
            "wigner_d_eval" => c.core.wigner_d_eval(&arg(0)?),
            "matrix_to_qubit" => c.core.matrix_to_qubit(&arg(0)?),
            "matrix_to_density" => c.core.matrix_to_density(&arg(0)?),
            "entropy" => c.core.density_entropy(&arg(0)?),
            "fidelity" => c.core.density_fidelity(&arg(0)?, &arg(1)?),
            "qsimplify_pauli_product" => c
                .core
                .qsimplify_pauli_product(&arg(0)?, &arg(1)?)
                .and_then(|r| r.ok_or_else(|| Error::NotImplemented(String::new()))),
            "sqrt2_inv" => c.core.sqrt2_inv(),
            _ => return Err(Error::Type(format!("unknown function {name}")).into()),
        }?;
        Ok(Value::Expr(result))
    },
)
.borrow_objects();
pub static REPRESENT: Op = Op::function(
    "_q_represent",
    "sympy_bela._runtime._q_represent",
    &[pos("expr", Ty::Any), varkw("kwargs")],
    Ty::Any,
    |c, a| {
        let expr = a.value(0);
        let is_matrix = match attr::get(c, &expr, "is_Matrix") {
            Ok(v) => c.truthy(&v).unwrap_or(false),
            Err(error) if crate::exception_class(&error) == Some("AttributeError") => false,
            Err(error) => return Err(error),
        };
        if !c.host.is_expression(&expr)? && !is_matrix {
            return Ok(Value::Tuple(vec![expr, Value::Bool(false)]));
        }
        let e = c.sympify_expr(&expr)?;
        let (r, immutable) = c.core.represent_tracked(&e, &opts(c, a)?)?;
        Ok(Value::Tuple(vec![Value::Expr(r), Value::Bool(immutable)]))
    },
)
.borrow_objects();
pub static WAVEFUNCTION: Op = Op::function(
    "_q_wavefunction_call",
    "sympy_bela._runtime._q_wavefunction_call",
    &[
        pos("wf", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let e = c.convert(&a.value(0))?;
        let cls = base::global_value(c, "sympy.core.expr", "Expr", Value::Class("Expr".into()))?;
        let args = a
            .varargs
            .iter()
            .map(|v| Ok((c.sympify_expr(v)?, c.host.instance_of(v, &cls)?)))
            .collect::<Result<Vec<_>>>()?;
        let opts = a
            .varkw
            .iter()
            .map(|(k, v)| Ok((k.clone(), c.sympify_expr(v)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(c.core.wavefunction_call(&e, &args, &opts)?))
    },
)
.borrow_objects();
pub static DAGGER_LOADED: Op = Op::function(
    "_q_dagger_loaded",
    "sympy_bela._runtime._q_dagger_loaded",
    &[opt("loaded", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    |c, a| {
        q::set_dagger_name(c.host.strict_bool(&a.value(0), "loaded")?);
        Ok(Value::None)
    },
)
.borrow_objects();
crate::register_ops! { SEQUENCE, NEW, RAW, ATTR, DUAL_CLASS, DEFAULT_ARGS, METHOD, DISPATCH, CALL, REPRESENT, WAVEFUNCTION, DAGGER_LOADED, }
