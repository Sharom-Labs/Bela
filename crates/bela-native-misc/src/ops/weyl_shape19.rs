//! WeylGroup's general Basic-backed shape and live Cartan-child queries.
//! Scaffolded with `just new-op --class --source-only`.
use crate::object::{attr, base, class, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_core::Error;

const MODULE: &str = "sympy.liealgebras.weyl_group";

pub static WEYLGROUP_DUNDER_NEW: Op = Op::method(
    "WeylGroup.__new__",
    "sympy.liealgebras.weyl_group.WeylGroup.__new__",
    "WeylGroup",
    &[pos("cls", Ty::Any), pos("cartantype", Ty::Any)],
    Ty::Any,
    new,
)
.staticmethod()
.borrow_objects();
pub static WEYLGROUP_GROUP_NAME: Op = Op::method(
    "WeylGroup.group_name",
    "sympy.liealgebras.weyl_group.WeylGroup.group_name",
    "WeylGroup",
    &[pos("self", Ty::Any)],
    Ty::Any,
    group_name,
)
.borrow_objects();
pub static WEYLGROUP_COXETER_DIAGRAM: Op = Op::method(
    "WeylGroup.coxeter_diagram",
    "sympy.liealgebras.weyl_group.WeylGroup.coxeter_diagram",
    "WeylGroup",
    &[pos("self", Ty::Any)],
    Ty::Any,
    coxeter_diagram,
)
.borrow_objects();

fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(0);
    let obj = if c.host.exports_containers() {
        base::call_on_class(
            c,
            base::Base::Named(MODULE, "Atom"),
            "__new__",
            vec![cls],
            vec![],
        )?
    } else {
        let identity = c.host.class_identity(&cls)?;
        let info = identity.info()?;
        let spec = class::spec(&format!("{}.{}", info.module, info.name))
            .ok_or_else(|| Error::Type("unregistered native Basic class".into()))?;
        class::basic_new(c, spec, &identity, &[])?
    };
    let child = if c.host.exports_containers() {
        let factory = base::global_value(c, MODULE, "CartanType", Value::None)?;
        c.host
            .call_kw_preserving(&factory, vec![a.value(1)], vec![])?
    } else {
        super::cartan_factory10::generate(c, &a.value(1))?
    };
    attr::set(c, &obj, "cartan_type", child)?;
    Ok(obj)
}

/// Do not retain a child snapshot: each source attribute expression is live.
fn child(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    attr::get(c, receiver, "cartan_type")
}
fn series(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    attr::get(c, &child(c, receiver)?, "series")
}
fn member(c: &Ctx<'_>, receiver: &Value, names: &[&str]) -> Result<bool> {
    slot::contains(
        c,
        &Value::Tuple(names.iter().map(|s| Value::str(s)).collect()),
        &series(c, receiver)?,
    )
}
fn equal_series(c: &Ctx<'_>, receiver: &Value, name: &str) -> Result<bool> {
    c.host.eq(&series(c, receiver)?, &Value::str(name))
}
fn binary(c: &Ctx<'_>, op: Arith, left: &Value, right: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, op, left, right)
}

/// Resolve module globals with the source's builtin fallback at call time.
fn global(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    const MISSING: &str = "_weyl_shape19_missing";
    let f = c.host.module_value(MODULE, name, Value::Builtin(MISSING))?;
    let f = if matches!(f, Value::Builtin(MISSING)) {
        c.host
            .module_value("builtins", name, Value::Builtin(MISSING))?
    } else {
        f
    };
    if matches!(f, Value::Builtin(MISSING)) {
        return Err(Error::Name(format!("name '{name}' is not defined")).into());
    }
    c.host.call_kw_preserving(&f, args, vec![])
}
fn string(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if c.host.exports_containers() {
        global(c, "str", vec![value])
    } else {
        Ok(Value::str(&c.host.to_str(&value)?))
    }
}
fn add(c: &Ctx<'_>, left: Value, right: Value) -> Result<Value> {
    binary(c, Arith::Add, &left, &right)
}
fn group_name(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let n = attr::call(c, &child(c, &receiver)?, "rank", vec![])?;
    if equal_series(c, &receiver, "A")? {
        let first = binary(c, Arith::Add, &n, &Value::int(1))?;
        let text = add(c, Value::str("S"), string(c, first)?)?;
        let text = add(c, text, Value::str(": the symmetric group acting on "))?;
        let second = binary(c, Arith::Add, &n, &Value::int(1))?;
        let text = add(c, text, string(c, second)?)?;
        return add(c, text, Value::str(" elements."));
    }
    if member(c, &receiver, &["B", "C"])? {
        let size = binary(c, Arith::Mul, &Value::int(2), &n)?;
        let text = add(
            c,
            Value::str("The hyperoctahedral group acting on "),
            string(c, size)?,
        )?;
        return add(c, text, Value::str(" elements."));
    }
    if equal_series(c, &receiver, "D")? {
        let text = add(
            c,
            Value::str("The symmetry group of the "),
            string(c, n.clone())?,
        )?;
        return add(c, text, Value::str("-dimensional demihypercube."));
    }
    if equal_series(c, &receiver, "E")? {
        for rank in [6, 7, 8] {
            if c.host.eq(&n, &Value::int(rank))? {
                return Ok(Value::str(&format!(
                    "The symmetry group of the {rank}-polytope."
                )));
            }
        }
    }
    if equal_series(c, &receiver, "F")? {
        return Ok(Value::str(
            "The symmetry group of the 24-cell, or icositetrachoron.",
        ));
    }
    if equal_series(c, &receiver, "G")? {
        return Ok(Value::str(
            "D6, the dihedral group of order 12, and symmetry group of the hexagon.",
        ));
    }
    Ok(Value::None)
}

