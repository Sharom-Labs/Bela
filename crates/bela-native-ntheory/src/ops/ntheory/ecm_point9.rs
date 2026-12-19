//! Montgomery points, scaffolded with `just new-op --class`.
use crate::bind::Args;
use crate::object::{attr, class::ClassSpec, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Arith, Ctx, Result, Value, raw_ops as raw};

const MODULE: &str = "sympy.ntheory.ecm";

// The public operation names use SymPy's actual class name, Point. The
// receiver installation group stays ECMPoint to distinguish geometry's Point.
pub static POINT_INIT: Op = Op::method(
    "Point.__init__",
    "sympy.ntheory.ecm.Point.__init__",
    "ECMPoint",
    &[
        pos("self", Ty::Any),
        pos("x_cord", Ty::Any),
        pos("z_cord", Ty::Any),
        pos("a_24", Ty::Any),
        pos("mod", Ty::Any),
    ],
    Ty::Any,
    point_init,
)
.borrow_objects();
fn point_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for (i, name) in ["x_cord", "z_cord", "a_24", "mod"].iter().enumerate() {
        attr::set(c, &a.value(0), name, a.value(i + 1))?;
    }
    Ok(Value::None)
}

pub static POINT_EQ: Op = Op::method(
    "Point.__eq__",
    "sympy.ntheory.ecm.Point.__eq__",
    "ECMPoint",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    point_eq,
)
.borrow_objects();
fn point_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, other) = (a.value(0), a.value(1));
    for name in ["a_24", "mod"] {
        let left = attr::get(c, &this, name)?;
        let right = attr::get(c, &other, name)?;
        if c.host.truthy(&c.host.rich_compare("!=", &left, &right)?)? {
            return Ok(Value::Bool(false));
        }
    }
    let left = raw::binary(
        c,
        Arith::Mul,
        &attr::get(c, &this, "x_cord")?,
        &attr::get(c, &other, "z_cord")?,
    )?;
    let left = raw::remainder(c, &left, &attr::get(c, &this, "mod")?)?;
    let right = raw::binary(
        c,
        Arith::Mul,
        &attr::get(c, &other, "x_cord")?,
        &attr::get(c, &this, "z_cord")?,
    )?;
    let right = raw::remainder(c, &right, &attr::get(c, &this, "mod")?)?;
    c.host.rich_compare("==", &left, &right)
}

/// Resolve the source's global constructor before evaluating its arguments.
fn construct(c: &Ctx<'_>, x: Value, z: Value, this: &Value) -> Result<Value> {
    let constructor =
        c.host
            .module_value(MODULE, "Point", Value::ClassIdentity(CLASS.identity()))?;
    let a24 = attr::get(c, this, "a_24")?;
    let modulus = attr::get(c, this, "mod")?;
    c.host
        .call_kw(&constructor, vec![x, z, a24, modulus], vec![])
}

pub static POINT_ADD: Op = Op::method(
    "Point.add",
    "sympy.ntheory.ecm.Point.add",
    "ECMPoint",
    &[
        pos("self", Ty::Any),
        pos("Q", Ty::Any),
        pos("diff", Ty::Any),
    ],
    Ty::Any,
    point_add,
)
.borrow_objects();
fn point_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, q, diff) = (a.value(0), a.value(1), a.value(2));
    let u0 = raw::binary(
        c,
        Arith::Sub,
        &attr::get(c, &this, "x_cord")?,
        &attr::get(c, &this, "z_cord")?,
    )?;
    let u1 = raw::binary(
        c,
        Arith::Add,
        &attr::get(c, &q, "x_cord")?,
        &attr::get(c, &q, "z_cord")?,
    )?;
    let u = raw::binary(c, Arith::Mul, &u0, &u1)?;
    let v0 = raw::binary(
        c,
        Arith::Add,
        &attr::get(c, &this, "x_cord")?,
        &attr::get(c, &this, "z_cord")?,
    )?;
    let v1 = raw::binary(
        c,
        Arith::Sub,
        &attr::get(c, &q, "x_cord")?,
        &attr::get(c, &q, "z_cord")?,
    )?;
    let v = raw::binary(c, Arith::Mul, &v0, &v1)?;
    let add = raw::binary(c, Arith::Add, &u, &v)?;
    let subt = raw::binary(c, Arith::Sub, &u, &v)?;
    let x = raw::binary(c, Arith::Mul, &attr::get(c, &diff, "z_cord")?, &add)?;
    let x = raw::binary(c, Arith::Mul, &x, &add)?;
    let x = raw::remainder(c, &x, &attr::get(c, &this, "mod")?)?;
    let z = raw::binary(c, Arith::Mul, &attr::get(c, &diff, "x_cord")?, &subt)?;
    let z = raw::binary(c, Arith::Mul, &z, &subt)?;
    let z = raw::remainder(c, &z, &attr::get(c, &this, "mod")?)?;
    construct(c, x, z, &this)
}

