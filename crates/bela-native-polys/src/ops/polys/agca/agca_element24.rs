//! General AGCA module-element wrappers; mathematical inputs are projected only at existing kernel boundaries.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{
    attr, base,
    class::{ClassSpec, Layout, Shape},
    compare, generator, instance, iter,
};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, ModuleElementKind, ModuleElementValue, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
pub const MODULE: &str = "sympy.polys.agca.modules";
use super::agca_data16::{
    FREEMODULEELEMENT_ADD, FREEMODULEELEMENT_DIV, FREEMODULEELEMENT_MUL, MODULEELEMENT_ADD,
    MODULEELEMENT_DIV, MODULEELEMENT_EQ, MODULEELEMENT_MUL,
};
use super::agca_element_sequence13::{
    FREEMODULEELEMENT_DUNDER_GETITEM, FREEMODULEELEMENT_DUNDER_ITER,
};
/// `__init__(self, module, data)`
pub static MODULEELEMENT_DUNDER_INIT: Op = Op::method(
    "ModuleElement.__init__",
    "sympy.polys.agca.modules.ModuleElement.__init__",
    "ModuleElement",
    &[
        pos("self", Ty::Any),
        pos("module", Ty::Any),
        pos("data", Ty::Any),
    ],
    Ty::Any,
    moduleelement_dunder_init,
)
.borrow_objects();

