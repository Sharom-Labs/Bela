//! DomainMatrix operator wrappers over live ordinary methods.
//! Scaffolded with just new-op --class DomainMatrix --source-only.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
const MODULE: &str = "sympy.polys.matrices.domainmatrix";
macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("DomainMatrix.", $name),
            concat!("sympy.polys.matrices.domainmatrix.DomainMatrix.", $name),
            "DomainMatrix",
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(
    ADD,
    "__add__",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    |c, a| binary(c, a, "add")
);
method!(
    SUB,
    "__sub__",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    |c, a| binary(c, a, "sub")
);
method!(NEG, "__neg__", &[pos("A", Ty::Any)], |c, a| attr::call(
    c,
    &a.value(0),
    "neg",
    vec![]
));
method!(
    POW,
    "__pow__",
    &[pos("A", Ty::Any), pos("n", Ty::Any)],
    power
);
fn instance(c: &Ctx<'_>, value: &Value, class: &str) -> Result<bool> {
    let function = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let native = if class == "int" {
        Value::Builtin("int")
    } else {
        Value::Class(class.into())
    };
    let class = base::global_value(c, MODULE, class, native)?;
    let class = if matches!(class, Value::Builtin("int")) {
        Value::Class("int".into())
    } else {
        class
    };
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(value, &class)
    } else {
        c.truthy(&base::construct(
            c,
            &function,
            vec![value.clone(), class],
            vec![],
        )?)
    }
}
fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let iterator = c.host.unpack_iterator(value)?;
    let mut values = vec![];
    for _ in 0..3 {
        match c.host.next_object(&iterator)? {
            Some(value) => values.push(value),
            None => break,
        }
    }
    if values.len() != 2 {
        return Err(Error::Unpack {
            expected: 2,
            got: values.len(),
        }
        .into());
    }
    let right = values.pop().unwrap();
    Ok((values.pop().unwrap(), right))
}
fn binary(c: &Ctx<'_>, a: &Args, method: &str) -> Result<Value> {
    let (left, right) = (a.value(0), a.value(1));
    if !instance(c, &right, "DomainMatrix")? {
        return Ok(Value::NotImplemented);
    }
    let unify = attr::get(c, &left, "unify")?;
    let result = base::construct(
        c,
        &unify,
        vec![right],
        vec![("fmt".into(), Value::str("dense"))],
    )?;
    let (left, right) = pair(c, &result)?;
    attr::call(c, &left, method, vec![right])
}
fn power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let exponent = a.value(1);
    if !instance(c, &exponent, "int")? {
        return Ok(Value::NotImplemented);
    }
    attr::call(c, &a.value(0), "pow", vec![exponent])
}
crate::register_ops! { ADD, SUB, NEG, POW, UNIFY_DOMAIN, UNIFY_FMT, REDUCE_DOMAINS, }

