//! Shared symbolic quantum shapes over the existing quantum kernels.
use super::quantum::{argument, value};
use crate::op::{Lit, kwonly, opt, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use std::sync::Arc;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_physics::prelude::*;
use bela_physics::quantum as q;
use bela_physics::quantum::Opts;
use bela_physics::quantum::QArg;
use bela_physics::quantum::QRole;

fn options(c: &Ctx<'_>, a: &Args) -> Result<Opts> {
    a.varkw
        .iter()
        .map(|(k, v)| Ok((k.clone(), argument(c, v)?)))
        .collect()
}
fn unary(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.sympify_expr(&a.value(0))?;
    let r = match a.op.name {
        "cg_simp" => c.core.cg_simp(&e),
        "qsimplify_pauli" => c.core.qsimplify_pauli(&e),
        "gate_sort" => c.core.gate_sort(&e),
        "gate_simp" => c.core.gate_simp(&e),
        "_postprocess_state_mul" => c.core.q_postprocess_mul(&e),
        "_postprocess_state_pow" => {
            c.core.q_postprocess_pow(&e)?;
            return Ok(Value::None);
        }
        _ => unreachable!(),
    }?;
    Ok(Value::Expr(r))
}
fn ordering(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let form = a.op.name == "normal_ordered_form";
    let offset = usize::from(form);
    let o = q::operatorordering::Ordering {
        independent: form && c.truthy(&a.value(1))?,
        recursive_limit: c.index(&a.value(1 + offset), "recursive_limit")?,
        aborted: std::cell::Cell::new(0),
    };
    let depth = c.index(&a.value(2 + offset), "_recursive_depth")?;
    let e = c.sympify_expr(&a.value(0))?;
    let r = if form {
        c.core.normal_ordered_form_at(&e, &o, depth)?
    } else {
        c.core.normal_order_at(&e, &o, depth)?
    };
    for _ in 0..o.aborted.get() {
        c.host.warning(
            "builtins",
            "UserWarning",
            "Too many recursions, aborting",
            1,
        )?;
    }
    Ok(Value::Expr(r))
}
fn symbolic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let opts = options(c, a)?;
    let e = || c.sympify_expr(&a.value(0));
    Ok(match a.op.name {
        "superposition_basis" => Value::Expr(
            c.core
                .superposition_basis(c.index(&a.value(0), "nqubits")?)?,
        ),
        "grover_iteration" => Value::Expr(
            c.core
                .grover_iteration(&e()?, &c.sympify_expr(&a.value(1))?)?,
        ),
        "operators_to_state" => value(c.core.operators_to_state_full(&argument(c, &a.value(0))?)?)?,
        "state_to_operators" => value(c.core.state_to_operators(&argument(c, &a.value(0))?)?)?,
        "rep_innerproduct" => Value::Expr(c.core.rep_innerproduct(&e()?, &opts)?),
        "rep_expectation" => Value::Expr(c.core.rep_expectation(&e()?, &opts)?),
        "integrate_result" => Value::Expr(c.core.integrate_result(
            &e()?,
            c.sympify_expr(&a.value(1))?,
            &opts,
        )?),
        "get_basis" => {
            let mut opts = vec![
                ("basis".into(), argument(c, &a.value(1))?),
                ("replace_none".into(), argument(c, &a.value(2))?),
            ];
            opts.extend(options(c, a)?);
            value(c.core.get_basis(&e()?, &opts)?.unwrap_or(QArg::None))?
        }
        "enumerate_states" => {
            let raw = &a.varargs;
            if !matches!(raw.len(), 2 | 3) {
                return Err(Error::NotImplemented("Wrong number of arguments!".into()).into());
            }
            let state = c.sympify_expr(&raw[0])?;
            if !q::registry::is(&state, QRole::StateBase) {
                return Err(Error::Type("First argument is not a state!".into()).into());
            }
            let values = if raw.len() == 3 {
                c.core.enumerate_states(
                    &state,
                    Some(c.index(&raw[1], "start_index")?),
                    &[],
                    c.index(&raw[2], "num_states")?.max(0) as usize,
                )?
            } else {
                let indices = crate::context::readers::list(c, &raw[1])?
                    .iter()
                    .map(|v| c.index(v, "index"))
                    .collect::<Result<Vec<_>>>()?;
                c.core
                    .enumerate_states(&state, None, &indices, indices.len())?
            };
            Value::List(values.into_iter().map(Value::Expr).collect())
        }
        "CPHASE" => {
            let control = c.sympify_expr(&a.value(0))?;
            let target = c
                .core
                .q_role_new(QRole::ZGate, vec![c.sympify_expr(&a.value(1))?])?;
            Value::Expr(
                c.core
                    .q_role_new(QRole::CGateS, vec![c.core.tuple(&[control])?, target])?,
            )
        }
        _ => unreachable!(),
    })
}
fn method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.op.name.rsplit('.').next().unwrap();
    let mut e = c.sympify_expr(&a.value(0))?;
    if a.op.receiver == Some("RkGate") && name == "get_target_matrix" {
        let format = a.value(1);
        if !c.host.eq(&format, &Value::str("sympy"))? {
            return Err(Error::NotImplemented(format!(
                "Invalid format for the R_k gate: {}",
                c.host.repr(&format)?
            ))
            .into());
        }
        let k = c.sympify_expr(&c.host.get_attr(&a.value(0), "k")?)?;
        if let bela_core::Node::Opaque(class, _) = e.node() {
            e = c.core.opaque(class, &[e.args()[0].clone(), k])?;
        }
    }
    let opts = options(c, a)?;
    let result = match (a.op.receiver, name) {
        (Some("Operator"), "inverse") => return Ok(Value::Expr(c.core.q_inverse(&e)?)),
        (Some("Tr"), "doit") => return Ok(Value::Expr(c.core.tr_doit(&e)?)),
        (Some("WignerD"), "doit") => return Ok(Value::Expr(c.core.wigner_d_eval(&e)?)),
        (Some("InnerProduct"), "doit") => {
            return Ok(Value::Expr(c.core.inner_product_doit_hints(&e, &opts)?));
        }
        _ => {
            let args = (1..a.op.params.len())
                .filter(|&i| {
                    !matches!(
                        a.op.params[i].kind,
                        crate::op::Kind::VarArgs | crate::op::Kind::VarKwargs
                    )
                })
                .map(|i| {
                    if a.op.receiver == Some("RkGate") && name == "get_target_matrix" {
                        Ok(QArg::Str("sympy".into()))
                    } else {
                        argument(c, &a.value(i))
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            c.core
                .q_native_method(&e, name, &args, &opts)
                .ok_or_else(|| Error::Attribute(format!("no quantum method {name}")))??
        }
    };
    if name == "get_target_matrix" {
        let e = result
            .expr()
            .ok_or_else(|| Error::Type("matrix expected".into()))?;
        return Ok(matrix_owner::values::from_arc(Arc::new((
            bela_vector::coordsys::matrix_of(e),
            matrix_owner::MatrixClass::MutableDense,
        ))));
    }
    // Spin's module constant is live (it is not a hard-coded engine value).
    if matches!(a.op.receiver, Some("J2Op" | "JzOp")) && name == "matrix_element" {
        let canonical = c.core.opaque(
            &q::registry::builtin(QRole::HBar).expect("HBar registered"),
            &[],
        )?;
        let actual = c.host.module_value(
            "sympy.physics.quantum.spin",
            "hbar",
            Value::Expr(canonical.clone()),
        )?;
        let actual = c.sympify_expr(&actual)?;
        let e = result.expr().expect("spin element expression");
        return Ok(Value::Expr(c.core.subs(e, &canonical, &actual)?));
    }
    value(result)
}
fn rotation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut args = (1..a.op.params.len())
        .map(|i| a.value(i))
        .collect::<Vec<_>>();
    if a.op.name == "Rotation.d" {
        args.insert(3, Value::int(0));
        args.push(Value::int(0));
    }
    let actual = c
        .host
        .module_operation("sympy.physics.quantum.spin", "WignerD")?;
    let canonical = q::registry::builtin(QRole::WignerD).expect("WignerD registered");
    if !c.host.is_builtin(&actual, "WignerD")
        && c.host.quantum_class(&actual)?.as_ref() != Some(&canonical)
    {
        return c.call_value(&actual, args);
    }
    let args = args
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(c.core.q_role_new(QRole::WignerD, args)?))
}

