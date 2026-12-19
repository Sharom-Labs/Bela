//! Mutable numbered CNF state, using the source's live encoding hooks.

use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, base, dict, generator, iter, list, set, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Host, Result, Value, raw_ops};

pub const HOME: &str = "sympy.assumptions.cnf";

pub static ENCODEDCNF_DUNDER_INIT: Op = Op::method(
    "EncodedCNF.__init__",
    "sympy.assumptions.cnf.EncodedCNF.__init__",
    "EncodedCNF",
    &[
        pos("self", Ty::Any),
        opt("data", Ty::Any, Lit::None),
        opt("encoding", Ty::Any, Lit::None),
    ],
    Ty::Any,
    init,
)
.borrow_objects();
pub static ENCODEDCNF_FROM_CNF: Op = Op::method(
    "EncodedCNF.from_cnf",
    "sympy.assumptions.cnf.EncodedCNF.from_cnf",
    "EncodedCNF",
    &[pos("self", Ty::Any), pos("cnf", Ty::Any)],
    Ty::Any,
    from_cnf,
)
.borrow_objects();
pub static ENCODEDCNF_ENCODE_ARG: Op = Op::method(
    "EncodedCNF.encode_arg",
    "sympy.assumptions.cnf.EncodedCNF.encode_arg",
    "EncodedCNF",
    &[pos("self", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    encode_arg,
)
.borrow_objects();
pub static ENCODEDCNF_ENCODE: Op = Op::method(
    "EncodedCNF.encode",
    "sympy.assumptions.cnf.EncodedCNF.encode",
    "EncodedCNF",
    &[pos("self", Ty::Any), pos("clause", Ty::Any)],
    Ty::Any,
    encode,
)
.borrow_objects();
pub static ENCODEDCNF_ADD_FROM_CNF: Op = Op::method(
    "EncodedCNF.add_from_cnf",
    "sympy.assumptions.cnf.EncodedCNF.add_from_cnf",
    "EncodedCNF",
    &[pos("self", Ty::Any), pos("cnf", Ty::Any)],
    Ty::Any,
    add_from_cnf,
)
.borrow_objects();
pub static ENCODEDCNF_ADD_PROP: Op = Op::method(
    "EncodedCNF.add_prop",
    "sympy.assumptions.cnf.EncodedCNF.add_prop",
    "EncodedCNF",
    &[pos("self", Ty::Any), pos("prop", Ty::Any)],
    Ty::Any,
    add_prop,
)
.borrow_objects();
pub static ENCODEDCNF_COPY: Op = Op::method(
    "EncodedCNF.copy",
    "sympy.assumptions.cnf.EncodedCNF.copy",
    "EncodedCNF",
    &[pos("self", Ty::Any)],
    Ty::Any,
    copy,
)
.borrow_objects();

pub static ENCODED: ClassSpec = ClassSpec {
    key: "sympy.assumptions.cnf.EncodedCNF",
    name: "EncodedCNF",
    module: HOME,
    properties: &[Property {
        name: "symbols",
        get: symbols,
        set: None,
    }],
    methods: &[
        &ENCODEDCNF_DUNDER_INIT,
        &ENCODEDCNF_FROM_CNF,
        &ENCODEDCNF_ENCODE_ARG,
        &ENCODEDCNF_ENCODE,
        &ENCODEDCNF_ADD_FROM_CNF,
        &ENCODEDCNF_ADD_PROP,
        &ENCODEDCNF_COPY,
    ],
};
fn symbols(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    attr::get(c, this, "_symbols")
}

pub fn sequence(values: Vec<Value>) -> Value {
    Value::Shared(list::new(values).object())
}
pub fn builtin(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, HOME, name, Value::Builtin(name))
}
pub fn invoke(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    if let Value::Builtin(name) = function {
        match *name {
            "list" => return Ok(sequence(iter::items(c, &args[0])?)),
            "set" => {
                return Ok(Value::Shared(
                    set::from_iterable(c, set::Flavor::Set, &args[0])?.object(),
                ));
            }
            "dict" => {
                let entries = if let Some(mapping) = dict::of(&args[0]) {
                    dict::items(c, &mapping)?
                } else if let Value::Dict(entries) = &args[0] {
                    entries.clone()
                } else {
                    iter::items(c, &args[0])?
                        .iter()
                        .enumerate()
                        .map(|(index, pair)| {
                            let values = iter::items(c, pair)?;
                            if values.len() != 2 {
                                return Err(bela_core::Error::InvalidArgument(format!(
                                    "dictionary update sequence element #{index} has length {}; 2 is required", values.len()
                                )).into());
                            }
                            Ok((values[0].clone(), values[1].clone()))
                        })
                        .collect::<Result<Vec<_>>>()?
                };
                let result = dict::new(dict::Flavor::Dict);
                for (key, value) in entries {
                    dict::set_item(c, &result, key, value)?;
                }
                return Ok(Value::Shared(result.object()));
            }
            "range" => {
                let (start, stop) = (
                    c.host.index_integer(&args[0])?.to_big(),
                    c.host.index_integer(&args[1])?.to_big(),
                );
                let mut values = Vec::new();
                let mut i = start;
                while i < stop {
                    values.push(Value::Int(i.clone().into()));
                    i += 1;
                }
                return Ok(sequence(values));
            }
            "zip" => {
                let left = iter::of(c, &args[0])?;
                let right = iter::of(c, &args[1])?;
                return Ok(generator::builtin(
                    "zip",
                    Box::new(move || {
                        let Some(left) = crate::NativeHost.next_object(&left)? else {
                            return Ok(None);
                        };
                        let Some(right) = crate::NativeHost.next_object(&right)? else {
                            return Ok(None);
                        };
                        Ok(Some(Value::Tuple(vec![left, right])))
                    }),
                ));
            }
            _ => {}
        }
    }
    base::construct(c, function, args, vec![])
}
pub fn empty_dict() -> Value {
    Value::Shared(dict::new(dict::Flavor::Dict).object())
}
pub fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let (mut data, mut encoding) = (
        crate::object::copy::adopt_snapshot(c, a.value(1))?,
        crate::object::copy::adopt_snapshot(c, a.value(2))?,
    );
    if !c.truthy(&data)? && !c.truthy(&encoding)? {
        data = sequence(vec![]);
        encoding = empty_dict();
    }
    attr::set(c, &this, "data", data)?;
    attr::set(c, &this, "encoding", encoding.clone())?;
    let list = builtin(c, "list")?;
    let keys = attr::call(c, &encoding, "keys", vec![])?;
    let symbols = invoke(c, &list, vec![keys])?;
    attr::set(c, &this, "_symbols", symbols)?;
    Ok(Value::None)
}
pub fn encoded_clauses(c: &Ctx<'_>, this: &Value, cnf: &Value) -> Result<Value> {
    let iterator = iter::of(c, &attr::get(c, cnf, "clauses")?)?;
    let mut result = Vec::new();
    while let Some(clause) = c.host.next_object(&iterator)? {
        result.push(attr::call(c, this, "encode", vec![clause])?);
    }
    Ok(sequence(result))
}
pub fn from_cnf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cnf = a.value(1);
    let list = builtin(c, "list")?;
    let predicates = attr::call(c, &cnf, "all_predicates", vec![])?;
    attr::set(c, &this, "_symbols", invoke(c, &list, vec![predicates])?)?;
    let n = slot::len(c, &attr::get(c, &this, "_symbols")?)?;
    let dictionary = builtin(c, "dict")?;
    let zip = builtin(c, "zip")?;
    let symbols = attr::get(c, &this, "_symbols")?;
    let range = builtin(c, "range")?;
    let upper = Value::Int((num_bigint::BigInt::from(n) + num_bigint::BigInt::from(1)).into());
    let numbers = invoke(c, &range, vec![Value::int(1), upper])?;
    let pairs = invoke(c, &zip, vec![symbols, numbers])?;
    attr::set(c, &this, "encoding", invoke(c, &dictionary, vec![pairs])?)?;
    attr::set(c, &this, "data", encoded_clauses(c, &this, &cnf)?)?;
    Ok(Value::None)
}
pub fn encode_arg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let arg = a.value(1);
    let literal = attr::get(c, &arg, "lit")?;
    let encoding = attr::get(c, &this, "encoding")?;
    let mut value = attr::call(c, &encoding, "get", vec![literal.clone(), Value::None])?;
    if value.is_none() || c.host.same_object(&value, &Value::None) {
        let n = slot::len(c, &attr::get(c, &this, "_symbols")?)?;
        attr::call(
            c,
            &attr::get(c, &this, "_symbols")?,
            "append",
            vec![literal.clone()],
        )?;
        value = Value::Int((num_bigint::BigInt::from(n) + num_bigint::BigInt::from(1)).into());
        slot::set_item(c, &attr::get(c, &this, "encoding")?, literal, value.clone())?;
    }
    if c.truthy(&attr::get(c, &arg, "is_Not")?)? {
        return raw_ops::negate(c, &value);
    }
    Ok(value)
}
pub fn encode(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let result = set::new(c, set::Flavor::Set)?;
    let iterator = iter::of(c, &a.value(1))?;
    while let Some(literal) = c.host.next_object(&iterator)? {
        let value = attr::get(c, &literal, "lit")?;
        let singleton = base::global_value(c, HOME, "S", Value::Builtin("_encoded_cnf_S"))?;
        let false_value = if matches!(singleton, Value::Builtin("_encoded_cnf_S")) {
            Value::Expr(c.sympify_expr(&Value::Bool(false))?)
        } else {
            attr::get(c, &singleton, "false")?
        };
        let encoded = if c.truthy(&c.host.rich_compare("==", &value, &false_value)?)? {
            Value::int(0)
        } else {
            attr::call(c, &a.value(0), "encode_arg", vec![literal])?
        };
        set::add(c, &result, encoded)?;
    }
    Ok(Value::Shared(result.object()))
}
pub fn add_from_cnf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let clauses = encoded_clauses(c, &this, &a.value(1))?;
    let data = attr::get(c, &this, "data")?;
    let updated = if c.host.exports_containers() {
        if let Some(value) = c.host.inplace_operator("+", &data, &clauses)? {
            value
        } else {
            raw_ops::binary(c, Arith::Add, &data, &clauses)?
        }
    } else if let Value::List(values) = &data {
        let mut values = values.clone();
        values.extend(iter::items(c, &clauses)?);
        sequence(values)
    } else if list::of(&data).is_some() {
        attr::call(c, &data, "extend", vec![clauses])?;
        data
    } else if let Some(value) = slot::inplace(c, "+", &data, &clauses)? {
        value
    } else {
        raw_ops::binary(c, Arith::Add, &data, &clauses)?
    };
    attr::set(c, &this, "data", updated)?;
    Ok(Value::None)
}
pub fn add_prop(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = base::global_value(
        c,
        HOME,
        "CNF",
        Value::ClassIdentity(super::cnf_object::CNF.identity()),
    )?;
    let cnf = attr::call(c, &constructor, "from_prop", vec![a.value(1)])?;
    attr::call(c, &a.value(0), "add_from_cnf", vec![cnf])?;
    Ok(Value::None)
}
pub fn copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let iterator = iter::of(c, &attr::get(c, &this, "data")?)?;
    let mut data = Vec::new();
    while let Some(clause) = c.host.next_object(&iterator)? {
        let constructor = builtin(c, "set")?;
        data.push(invoke(c, &constructor, vec![clause])?);
    }
    let constructor = base::global_value(
        c,
        HOME,
        "EncodedCNF",
        Value::ClassIdentity(ENCODED.identity()),
    )?;
    let dictionary = builtin(c, "dict")?;
    let encoding = attr::get(c, &this, "encoding")?;
    let encoding = invoke(c, &dictionary, vec![encoding])?;
    base::construct(c, &constructor, vec![sequence(data), encoding], vec![])
}

crate::register_classes! { ENCODED, }
crate::register_ops! { ENCODEDCNF_DUNDER_INIT, ENCODEDCNF_FROM_CNF, ENCODEDCNF_ENCODE_ARG, ENCODEDCNF_ENCODE, ENCODEDCNF_ADD_FROM_CNF, ENCODEDCNF_ADD_PROP, ENCODEDCNF_COPY, }
