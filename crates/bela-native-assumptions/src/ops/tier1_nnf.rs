//! Portable low-level NNF objects and the existing core NNF algorithm.
use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, base, compare, iter, list, slot};
use crate::op::{Lit, Ty, opt, pos, varargs};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use bela_assumptions::prelude::CnfContext as _;
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
use bela_logic::cnf::Nnf;
use bela_logic::prelude::CnfContext as _;

crate::register_classes! { AND, OR, }

pub static AND: ClassSpec = ClassSpec {
    key: "sympy.assumptions.cnf.AND",
    name: "AND",
    module: "sympy.assumptions.cnf",
    properties: &[Property {
        name: "args",
        get: sorted_args,
        set: None,
    }],
    methods: &[
        &AND_DUNDER_INIT,
        &AND_DUNDER_INVERT,
        &AND_RCALL,
        &AND_DUNDER_HASH,
        &AND_DUNDER_EQ,
        &AND_DUNDER_STR,
        &AND_DUNDER_REPR,
    ],
};
pub static OR: ClassSpec = ClassSpec {
    key: "sympy.assumptions.cnf.OR",
    name: "OR",
    module: "sympy.assumptions.cnf",
    properties: &[Property {
        name: "args",
        get: sorted_args,
        set: None,
    }],
    methods: &[
        &OR_DUNDER_INIT,
        &OR_DUNDER_INVERT,
        &OR_RCALL,
        &OR_DUNDER_HASH,
        &OR_DUNDER_EQ,
        &OR_DUNDER_STR,
        &OR_DUNDER_REPR,
    ],
};

/// The stable, string-keyed sorting of the public args property.
fn sorted_args(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let mut args = iter::items(c, &attr::get(c, this, "_args")?)?
        .into_iter()
        .map(|v| Ok((c.host.to_str(&v)?, v)))
        .collect::<Result<Vec<_>>>()?;
    args.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Value::Shared(
        list::new(args.into_iter().map(|(_, v)| v).collect()).object(),
    ))
}

/// Use the live module class with Python, the declared native class otherwise.
fn construct(c: &Ctx<'_>, spec: &'static ClassSpec, args: Vec<Value>) -> Result<Value> {
    base::call_global(c, spec.module, spec.name, args, vec![], |c, args| {
        base::construct(c, &Value::ClassIdentity(spec.identity()), args, vec![])
    })
}

/// Root-owned NNF structure, not nested tagged transport tuples.
fn materialize(c: &Ctx<'_>, nnf: Nnf) -> Result<Value> {
    match nnf {
        Nnf::Lit(e, negated) => construct(
            c,
            &super::literal_object::LITERAL,
            vec![Value::Expr(e), Value::Bool(negated)],
        ),
        Nnf::And(args) => {
            let args = args
                .into_iter()
                .map(|n| materialize(c, n))
                .collect::<Result<Vec<_>>>()?;
            construct(c, &AND, args)
        }
        Nnf::Or(args) => {
            let args = args
                .into_iter()
                .map(|n| materialize(c, n))
                .collect::<Result<Vec<_>>>()?;
            construct(c, &OR, args)
        }
    }
}

/// `__init__(self, *args)`
pub static AND_DUNDER_INIT: Op = Op::method(
    "AND.__init__",
    "sympy.assumptions.cnf.AND.__init__",
    "AND",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    and_dunder_init,
);

fn and_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::set(c, &a.value(0), "_args", Value::Tuple(a.varargs.clone()))?;
    Ok(Value::None)
}

/// `__invert__(self)`
pub static AND_DUNDER_INVERT: Op = Op::method(
    "AND.__invert__",
    "sympy.assumptions.cnf.AND.__invert__",
    "AND",
    &[pos("self", Ty::Any)],
    Ty::Any,
    and_dunder_invert,
);

fn and_dunder_invert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = iter::items(c, &attr::get(c, &a.value(0), "_args")?)?
        .iter()
        .map(|v| super::literal_object::invert_value(c, v))
        .collect::<Result<Vec<_>>>()?;
    construct(
        c,
        if a.op.name.starts_with("OR.") {
            &AND
        } else {
            &OR
        },
        args,
    )
}

/// `rcall(self, expr)`
pub static AND_RCALL: Op = Op::method(
    "AND.rcall",
    "sympy.assumptions.cnf.AND.rcall",
    "AND",
    &[pos("self", Ty::Any), pos("expr", Ty::Expr)],
    Ty::Any,
    and_rcall,
);

fn and_rcall(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let args = iter::items(c, &attr::get(c, &this, "_args")?)?
        .iter()
        .map(|v| attr::call(c, v, "rcall", vec![a.value(1)]))
        .collect::<Result<Vec<_>>>()?;
    base::construct(c, &base::type_of(c, &this)?, args, vec![])
}

/// `__hash__(self)`
pub static AND_DUNDER_HASH: Op = Op::method(
    "AND.__hash__",
    "sympy.assumptions.cnf.AND.__hash__",
    "AND",
    &[pos("self", Ty::Any)],
    Ty::Any,
    and_dunder_hash,
);

fn and_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let name = match base::type_of(c, &this)? {
        Value::ClassIdentity(class) => Value::str(&class.info()?.name),
        class => c.host.borrow_attr(&class, "__name__")?,
    };
    let mut values = vec![name];
    values.extend(iter::items(c, &sorted_args(c, &this)?)?);
    let tuple = Value::Tuple(values);
    let hash = if c.host.exports_containers() {
        c.host.hash_value(&tuple)?
    } else {
        crate::object::key::hash(&tuple)?
    };
    Ok(Value::int(hash))
}