fn space_item(c: &Ctx<'_>, v: &Value, i: usize) -> Result<Value> {
    c.host.sequence_item(v, i).map_err(|error| {
        if matches!(&error, crate::NativeError::Core(Error::Index(_))) {
            let kind = match v {
                Value::List(_) => "list",
                Value::Tuple(_) | Value::Expr(_) => "tuple",
                Value::Str(_) => "string",
                _ => return error,
            };
            Error::Index(format!("{kind} index out of range")).into()
        } else {
            error
        }
    })
}
fn space_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.op.receiver.expect("Hilbert space class");
    let role = QRole::from_name(owner).expect("Hilbert space role");
    if role == QRole::ComplexSpace {
        let dimension = a.value(1);
        if !matches!(dimension, Value::Expr(_))
            && !c.host.is_expression(&dimension)?
            && !c.host.is_explicit_matrix(&dimension)
        {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'atoms'",
                c.host.type_name(&dimension)
            ))
            .into());
        }
        c.core.q_role_new(role, vec![c.sympify_expr(&dimension)?])?;
        return Ok(Value::None);
    }
    if role == QRole::TensorPowerHilbertSpace {
        let base = space_item(c, &a.value(1), 0)?;
        let exp = c.sympify_expr(&space_item(c, &a.value(1), 1)?)?;
        // eval validates only the exponent; it returns the base as given.
        c.core.q_role_new(role, vec![c.core.one(), exp.clone()])?;
        return Ok(if exp.is_zero() {
            Value::Expr(c.core.one())
        } else if exp.is_one() {
            base
        } else {
            Value::Tuple(vec![base, Value::Expr(exp)])
        });
    }
    let raw = crate::context::readers::list(c, &a.value(1))?;
    if role == QRole::TensorProductHilbertSpace && raw.is_empty() {
        return Err(Error::Attribute("'NoneType' object has no attribute 'base'".into()).into());
    }
    let args = raw
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let result = c.core.q_role_new(role, args.clone())?;
    let nested = args.iter().any(|e| q::registry::is(e, role));
    if role == QRole::TensorProductHilbertSpace
        && args.len() == 1
        && !q::registry::is(&args[0], QRole::TensorPowerHilbertSpace)
        && !nested
    {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'base'",
            c.host.type_name(&raw[0])
        ))
        .into());
    }
    Ok(
        if nested || (role == QRole::TensorProductHilbertSpace && !q::registry::is(&result, role)) {
            Value::Expr(result)
        } else {
            Value::None
        },
    )
}