/// Source range(1, stop); its native fallback uses index(), not int().
fn range(c: &Ctx<'_>, stop: Value) -> Result<Value> {
    if c.host.exports_containers() {
        return global(c, "range", vec![Value::int(1), stop]);
    }
    let index = c.host.index_integer(&stop)?;
    let end = if index.is_negative() {
        1
    } else {
        index.to_i64().ok_or(Error::Memory)?.max(1)
    };
    let mut values = 1..end;
    Ok(Value::iter(move || Ok(values.next().map(Value::int))))
}
fn join(c: &Ctx<'_>, separator: &str, values: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::call(c, &Value::str(separator), "join", vec![Value::List(values)]);
    }
    let strings = values
        .iter()
        .map(|v| c.host.to_str(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::str(&strings.join(separator)))
}
fn labels(c: &Ctx<'_>, stop: Value) -> Result<Value> {
    let iterator = crate::object::iter::of(c, &range(c, stop)?)?;
    let mut items = Vec::new();
    while let Some(i) = c.host.next_object(&iterator)? {
        items.push(string(c, i)?);
    }
    join(c, "   ", items)
}
fn coxeter_diagram(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let n = attr::call(c, &child(c, &receiver)?, "rank", vec![])?;
    if member(c, &receiver, &["A", "D", "E"])? {
        return attr::call(c, &child(c, &receiver)?, "dynkin_diagram", vec![]);
    }
    if member(c, &receiver, &["B", "C"])? {
        let iterator = crate::object::iter::of(c, &range(c, n.clone())?)?;
        let mut items = Vec::new();
        while c.host.next_object(&iterator)?.is_some() {
            items.push(Value::str("0"));
        }
        let diag = add(c, join(c, "---", items)?, Value::str("===0\n"))?;
        let end = binary(c, Arith::Add, &n, &Value::int(1))?;
        return add(c, diag, labels(c, end)?);
    }
    if equal_series(c, &receiver, "F")? {
        return add(c, Value::str("0---0===0---0\n"), labels(c, Value::int(5))?);
    }
    if equal_series(c, &receiver, "G")? {
        return Ok(Value::str("0≡≡≡0\n1   2"));
    }
    Ok(Value::None)
}

pub static CLASS: class::ClassSpec = class::ClassSpec {
    key: "sympy.liealgebras.weyl_group.WeylGroup",
    name: "WeylGroup",
    module: MODULE,
    properties: &[],
    methods: &[
        &WEYLGROUP_DUNDER_NEW,
        &WEYLGROUP_GROUP_NAME,
        &WEYLGROUP_COXETER_DIAGRAM,
        &super::lie11::GENERATORS,
        &super::lie10::DELETE_DOUBLES,
        &super::weyl_matrix31::WEYLGROUP_MATRIX_FORM,
    ],
};
static SHAPE: class::Shape = class::Shape {
    class: &CLASS,
    mro: &[],
    layout: class::Layout::BasicBacked,
};
static KIND: class::NodeKind = class::NodeKind {
    class: &CLASS,
    kind: bela_core::opaque::OpaqueKind::Basic,
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_node_kinds! { KIND, }
crate::register_ops! { WEYLGROUP_DUNDER_NEW, WEYLGROUP_GROUP_NAME, WEYLGROUP_COXETER_DIAGRAM, }