pub static POINT_DOUBLE: Op = Op::method(
    "Point.double",
    "sympy.ntheory.ecm.Point.double",
    "ECMPoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    point_double,
)
.borrow_objects();
fn point_double(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let function = c
        .host
        .module_value(MODULE, "pow", Value::Builtin("_primitive_pow"))?;
    let sum = raw::binary(
        c,
        Arith::Add,
        &attr::get(c, &this, "x_cord")?,
        &attr::get(c, &this, "z_cord")?,
    )?;
    let u = raw::modular_square(c, &function, &sum, &attr::get(c, &this, "mod")?)?;
    let function = c
        .host
        .module_value(MODULE, "pow", Value::Builtin("_primitive_pow"))?;
    let subt = raw::binary(
        c,
        Arith::Sub,
        &attr::get(c, &this, "x_cord")?,
        &attr::get(c, &this, "z_cord")?,
    )?;
    let v = raw::modular_square(c, &function, &subt, &attr::get(c, &this, "mod")?)?;
    let diff = raw::binary(c, Arith::Sub, &u, &v)?;
    let x = raw::binary(c, Arith::Mul, &u, &v)?;
    let x = raw::remainder(c, &x, &attr::get(c, &this, "mod")?)?;
    let z = raw::binary(c, Arith::Mul, &attr::get(c, &this, "a_24")?, &diff)?;
    let z = raw::binary(c, Arith::Add, &v, &z)?;
    let z = raw::binary(c, Arith::Mul, &diff, &z)?;
    let z = raw::remainder(c, &z, &attr::get(c, &this, "mod")?)?;
    construct(c, x, z, &this)
}

pub static POINT_MONT_LADDER: Op = Op::method(
    "Point.mont_ladder",
    "sympy.ntheory.ecm.Point.mont_ladder",
    "ECMPoint",
    &[pos("self", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    point_mont_ladder,
)
.borrow_objects();
fn point_mont_ladder(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut q = this.clone();
    let mut r = attr::call(c, &this, "double", vec![])?;
    let bin = c
        .host
        .module_value(MODULE, "bin", Value::Builtin("_primitive_bin"))?;
    let bits = if matches!(bin, Value::Builtin("_primitive_bin")) {
        let n = c.host.index_integer(&a.value(1))?.to_big();
        let s = n.to_str_radix(2);
        Value::str(&if let Some(s) = s.strip_prefix('-') {
            format!("-0b{s}")
        } else {
            format!("0b{s}")
        })
    } else {
        c.host.call_kw(&bin, vec![a.value(1)], vec![])?
    };
    let slice = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
        start: Value::int(3),
        stop: Value::None,
        step: Value::None,
        original: None,
    }));
    let tail = slot::get_item(c, &bits, &slice)?;
    let iterator = iter::of(c, &tail)?;
    while let Some(i) = c.host.next_object(&iterator)? {
        if c.host
            .truthy(&c.host.rich_compare("==", &i, &Value::str("1"))?)?
        {
            q = attr::call(c, &r, "add", vec![q, this.clone()])?;
            r = attr::call(c, &r, "double", vec![])?;
        } else {
            r = attr::call(c, &q, "add", vec![r, this.clone()])?;
            q = attr::call(c, &q, "double", vec![])?;
        }
    }
    Ok(q)
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.ntheory.ecm.Point",
    name: "Point",
    module: MODULE,
    properties: &[],
    methods: &[
        &POINT_INIT,
        &POINT_EQ,
        &POINT_ADD,
        &POINT_DOUBLE,
        &POINT_MONT_LADDER,
    ],
};
crate::register_classes! { CLASS, }
crate::register_ops! { POINT_INIT, POINT_EQ, POINT_ADD, POINT_DOUBLE, POINT_MONT_LADDER, }