/// `__eq__(self, other)`
pub static AND_DUNDER_EQ: Op = Op::method(
    "AND.__eq__",
    "sympy.assumptions.cnf.AND.__eq__",
    "AND",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    and_dunder_eq,
);

fn and_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    compare::rich_equal(
        c,
        &sorted_args(c, &a.value(0))?,
        &attr::get(c, &a.value(1), "args")?,
    )
}

/// `__str__(self)`
pub static AND_DUNDER_STR: Op = Op::method(
    "AND.__str__",
    "sympy.assumptions.cnf.AND.__str__",
    "AND",
    &[pos("self", Ty::Any)],
    Ty::Any,
    and_dunder_str,
);

fn and_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = iter::items(c, &sorted_args(c, &a.value(0))?)?
        .iter()
        .map(|v| c.host.to_str(v))
        .collect::<Result<Vec<_>>>()?;
    let sep = if a.op.name.starts_with("OR.") {
        " | "
    } else {
        " & "
    };
    Ok(Value::str(&format!("({})", args.join(sep))))
}

/// `__repr__(self)`
pub static AND_DUNDER_REPR: Op = Op::method(
    "AND.__repr__",
    "sympy.assumptions.cnf.AND.__repr__",
    "AND",
    &[pos("self", Ty::Any)],
    Ty::Any,
    and_dunder_repr,
);

fn and_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    and_dunder_str(c, a)
}

crate::register_ops! {
    AND_DUNDER_INIT,
    AND_DUNDER_INVERT,
    AND_RCALL,
    AND_DUNDER_HASH,
    AND_DUNDER_EQ,
    AND_DUNDER_STR,
    AND_DUNDER_REPR,
    OR_DUNDER_INIT,
    OR_RCALL,
    OR_DUNDER_INVERT,
    OR_DUNDER_HASH,
    OR_DUNDER_EQ,
    OR_DUNDER_STR,
    OR_DUNDER_REPR,
    TO_NNF,
}

/// `__init__(self, *args)`
pub static OR_DUNDER_INIT: Op = Op::method(
    "OR.__init__",
    "sympy.assumptions.cnf.OR.__init__",
    "OR",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    or_dunder_init,
);

fn or_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    and_dunder_init(c, a)
}

/// `rcall(self, expr)`
pub static OR_RCALL: Op = Op::method(
    "OR.rcall",
    "sympy.assumptions.cnf.OR.rcall",
    "OR",
    &[pos("self", Ty::Any), pos("expr", Ty::Expr)],
    Ty::Any,
    or_rcall,
);

fn or_rcall(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    and_rcall(c, a)
}

/// `__invert__(self)`
pub static OR_DUNDER_INVERT: Op = Op::method(
    "OR.__invert__",
    "sympy.assumptions.cnf.OR.__invert__",
    "OR",
    &[pos("self", Ty::Any)],
    Ty::Any,
    or_dunder_invert,
);

fn or_dunder_invert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    and_dunder_invert(c, a)
}

/// `__hash__(self)`
pub static OR_DUNDER_HASH: Op = Op::method(
    "OR.__hash__",
    "sympy.assumptions.cnf.OR.__hash__",
    "OR",
    &[pos("self", Ty::Any)],
    Ty::Any,
    or_dunder_hash,
);

fn or_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    and_dunder_hash(c, a)
}

/// `__eq__(self, other)`
pub static OR_DUNDER_EQ: Op = Op::method(
    "OR.__eq__",
    "sympy.assumptions.cnf.OR.__eq__",
    "OR",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    or_dunder_eq,
);

fn or_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    and_dunder_eq(c, a)
}

/// `__str__(self)`
pub static OR_DUNDER_STR: Op = Op::method(
    "OR.__str__",
    "sympy.assumptions.cnf.OR.__str__",
    "OR",
    &[pos("self", Ty::Any)],
    Ty::Any,
    or_dunder_str,
);

fn or_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    and_dunder_str(c, a)
}

/// `__repr__(self)`
pub static OR_DUNDER_REPR: Op = Op::method(
    "OR.__repr__",
    "sympy.assumptions.cnf.OR.__repr__",
    "OR",
    &[pos("self", Ty::Any)],
    Ty::Any,
    or_dunder_repr,
);

fn or_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    and_dunder_repr(c, a)
}

/// `to_NNF(expr, composite_map=None)`
pub static TO_NNF: Op = Op::function(
    "to_NNF",
    "sympy.assumptions.cnf.to_NNF",
    &[
        pos("expr", Ty::Expr),
        opt("composite_map", Ty::Any, Lit::None),
    ],
    Ty::Any,
    to_nnf,
);

fn to_nnf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = c.sympify_expr(&a.value(0))?;
    let mapping = a.value(1);
    let mut pairs = Vec::new();
    if c.truthy(&mapping)? {
        for key in iter::items(c, &mapping)? {
            pairs.push((
                c.sympify_expr(&key)?,
                c.sympify_expr(&slot::get_item(c, &mapping, &key)?)?,
            ));
        }
    }
    let expr = c.core.decompose_with(&expr, &|key| {
        pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    });
    materialize(c, c.core.cnf_nnf(&expr)?)
}