/// `__add__(self, om)`
pub static MODULEELEMENT_DUNDER_ADD: Op = Op::method(
    "ModuleElement.__add__",
    "sympy.polys.agca.modules.ModuleElement.__add__",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("om", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_add,
)
.borrow_objects();

/// `__radd__(self, om)`
pub static MODULEELEMENT_DUNDER_RADD: Op = Op::method(
    "ModuleElement.__radd__",
    "sympy.polys.agca.modules.ModuleElement.__radd__",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("om", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_radd,
)
.borrow_objects();

/// `__neg__(self)`
pub static MODULEELEMENT_DUNDER_NEG: Op = Op::method(
    "ModuleElement.__neg__",
    "sympy.polys.agca.modules.ModuleElement.__neg__",
    "ModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_neg,
)
.borrow_objects();

/// `__sub__(self, om)`
pub static MODULEELEMENT_DUNDER_SUB: Op = Op::method(
    "ModuleElement.__sub__",
    "sympy.polys.agca.modules.ModuleElement.__sub__",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("om", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_sub,
)
.borrow_objects();

/// `__rsub__(self, om)`
pub static MODULEELEMENT_DUNDER_RSUB: Op = Op::method(
    "ModuleElement.__rsub__",
    "sympy.polys.agca.modules.ModuleElement.__rsub__",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("om", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_rsub,
)
.borrow_objects();

/// `__mul__(self, o)`
pub static MODULEELEMENT_DUNDER_MUL: Op = Op::method(
    "ModuleElement.__mul__",
    "sympy.polys.agca.modules.ModuleElement.__mul__",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("o", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_mul,
)
.borrow_objects();

/// `__rmul__(self, o)`
pub static MODULEELEMENT_DUNDER_RMUL: Op = Op::method(
    "ModuleElement.__rmul__",
    "sympy.polys.agca.modules.ModuleElement.__rmul__",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("o", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_rmul,
)
.borrow_objects();

/// `__truediv__(self, o)`
pub static MODULEELEMENT_DUNDER_TRUEDIV: Op = Op::method(
    "ModuleElement.__truediv__",
    "sympy.polys.agca.modules.ModuleElement.__truediv__",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("o", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_truediv,
)
.borrow_objects();

/// `__eq__(self, om)`
pub static MODULEELEMENT_DUNDER_EQ: Op = Op::method(
    "ModuleElement.__eq__",
    "sympy.polys.agca.modules.ModuleElement.__eq__",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("om", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_eq,
)
.borrow_objects();

/// `__ne__(self, om)`
pub static MODULEELEMENT_DUNDER_NE: Op = Op::method(
    "ModuleElement.__ne__",
    "sympy.polys.agca.modules.ModuleElement.__ne__",
    "ModuleElement",
    &[pos("self", Ty::Any), pos("om", Ty::Any)],
    Ty::Any,
    moduleelement_dunder_ne,
)
.borrow_objects();

/// `__repr__(self)`
pub static FREEMODULEELEMENT_DUNDER_REPR: Op = Op::method(
    "FreeModuleElement.__repr__",
    "sympy.polys.agca.modules.FreeModuleElement.__repr__",
    "FreeModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    freemoduleelement_dunder_repr,
)
.borrow_objects();

/// `eq(self, d1, d2)`
pub static QUOTIENTMODULEELEMENT_EQ: Op = Op::method(
    "QuotientModuleElement.eq",
    "sympy.polys.agca.modules.QuotientModuleElement.eq",
    "QuotientModuleElement",
    &[pos("self", Ty::Any), pos("d1", Ty::Any), pos("d2", Ty::Any)],
    Ty::Any,
    quotientmoduleelement_eq,
)
.borrow_objects();

/// `__repr__(self)`
pub static QUOTIENTMODULEELEMENT_DUNDER_REPR: Op = Op::method(
    "QuotientModuleElement.__repr__",
    "sympy.polys.agca.modules.QuotientModuleElement.__repr__",
    "QuotientModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    quotientmoduleelement_dunder_repr,
)
.borrow_objects();

pub fn moduleelement_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::set(c, &a.value(0), "module", a.value(1))?;
    attr::set(c, &a.value(0), "data", a.value(2))?;
    Ok(Value::None)
}
pub fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
pub fn isinstance(c: &Ctx<'_>, function: &Value, value: Value, class: Value) -> Result<bool> {
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(&value, &class)
    } else {
        c.truthy(&base::construct(c, function, vec![value, class], vec![])?)
    }
}
pub fn other(c: &Ctx<'_>, owner: &Value, other: Value) -> Result<Value> {
    let test = global(c, "isinstance")?;
    if !isinstance(c, &test, other.clone(), attr::get(c, owner, "__class__")?)?
        || c.truthy(&compare::rich_not_equal(
            c,
            &attr::get(c, &other, "module")?,
            &attr::get(c, owner, "module")?,
        )?)?
    {
        attr::call(c, &attr::get(c, owner, "module")?, "convert", vec![other])
    } else {
        Ok(other)
    }
}
pub fn coerce(c: &Ctx<'_>, owner: &Value, input: Value) -> Result<Option<Value>> {
    match other(c, owner, input) {
        Ok(value) => Ok(Some(value)),
        Err(error) if c.host.is_coercion_error(&error) => Ok(None),
        Err(error) => Err(error),
    }
}
pub fn construct_with(c: &Ctx<'_>, owner: &Value, method: &str, other: Value) -> Result<Value> {
    let class = attr::get(c, owner, "__class__")?;
    let module = attr::get(c, owner, "module")?;
    let data = attr::call_lazy(c, owner, method, || {
        Ok(vec![
            attr::get(c, owner, "data")?,
            attr::get(c, &other, "data")?,
        ])
    })?;
    base::construct(c, &class, vec![module, data], vec![])
}
pub fn moduleelement_dunder_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Some(other) = coerce(c, &a.value(0), a.value(1))? else {
        return Ok(Value::NotImplemented);
    };
    construct_with(c, &a.value(0), "add", other)
}
pub fn moduleelement_dunder_radd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    moduleelement_dunder_add(c, a)
}
pub fn moduleelement_dunder_neg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let class = attr::get(c, &owner, "__class__")?;
    let module = attr::get(c, &owner, "module")?;
    let data = attr::call_lazy(c, &owner, "mul", || {
        Ok(vec![
            attr::get(c, &owner, "data")?,
            attr::call(
                c,
                &attr::get(c, &attr::get(c, &owner, "module")?, "ring")?,
                "convert",
                vec![Value::int(-1)],
            )?,
        ])
    })?;
    base::construct(c, &class, vec![module, data], vec![])
}
pub fn moduleelement_dunder_sub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Some(other) = coerce(c, &a.value(0), a.value(1))? else {
        return Ok(Value::NotImplemented);
    };
    attr::call_lazy(c, &a.value(0), "__add__", || {
        Ok(vec![crate::raw_ops::negate(c, &other)?])
    })
}
pub fn moduleelement_dunder_rsub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(
        c,
        &crate::raw_ops::negate(c, &a.value(0))?,
        "__add__",
        vec![a.value(1)],
    )
}
pub fn scalar(c: &Ctx<'_>, a: &Args, method: &str) -> Result<Value> {
    let owner = a.value(0);
    let mut value = a.value(1);
    let test = global(c, "isinstance")?;
    let dtype = attr::get(
        c,
        &attr::get(c, &attr::get(c, &owner, "module")?, "ring")?,
        "dtype",
    )?;
    if !isinstance(c, &test, value.clone(), dtype)? {
        value = match attr::call(
            c,
            &attr::get(c, &attr::get(c, &owner, "module")?, "ring")?,
            "convert",
            vec![value],
        ) {
            Ok(value) => value,
            Err(error) if c.host.is_coercion_error(&error) => return Ok(Value::NotImplemented),
            Err(error) => return Err(error),
        };
    }
    let class = attr::get(c, &owner, "__class__")?;
    let module = attr::get(c, &owner, "module")?;
    let data = attr::call_lazy(c, &owner, method, || {
        Ok(vec![attr::get(c, &owner, "data")?, value])
    })?;
    base::construct(c, &class, vec![module, data], vec![])
}
pub fn moduleelement_dunder_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    scalar(c, a, "mul")
}
pub fn moduleelement_dunder_rmul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    scalar(c, a, "mul")
}
pub fn moduleelement_dunder_truediv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    scalar(c, a, "div")
}
pub fn moduleelement_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Some(other) = coerce(c, &a.value(0), a.value(1))? else {
        return Ok(Value::Bool(false));
    };
    attr::call_lazy(c, &a.value(0), "eq", || {
        Ok(vec![
            attr::get(c, &a.value(0), "data")?,
            attr::get(c, &other, "data")?,
        ])
    })
}
pub fn moduleelement_dunder_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(!c.truthy(&compare::rich_equal(
        c,
        &a.value(0),
        &a.value(1),
    )?)?))
}
pub fn quotientmoduleelement_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let killed = attr::get(c, &attr::get(c, &a.value(0), "module")?, "killed_module")?;
    attr::call_lazy(c, &killed, "contains", || {
        Ok(vec![crate::raw_ops::binary(
            c,
            crate::Arith::Sub,
            &a.value(1),
            &a.value(2),
        )?])
    })
}
pub fn repr_call(c: &Ctx<'_>, function: &Value, value: Value) -> Result<Value> {
    if matches!(function, Value::Builtin("repr")) {
        let text = if instance::of(&value).is_some() {
            crate::object::repr::of(c, &value)?
        } else {
            c.host.repr(&value)?
        };
        Ok(Value::str(&text))
    } else {
        base::construct(c, function, vec![value], vec![])
    }
}
pub fn quotientmoduleelement_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let repr = global(c, "repr")?;
    let left = repr_call(c, &repr, attr::get(c, &a.value(0), "data")?)?;
    let prefix = crate::raw_ops::binary(c, crate::Arith::Add, &left, &Value::str(" + "))?;
    let repr = global(c, "repr")?;
    let killed = attr::get(c, &attr::get(c, &a.value(0), "module")?, "killed_module")?;
    let right = repr_call(c, &repr, killed)?;
    crate::raw_ops::binary(c, crate::Arith::Add, &prefix, &right)
}
pub fn freemoduleelement_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sstr = base::global_value(c, "sympy.printing.str", "sstr", Value::Builtin("sstr"))?;
    let mut data = attr::get(c, &a.value(0), "data")?;
    let any = global(c, "any")?;
    let iterator = iter::of(c, &data)?;
    let generated = generator::generator(vec![iterator], |c, locals| {
        let Some(item) = c.host.next_object(&locals[0])? else {
            return Ok(None);
        };
        let test = global(c, "isinstance")?;
        let dmp = base::global_value(c, MODULE, "DMP", Value::Class("DMP".into()))?;
        Ok(Some(Value::Bool(isinstance(c, &test, item, dmp)?)))
    });
    let convert = if matches!(any, Value::Builtin("any")) {
        let it = iter::of(c, &generated)?;
        let mut yes = false;
        while let Some(value) = c.host.next_object(&it)? {
            if c.truthy(&value)? {
                yes = true;
                break;
            }
        }
        yes
    } else {
        c.truthy(&base::construct(c, &any, vec![generated], vec![])?)?
    };
    if convert {
        let iterator = iter::of(c, &data)?;
        let mut converted = vec![];
        while let Some(value) = c.host.next_object(&iterator)? {
            converted.push(attr::call(
                c,
                &attr::get(c, &attr::get(c, &a.value(0), "module")?, "ring")?,
                "to_sympy",
                vec![value],
            )?);
        }
        data = Value::Shared(crate::object::list::new(converted).object());
    }
    let iterator = iter::of(c, &data)?;
    let mut pieces = vec![];
    while let Some(value) = c.host.next_object(&iterator)? {
        let value = base::construct(c, &sstr, vec![value], vec![])?;
        let text = c.string_value(&value).ok_or_else(|| {
            Error::Type(format!(
                "sequence item {}: expected str instance, {} found",
                pieces.len(),
                c.host.type_name(&value)
            ))
        })?;
        pieces.push(text);
    }
    Ok(Value::str(&format!("[{}]", pieces.join(", "))))
}
pub static BASE_CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.agca.modules.ModuleElement",
    name: "ModuleElement",
    module: MODULE,
    properties: &[],
    methods: &[
        &MODULEELEMENT_DUNDER_INIT,
        &MODULEELEMENT_ADD,
        &MODULEELEMENT_MUL,
        &MODULEELEMENT_DIV,
        &MODULEELEMENT_EQ,
        &MODULEELEMENT_DUNDER_ADD,
        &MODULEELEMENT_DUNDER_RADD,
        &MODULEELEMENT_DUNDER_NEG,
        &MODULEELEMENT_DUNDER_SUB,
        &MODULEELEMENT_DUNDER_RSUB,
        &MODULEELEMENT_DUNDER_MUL,
        &MODULEELEMENT_DUNDER_RMUL,
        &MODULEELEMENT_DUNDER_TRUEDIV,
        &MODULEELEMENT_DUNDER_EQ,
        &MODULEELEMENT_DUNDER_NE,
    ],
};
pub static BASE_CLASS_SHAPE: Shape = Shape {
    class: &BASE_CLASS,
    layout: Layout::Dict,
    mro: &[],
};
pub static FREE_CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.agca.modules.FreeModuleElement",
    name: "FreeModuleElement",
    module: MODULE,
    properties: &[],
    methods: &[
        &FREEMODULEELEMENT_ADD,
        &FREEMODULEELEMENT_MUL,
        &FREEMODULEELEMENT_DIV,
        &FREEMODULEELEMENT_DUNDER_REPR,
        &FREEMODULEELEMENT_DUNDER_ITER,
        &FREEMODULEELEMENT_DUNDER_GETITEM,
    ],
};
pub static FREE_CLASS_SHAPE: Shape = Shape {
    class: &FREE_CLASS,
    layout: Layout::Dict,
    mro: &[&BASE_CLASS],
};
pub static QUOTIENT_CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.agca.modules.QuotientModuleElement",
    name: "QuotientModuleElement",
    module: MODULE,
    properties: &[],
    methods: &[
        &QUOTIENTMODULEELEMENT_EQ,
        &QUOTIENTMODULEELEMENT_DUNDER_REPR,
    ],
};
pub static QUOTIENT_CLASS_SHAPE: Shape = Shape {
    class: &QUOTIENT_CLASS,
    layout: Layout::Dict,
    mro: &[&BASE_CLASS],
};
crate::register_classes! { BASE_CLASS, FREE_CLASS, QUOTIENT_CLASS, }
crate::register_shapes! { BASE_CLASS_SHAPE, FREE_CLASS_SHAPE, QUOTIENT_CLASS_SHAPE, }
crate::register_ops! {MODULEELEMENT_DUNDER_INIT,MODULEELEMENT_DUNDER_ADD,MODULEELEMENT_DUNDER_RADD,MODULEELEMENT_DUNDER_NEG,MODULEELEMENT_DUNDER_SUB,MODULEELEMENT_DUNDER_RSUB,MODULEELEMENT_DUNDER_MUL,MODULEELEMENT_DUNDER_RMUL,MODULEELEMENT_DUNDER_TRUEDIV,MODULEELEMENT_DUNDER_EQ,MODULEELEMENT_DUNDER_NE,FREEMODULEELEMENT_DUNDER_REPR,QUOTIENTMODULEELEMENT_EQ,QUOTIENTMODULEELEMENT_DUNDER_REPR}