use crate::object::{callable, generator, set};
use crate::op::{Lit, kwonly, varargs};
pub static UNIFY_DOMAIN: Op = Op::method(
    "DomainMatrix._unify_domain",
    "sympy.polys.matrices.domainmatrix.DomainMatrix._unify_domain",
    "DomainMatrix",
    &[pos("cls", Ty::Any), varargs("matrices", Ty::Any)],
    Ty::Any,
    unify_domain,
)
.classmethod()
.borrow_objects();
pub static UNIFY_FMT: Op = Op::method(
    "DomainMatrix._unify_fmt",
    "sympy.polys.matrices.domainmatrix.DomainMatrix._unify_fmt",
    "DomainMatrix",
    &[
        pos("cls", Ty::Any),
        varargs("matrices", Ty::Any),
        kwonly("fmt", Ty::Any, Lit::None),
    ],
    Ty::Any,
    unify_fmt,
)
.classmethod()
.borrow_objects();
static REDUCE_DOMAINS: Op = Op::function(
    "_dm_reduce_domains",
    "sympy.polys.matrices.domainmatrix.DomainMatrix._unify_domain.<locals>.<lambda>",
    &[
        pos("captures", Ty::Any),
        pos("x", Ty::Any),
        pos("y", Ty::Any),
    ],
    Ty::Any,
    |c, a| attr::call(c, &a.value(1), "unify", vec![a.value(2)]),
)
.borrow_objects();
fn length_one(c: &Ctx<'_>, values: &set::State) -> Result<bool> {
    let function = base::global_value(c, MODULE, "len", Value::Builtin("len"))?;
    let length = if matches!(function, Value::Builtin("len")) {
        Value::int(set::len(c, values)? as i64)
    } else {
        base::construct(c, &function, vec![Value::Shared(values.object())], vec![])?
    };
    c.truthy(&equality(c, &length, &Value::int(1))?)
}
fn equality(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.rich_compare("==", left, right)
    } else {
        crate::object::compare::rich_equal(c, left, right)
    }
}
fn converted(
    c: &Ctx<'_>,
    matrices: Vec<Value>,
    method: &'static str,
    domain: Option<Value>,
) -> Result<Value> {
    let tuple = base::global_value(c, MODULE, "tuple", Value::Builtin("tuple"))?;
    let iterator = c.host.iterator(&Value::Tuple(matrices))?;
    let locals = vec![iterator, domain.unwrap_or(Value::None)];
    let iterator = generator::generator(locals, move |c, locals| {
        let Some(matrix) = c.host.next_object(&locals[0])? else {
            return Ok(None);
        };
        let args = if method == "convert_to" {
            vec![locals[1].clone()]
        } else {
            vec![]
        };
        attr::call(c, &matrix, method, args).map(Some)
    });
    if !matches!(tuple, Value::Builtin("tuple")) {
        return base::construct(c, &tuple, vec![iterator], vec![]);
    }
    let mut values = vec![];
    while let Some(value) = c.host.next_object(&iterator)? {
        values.push(value);
    }
    Ok(Value::Tuple(values))
}
fn unify_domain(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let domains = set::new(c, set::Flavor::Set)?;
    for matrix in &a.varargs {
        set::add(c, &domains, attr::get(c, matrix, "domain")?)?;
    }
    if length_one(c, &domains)? {
        return Ok(Value::Tuple(a.varargs.clone()));
    }
    let reduce = base::global_value(c, MODULE, "reduce", Value::Builtin("reduce"))?;
    let function = callable::function(callable::Function {
        op: &REDUCE_DOMAINS,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "<lambda>",
        qualname: "DomainMatrix._unify_domain.<locals>.<lambda>",
        module: MODULE,
    });
    let domain = if matches!(reduce, Value::Builtin("reduce")) {
        let iterator = set::iterator(&domains)?;
        let mut domain = c.host.next_object(&iterator)?.ok_or_else(|| {
            Error::Type("reduce() of empty iterable with no initial value".into())
        })?;
        while let Some(next) = c.host.next_object(&iterator)? {
            domain = base::construct(c, &function, vec![domain, next], vec![])?;
        }
        domain
    } else {
        base::construct(
            c,
            &reduce,
            vec![function, Value::Shared(domains.object())],
            vec![],
        )?
    };
    converted(c, a.varargs.clone(), "convert_to", Some(domain))
}
fn unify_fmt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let formats = set::new(c, set::Flavor::Set)?;
    for matrix in &a.varargs {
        let rep = attr::get(c, matrix, "rep")?;
        set::add(c, &formats, attr::get(c, &rep, "fmt")?)?;
    }
    if length_one(c, &formats)? {
        return Ok(Value::Tuple(a.varargs.clone()));
    }
    let fmt = a.value(2);
    let method = if c.truthy(&equality(c, &fmt, &Value::str("sparse"))?)? {
        "to_sparse"
    } else if c.truthy(&equality(c, &fmt, &Value::str("dense"))?)? {
        "to_dense"
    } else {
        let message = "fmt should be 'sparse' or 'dense'";
        return Err(crate::NativeError::Raised {
            module: MODULE,
            class: "ValueError",
            args: vec![Value::str(message)],
            message: message.into(),
        });
    };
    converted(c, a.varargs.clone(), method, None)
}
pub fn unify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut matrices = vec![a.value(0)];
    matrices.extend(a.varargs.clone());
    let class = base::global_value(
        c,
        MODULE,
        "DomainMatrix",
        Value::ClassIdentity(crate::ops::polys_dm_apply75::CLASS.identity()),
    )?;
    let method = attr::get(c, &class, "_unify_domain")?;
    let mut matrices = base::construct(c, &method, matrices, vec![])?;
    if !a.value(2).is_none() {
        let class = base::global_value(
            c,
            MODULE,
            "DomainMatrix",
            Value::ClassIdentity(crate::ops::polys_dm_apply75::CLASS.identity()),
        )?;
        let method = attr::get(c, &class, "_unify_fmt")?;
        matrices = base::call_star(c, &method, &matrices, vec![("fmt".into(), a.value(2))])?;
    }
    Ok(matrices)
}