macro_rules! functions { ($($id:ident,$name:literal,$home:literal,[$($p:expr),*],$kernel:ident;)*) => {$(
 pub static $id:Op=Op::function($name,$home,&[$($p),*],Ty::Any,$kernel);
)*}; }
macro_rules! methods { ($($id:ident,$name:literal,$home:literal,$owner:literal,[$($p:expr),*],$kernel:ident,$cm:ident;)*) => {$(
 pub static $id:Op=Op::method($name,$home,$owner,&[$($p),*],Ty::Any,$kernel).$cm();
)*}; }

functions! {
CG_SIMP,"cg_simp","sympy.physics.quantum.cg.cg_simp",[pos("e",Ty::Any)],unary;
QSIMPLIFY_PAULI,"qsimplify_pauli","sympy.physics.quantum.pauli.qsimplify_pauli",[pos("e",Ty::Any)],unary;
GATE_SORT,"gate_sort","sympy.physics.quantum.gate.gate_sort",[pos("circuit",Ty::Any)],unary;
GATE_SIMP,"gate_simp","sympy.physics.quantum.gate.gate_simp",[pos("circuit",Ty::Any)],unary;
SUPERPOSITION_BASIS,"superposition_basis","sympy.physics.quantum.grover.superposition_basis",[pos("nqubits",Ty::Any)],symbolic;
GROVER_ITERATION,"grover_iteration","sympy.physics.quantum.grover.grover_iteration",[pos("qstate",Ty::Any),pos("oracle",Ty::Any)],symbolic;
NORMAL_ORDER,"normal_order","sympy.physics.quantum.operatorordering.normal_order",[pos("expr",Ty::Any),opt("recursive_limit",Ty::Any,Lit::Int(10)),opt("_recursive_depth",Ty::Any,Lit::Int(0))],ordering;
NORMAL_ORDERED_FORM,"normal_ordered_form","sympy.physics.quantum.operatorordering.normal_ordered_form",[pos("expr",Ty::Any),opt("independent",Ty::Any,Lit::Bool(false)),opt("recursive_limit",Ty::Any,Lit::Int(10)),opt("_recursive_depth",Ty::Any,Lit::Int(0))],ordering;
OPERATORS_TO_STATE,"operators_to_state","sympy.physics.quantum.operatorset.operators_to_state",[pos("operators",Ty::Any),varkw("options")],symbolic;
STATE_TO_OPERATORS,"state_to_operators","sympy.physics.quantum.operatorset.state_to_operators",[pos("state",Ty::Any),varkw("options")],symbolic;
REP_INNERPRODUCT,"rep_innerproduct","sympy.physics.quantum.represent.rep_innerproduct",[pos("expr",Ty::Any),varkw("options")],symbolic;
REP_EXPECTATION,"rep_expectation","sympy.physics.quantum.represent.rep_expectation",[pos("expr",Ty::Any),varkw("options")],symbolic;
INTEGRATE_RESULT,"integrate_result","sympy.physics.quantum.represent.integrate_result",[pos("orig_expr",Ty::Any),pos("result",Ty::Any),varkw("options")],symbolic;
GET_BASIS,"get_basis","sympy.physics.quantum.represent.get_basis",[pos("expr",Ty::Any),kwonly("basis",Ty::Any,Lit::None),kwonly("replace_none",Ty::Any,Lit::Bool(true)),varkw("options")],symbolic;
ENUMERATE_STATES,"enumerate_states","sympy.physics.quantum.represent.enumerate_states",[varargs("args",Ty::Any),varkw("options")],symbolic;
CPHASE,"CPHASE","sympy.physics.quantum.gate.CPHASE",[pos("a",Ty::Any),pos("b",Ty::Any)],symbolic;
_POSTPROCESS_STATE_MUL,"_postprocess_state_mul","sympy.physics.quantum.transforms._postprocess_state_mul",[pos("expr",Ty::Any)],unary;
_POSTPROCESS_STATE_POW,"_postprocess_state_pow","sympy.physics.quantum.transforms._postprocess_state_pow",[pos("expr",Ty::Any)],unary;
}
methods! {
COMPLEX_EVAL,"ComplexSpace.eval","sympy.physics.quantum.hilbert.ComplexSpace.eval","ComplexSpace",[pos("cls",Ty::Any),pos("dimension",Ty::Any)],space_eval,classmethod;
DIRECT_SUM_EVAL,"DirectSumHilbertSpace.eval","sympy.physics.quantum.hilbert.DirectSumHilbertSpace.eval","DirectSumHilbertSpace",[pos("cls",Ty::Any),pos("args",Ty::Any)],space_eval,classmethod;
TENSOR_SPACE_EVAL,"TensorProductHilbertSpace.eval","sympy.physics.quantum.hilbert.TensorProductHilbertSpace.eval","TensorProductHilbertSpace",[pos("cls",Ty::Any),pos("args",Ty::Any)],space_eval,classmethod;
TENSOR_POWER_EVAL,"TensorPowerHilbertSpace.eval","sympy.physics.quantum.hilbert.TensorPowerHilbertSpace.eval","TensorPowerHilbertSpace",[pos("cls",Ty::Any),pos("args",Ty::Any)],space_eval,classmethod;
DENSITY_APPLY_OP,"Density.apply_op","sympy.physics.quantum.density.Density.apply_op","Density",[pos("self",Ty::Any),pos("op",Ty::Any)],method,borrow_objects;
DENSITY_DOIT,"Density.doit","sympy.physics.quantum.density.Density.doit","Density",[pos("self",Ty::Any),varkw("hints")],method,borrow_objects;
DENSITY_STATES,"Density.states","sympy.physics.quantum.density.Density.states","Density",[pos("self",Ty::Any)],method,borrow_objects;
DENSITY_PROBS,"Density.probs","sympy.physics.quantum.density.Density.probs","Density",[pos("self",Ty::Any)],method,borrow_objects;
WAVEFUNCTION_NORMALIZE,"Wavefunction.normalize","sympy.physics.quantum.state.Wavefunction.normalize","Wavefunction",[pos("self",Ty::Any)],method,borrow_objects;
WAVEFUNCTION_PROB,"Wavefunction.prob","sympy.physics.quantum.state.Wavefunction.prob","Wavefunction",[pos("self",Ty::Any)],method,borrow_objects;
TR_DOIT,"Tr.doit","sympy.physics.quantum.trace.Tr.doit","Tr",[pos("self",Ty::Any),varkw("hints")],method,borrow_objects;
TR_PERMUTE,"Tr.permute","sympy.physics.quantum.trace.Tr.permute","Tr",[pos("self",Ty::Any),pos("pos",Ty::Any)],method,borrow_objects;
WIGNERD_DOIT,"WignerD.doit","sympy.physics.quantum.spin.WignerD.doit","WignerD",[pos("self",Ty::Any),varkw("hints")],method,borrow_objects;
INNERPRODUCT_DOIT,"InnerProduct.doit","sympy.physics.quantum.innerproduct.InnerProduct.doit","InnerProduct",[pos("self",Ty::Any),varkw("hints")],method,borrow_objects;
OPERATOR_INVERSE,"Operator.inverse","sympy.physics.quantum.operator.Operator.inverse","Operator",[pos("self",Ty::Any)],method,borrow_objects;
QFT_DECOMPOSE,"QFT.decompose","sympy.physics.quantum.qft.QFT.decompose","QFT",[pos("self",Ty::Any)],method,borrow_objects;
IQFT_DECOMPOSE,"IQFT.decompose","sympy.physics.quantum.qft.IQFT.decompose","IQFT",[pos("self",Ty::Any)],method,borrow_objects;
CGATE_DECOMPOSE,"CGate.decompose","sympy.physics.quantum.gate.CGate.decompose","CGate",[pos("self",Ty::Any),varkw("options")],method,borrow_objects;
SWAPGATE_DECOMPOSE,"SwapGate.decompose","sympy.physics.quantum.gate.SwapGate.decompose","SwapGate",[pos("self",Ty::Any),varkw("options")],method,borrow_objects;
RKGATE_GET_TARGET_MATRIX,"RkGate.get_target_matrix","sympy.physics.quantum.qft.RkGate.get_target_matrix","RkGate",[pos("self",Ty::Any),opt("format",Ty::Any,Lit::Str("sympy"))],method,borrow_objects;
J2OP_MATRIX_ELEMENT,"J2Op.matrix_element","sympy.physics.quantum.spin.J2Op.matrix_element","J2Op",[pos("self",Ty::Any),pos("j",Ty::Any),pos("m",Ty::Any),pos("jp",Ty::Any),pos("mp",Ty::Any)],method,borrow_objects;
JZOP_MATRIX_ELEMENT,"JzOp.matrix_element","sympy.physics.quantum.spin.JzOp.matrix_element","JzOp",[pos("self",Ty::Any),pos("j",Ty::Any),pos("m",Ty::Any),pos("jp",Ty::Any),pos("mp",Ty::Any)],method,borrow_objects;
ROTATION_D,"Rotation.D","sympy.physics.quantum.spin.Rotation.D","Rotation",[pos("cls",Ty::Any),pos("j",Ty::Any),pos("m",Ty::Any),pos("mp",Ty::Any),pos("alpha",Ty::Any),pos("beta",Ty::Any),pos("gamma",Ty::Any)],rotation,classmethod;
ROTATION_SMALL_D,"Rotation.d","sympy.physics.quantum.spin.Rotation.d","Rotation",[pos("cls",Ty::Any),pos("j",Ty::Any),pos("m",Ty::Any),pos("mp",Ty::Any),pos("beta",Ty::Any)],rotation,classmethod;
}