/// Project ordinary source fields for an existing mathematical kernel. The
/// projection is never retained as the element's state.
pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<ModuleElementValue>>> {
    let Some(state) = instance::of(value) else {
        return Ok(None);
    };
    let spec = instance::spec(&state)?;
    let quotient = crate::object::class::mro(spec).any(|s| s.key == QUOTIENT_CLASS.key);
    let free = crate::object::class::mro(spec).any(|s| s.key == FREE_CLASS.key);
    if !quotient && !free {
        return Ok(None);
    }
    let source = attr::get(c, value, "module")?;
    let module = super::agca::module_of(c, &source)?
        .ok_or_else(|| Error::Type("expected an AGCA module".into()))?;
    let raw = attr::get(c, value, "data")?;
    let data = if quotient {
        super::agca_elements::element_of(c, &raw)?
            .ok_or_else(|| Error::Type("expected a free module element".into()))?
            .data
            .clone()
    } else {
        iter::items(c, &raw)?
            .iter()
            .map(|v| crate::elements::convert(c, v, &module.ring))
            .collect::<Result<_>>()?
    };
    Ok(Some(Arc::new(ModuleElementValue {
        module,
        source,
        data,
        kind: if quotient {
            ModuleElementKind::Quotient
        } else {
            ModuleElementKind::Free
        },
    })))
}

