//! The complete mutable Qasm owner. Hosted instances retain their original
//! dictionary; native instances use the same ClassSpec/container graph.
use crate::object::{attr, base, class::ClassSpec, dict, iter, list, slot};
use crate::op::{Ty, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
use bela_physics::{
    prelude::*,
    quantum::{self as q, QRole},
};
const MODULE: &str = "sympy.physics.quantum.qasm";
fn seq(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    iter::items(c, v)
}
fn unpack(c: &Ctx<'_>, value: &Value, n: usize) -> Result<Vec<Value>> {
    let cursor = c.host.unpack_iterator(value)?;
    let mut values = Vec::new();
    for _ in 0..=n {
        let value = match &cursor {
            Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&cursor)?,
        };
        let Some(value) = value else {
            break;
        };
        values.push(value);
    }
    if values.len() != n {
        return Err(Error::InvalidArgument(if values.len() < n {
            format!(
                "not enough values to unpack (expected {n}, got {})",
                values.len()
            )
        } else {
            format!("too many values to unpack (expected {n})")
        })
        .into());
    }
    Ok(values)
}
fn qfn(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    c.host.call_operation(
        c,
        &super::slim_ph2_quantum::FUNCTION,
        std::iter::once(Value::str(name)).chain(args).collect(),
    )
}
// Source captures circuit.append before evaluating gate constructors. Native
// builtin lists support calls through the object model, not runtime getattr.
static NATIVE_APPEND: Op = Op::method(
    "_ph2_circuit_append",
    "sympy_bela._runtime._ph2_circuit_append",
    "list",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    |c, a| attr::call(c, &a.value(0), "append", vec![a.value(1)]),
);
fn append(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    let circuit = attr::get(c, owner, "circuit")?;
    if !c.host.exports_containers() && list::of(&circuit).is_some() {
        return Ok(crate::object::callable::bound(circuit, &NATIVE_APPEND));
    }
    attr::get(c, &circuit, "append")
}
fn provider(c: &Ctx<'_>, name: &str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Class(name.into()))
}
fn construct(c: &Ctx<'_>, ctor: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        return c.host.call_object(ctor, args);
    }
    let role = match name {
        "X" => QRole::XGate,
        "Z" => QRole::ZGate,
        "H" => QRole::HadamardGate,
        "S" => QRole::PhaseGate,
        "T" => QRole::TGate,
        "CNOT" => QRole::CNotGate,
        "SWAP" => QRole::SwapGate,
        "CGate" => QRole::CGate,
        "CGateS" => QRole::CGateS,
        "CPHASE" => {
            return c
                .host
                .call_operation(c, &crate::ops::quantum6::CPHASE, args);
        }
        _ => return c.host.call_object(ctor, args),
    };
    let cls = q::registry::builtin(role)
        .ok_or_else(|| Error::Type(format!("unknown quantum class {name}")))?;
    let args = args
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(c.core.q_new(&cls, args)?))
}
fn one(c: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let owner = a.value(0);
    let append = append(c, &owner)?;
    let ctor = provider(c, name)?; // source resolves X before calling self.index
    let index = attr::call(c, &owner, "index", vec![a.value(1)])?;
    let gate = construct(c, &ctor, name, vec![index])?;
    c.host.call_object(&append, vec![gate])?;
    Ok(Value::None)
}
fn two(c: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let owner = a.value(0);
    let append = append(c, &owner)?;
    let ctor = provider(c, name)?;
    let indices = attr::call(
        c,
        &owner,
        "indices",
        vec![Value::List(vec![a.value(1), a.value(2)])],
    )?;
    let gate = construct(c, &ctor, name, seq(c, &indices)?)?;
    c.host.call_object(&append, vec![gate])?;
    Ok(Value::None)
}
fn controlled(c: &Ctx<'_>, a: &Args, child: &str, toffoli: bool) -> Result<Value> {
    let owner = a.value(0);
    let args = (1..if toffoli { 4 } else { 3 })
        .map(|i| a.value(i))
        .collect();
    let indices = attr::call(c, &owner, "indices", vec![Value::List(args)])?;
    let expected = if toffoli { 3 } else { 2 };
    let indices = unpack(c, &indices, expected)?;
    let append = append(c, &owner)?;
    let parent = if toffoli { "CGateS" } else { "CGate" };
    let ctor = provider(c, parent)?;
    let child_ctor = provider(c, child)?;
    let gate = construct(c, &child_ctor, child, vec![indices[expected - 1].clone()])?;
    let controls = if toffoli {
        Value::Tuple(indices[..2].to_vec())
    } else {
        indices[0].clone()
    };
    let gate = construct(c, &ctor, parent, vec![controls, gate])?;
    c.host.call_object(&append, vec![gate])?;
    Ok(Value::None)
}
macro_rules! unary {
    ($id:ident,$method:literal,$gate:literal) => {
        pub static $id: Op = Op::method(
            concat!("Qasm.", $method),
            concat!("sympy.physics.quantum.qasm.Qasm.", $method),
            "Qasm",
            &[pos("self", Ty::Any), pos("arg", Ty::Any)],
            Ty::Any,
            |c, a| one(c, a, $gate),
        )
        .borrow_objects();
    };
}
macro_rules! binary {
    ($id:ident,$method:literal,$gate:literal) => {
        pub static $id: Op = Op::method(
            concat!("Qasm.", $method),
            concat!("sympy.physics.quantum.qasm.Qasm.", $method),
            "Qasm",
            &[pos("self", Ty::Any), pos("a1", Ty::Any), pos("a2", Ty::Any)],
            Ty::Any,
            |c, a| two(c, a, $gate),
        )
        .borrow_objects();
    };
}
unary! { X,"x","X" }
unary! { Z,"z","Z" }
unary! { H,"h","H" }
unary! { S,"s","S" }
unary! { T,"t","T" }
unary! { MEASURE,"measure","Mz" }
binary! { CNOT,"cnot","CNOT" }
binary! { SWAP,"swap","SWAP" }
binary! { CPHASE,"cphase","CPHASE" }
pub static CX: Op = Op::method(
    "Qasm.cx",
    "sympy.physics.quantum.qasm.Qasm.cx",
    "Qasm",
    &[pos("self", Ty::Any), pos("a1", Ty::Any), pos("a2", Ty::Any)],
    Ty::Any,
    |c, a| controlled(c, a, "X", false),
)
.borrow_objects();
pub static CZ: Op = Op::method(
    "Qasm.cz",
    "sympy.physics.quantum.qasm.Qasm.cz",
    "Qasm",
    &[pos("self", Ty::Any), pos("a1", Ty::Any), pos("a2", Ty::Any)],
    Ty::Any,
    |c, a| controlled(c, a, "Z", false),
)
.borrow_objects();
pub static TOFFOLI: Op = Op::method(
    "Qasm.toffoli",
    "sympy.physics.quantum.qasm.Qasm.toffoli",
    "Qasm",
    &[
        pos("self", Ty::Any),
        pos("a1", Ty::Any),
        pos("a2", Ty::Any),
        pos("a3", Ty::Any),
    ],
    Ty::Any,
    |c, a| controlled(c, a, "X", true),
)
.borrow_objects();
pub static INIT: Op = Op::method(
    "Qasm.__init__",
    "sympy.physics.quantum.qasm.Qasm.__init__",
    "Qasm",
    &[
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let owner = a.value(0);
        attr::set(
            c,
            &owner,
            "defs",
            Value::Shared(dict::new(dict::Flavor::Dict).object()),
        )?;
        attr::set(
            c,
            &owner,
            "circuit",
            Value::Shared(list::new(vec![]).object()),
        )?;
        attr::set(
            c,
            &owner,
            "labels",
            Value::Shared(list::new(vec![]).object()),
        )?;
        attr::set(
            c,
            &owner,
            "inits",
            Value::Shared(dict::new(dict::Flavor::Dict).object()),
        )?;
        attr::call(c, &owner, "add", a.varargs.clone())?;
        let kwargs = dict::new(dict::Flavor::Dict);
        for (key, value) in &a.varkw {
            dict::set_item(c, &kwargs, Value::str(key), value.clone())?;
        }
        attr::set(c, &owner, "kwargs", Value::Shared(kwargs.object()))?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static ADD: Op = Op::method(
    "Qasm.add",
    "sympy.physics.quantum.qasm.Qasm.add",
    "Qasm",
    &[pos("self", Ty::Any), varargs("lines", Ty::Any)],
    Ty::Any,
    |c, a| {
        let owner = a.value(0);
        let lines = Value::Tuple(a.varargs.clone());
        let nonblank = base::call_global(
            c,
            MODULE,
            "nonblank",
            vec![lines.clone()],
            vec![],
            |c, _| qfn(c, "qasm_nonblank", vec![lines]),
        )?;
        let cursor = iter::of(c, &nonblank)?;
        loop {
            let line = match &cursor {
                Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)()?,
                _ => c.host.next_object(&cursor)?,
            };
            let Some(line) = line else {
                break;
            };
            let split = base::call_global(
                c,
                MODULE,
                "fullsplit",
                vec![line.clone()],
                vec![],
                |c, _| qfn(c, "qasm_fullsplit", vec![line]),
            )?;
            let pair = unpack(c, &split, 2)?;
            let command = pair[0].clone();
            let rest = pair[1].clone();
            let defs = attr::get(c, &owner, "defs")?;
            if c.truthy(&attr::call(c, &defs, "get", vec![command.clone()])?)? {
                let defs = attr::get(c, &owner, "defs")?;
                let function = attr::call(c, &defs, "get", vec![command])?;
                let indices = attr::call(c, &owner, "indices", vec![rest])?;
                let single = slot::len(c, &indices)? == 1;
                let append = append(c, &owner)?;
                let args = if single {
                    vec![slot::get_item(c, &indices, &Value::int(0))?]
                } else {
                    let slice = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                        start: Value::None,
                        stop: Value::int(-1),
                        step: Value::None,
                        original: None,
                    }));
                    vec![
                        slot::get_item(c, &indices, &slice)?,
                        slot::get_item(c, &indices, &Value::int(-1))?,
                    ]
                };
                let gate = c.host.call_object(&function, args)?;
                c.host.call_object(&append, vec![gate])?;
            } else {
                let command = c.string(&command, "command")?;
                if attr::has(c, &owner, &command)? {
                    attr::call(c, &owner, &command, seq(c, &rest)?)?;
                } else {
                    c.host
                        .print_line(&format!("Function {command} not defined. Skipping"))?;
                }
            }
        }
        Ok(Value::None)
    },
)
.borrow_objects();
pub static QDEF: Op = Op::method(
    "Qasm.qdef",
    "sympy.physics.quantum.qasm.Qasm.qdef",
    "Qasm",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("ncontrols", Ty::Any),
        pos("symbol", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let controlled = base::global_value(
            c,
            "sympy.physics.quantum.circuitplot",
            "CreateCGate",
            Value::Class("CreateCGate".into()),
        )?;
        let single = base::global_value(
            c,
            "sympy.physics.quantum.circuitplot",
            "CreateOneQubitGate",
            Value::Class("CreateOneQubitGate".into()),
        )?;
        let n = if c.host.exports_containers() {
            let int = base::global_value(c, MODULE, "int", Value::Builtin("int"))?;
            c.host.call_object(&int, vec![a.value(2)])?
        } else {
            Value::Int(c.host.int(&a.value(2))?)
        };
        let name = a.value(1);
        let command = base::call_global(
            c,
            MODULE,
            "fixcommand",
            vec![name.clone()],
            vec![],
            |c, _| qfn(c, "qasm_fixcommand", vec![name]),
        )?;
        let symbol = a.value(3);
        let symbol = base::call_global(
            c,
            MODULE,
            "stripquotes",
            vec![symbol.clone()],
            vec![],
            |c, _| qfn(c, "qasm_stripquotes", vec![symbol]),
        )?;
        let value = c.host.call_object(
            if c.host.compare(">", &n, &Value::int(0))? {
                &controlled
            } else {
                &single
            },
            vec![symbol],
        )?;
        slot::set_item(c, &attr::get(c, &a.value(0), "defs")?, command, value)?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.quantum.qasm.Qasm",
    name: "Qasm",
    module: MODULE,
    properties: &[],
    methods: &[
        &INIT,
        &ADD,
        &X,
        &Z,
        &H,
        &S,
        &T,
        &MEASURE,
        &CNOT,
        &SWAP,
        &CPHASE,
        &CX,
        &CZ,
        &TOFFOLI,
        &QDEF,
        &super::qasm_circuit86::QASM_GET_CIRCUIT,
        &super::qasm_defbox77::QASM_DEFBOX,
        &super::qasm_index79::QASM_INDEX,
        &super::qasm_indices80::QASM_INDICES,
        &super::qasm_labels75::QASM_GET_LABELS,
        &super::qasm_nop74::QASM_NOP,
        &super::qasm_qubit78::QASM_QUBIT,
    ],
};
crate::register_classes! { CLASS, }
crate::register_ops! { INIT, ADD, X, Z, H, S, T, MEASURE, CNOT, SWAP, CPHASE, CX, CZ, TOFFOLI, QDEF, }