/// Reconstruct a source wrapper from an existing mathematical result. Only
/// source fields are stored; future operations must project them again.
pub fn from_math(
    c: &Ctx<'_>,
    parent: Value,
    module: &Arc<bela_polys::agca::Module>,
    data: bela_polys::agca::Vector,
    kind: ModuleElementKind,
) -> Result<Value> {
    let (spec, data) = if kind == ModuleElementKind::Quotient {
        let inner = module
            .data_module()
            .ok_or_else(|| Error::Type("expected quotient data module".into()))?;
        let mut data_parent = parent.clone();
        let mut ancestor = module;
        while let Some(sub) = ancestor.sub() {
            data_parent = attr::get(c, &data_parent, "container")?;
            ancestor = &sub.container;
        }
        let source = attr::get(c, &data_parent, "base")?;
        let data = from_math(c, source, inner, data, ModuleElementKind::Free)?;
        (&QUOTIENT_CLASS, data)
    } else {
        (
            &FREE_CLASS,
            Value::Tuple(
                data.into_iter()
                    .map(|coef| Value::element(&module.ring, coef))
                    .collect(),
            ),
        )
    };
    let class = base::global_value(c, MODULE, spec.name, Value::ClassIdentity(spec.identity()))?;
    base::construct(c, &class, vec![parent, data], vec![])
}
