//! Plain general-object storage of source fraction elements.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{
    attr,
    class::{ClassSpec, Layout, Shape},
    instance,
};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_polys::{
    domain::{Coef, Dom},
    fields::{BigFrac, SFrac},
    rings::big::BigPoly,
};

/// Scaffolded by just new-op --class sympy.polys.fields.FracElement.
pub static FRACELEMENT_DUNDER_INIT: Op = Op::method(
    "FracElement.__init__",
    "sympy.polys.fields.FracElement.__init__",
    "FracElement",
    &[
        pos("self", Ty::Any),
        pos("field", Ty::Any),
        pos("numer", Ty::Any),
        opt("denom", Ty::Any, Lit::None),
    ],
    Ty::Any,
    initialize,
)
.borrow_objects();
pub fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let field = a.value(1);
    let mut denom = a.value(3);
    if c.host.same_object(&denom, &Value::None) {
        denom = attr::get(c, &attr::get(c, &field, "ring")?, "one")?;
    } else if !c.host.truthy(&denom)? {
        return Err(bela_core::Error::ZeroDivision("zero denominator".into()).into());
    }
    attr::set(c, &this, "field", field)?;
    attr::set(c, &this, "numer", a.value(2))?;
    attr::set(c, &this, "denom", denom)?;
    Ok(Value::None)
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.fields.FracElement",
    name: "FracElement",
    module: "sympy.polys.fields",
    properties: &[],
    methods: &[
        &FRACELEMENT_DUNDER_INIT,
        &FRACELEMENT_RAW_NEW,
        &FRACELEMENT_NEW,
        &FRACELEMENT_COPY,
        &FRACELEMENT_DUNDER_GETNEWARGS,
        &FRACELEMENT_TO_POLY,
        &FRACELEMENT_PARENT,
        &super::fraction_expr61::FRACELEMENT_AS_EXPR,
        &super::fraction_expr61::FRACELEMENT_EXTRACT_GROUND,
        &FRACELEMENT_DUNDER_HASH,
        &FRACELEMENT_DUNDER_BOOL,
        &FRACELEMENT_SORT_KEY,
        &FRACELEMENT_CMP,
        &FRACELEMENT_DUNDER_LT,
        &FRACELEMENT_DUNDER_LE,
        &FRACELEMENT_DUNDER_GT,
        &FRACELEMENT_DUNDER_GE,
        &FRACELEMENT_DUNDER_POS,
        &FRACELEMENT_DUNDER_POW,
        &FRACELEMENT_DUNDER_EQ,
        &FRACELEMENT_DUNDER_NE,
    ],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[&super::domain_element_object9::CLASS],
};
// Private prototype; public registration is part of the coupled family switch.
crate::register_shapes! { SHAPE, }
crate::register_classes! { CLASS, }

pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Option<(Dom, Coef)>> {
    Ok(snapshot_owned(c, value)?.map(|value| match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let element = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            (element.dom.clone(), element.coef.clone())
        }
        _ => unreachable!("fraction snapshot"),
    }))
}

pub fn snapshot_owned(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    let shared = match value {
        Value::Shared(o) => Some(o.clone()),
        _ => c.host.general_instance(value)?,
    };
    let Some(shared) = shared else {
        return Ok(None);
    };
    let source = Value::Shared(shared);
    let Some(state) = instance::of(&source) else {
        return Ok(None);
    };
    if !std::ptr::eq(instance::spec(&state)?, &CLASS) {
        return Ok(None);
    }
    let field = attr::get(c, value, "field")?;
    let owner = match &field {
        Value::Shared(object) => Some(object.clone()),
        _ => c.host.general_instance(&field)?,
    };
    let field = owner
        .as_ref()
        .map(|owner| Value::Shared(owner.clone()))
        .unwrap_or(field);
    let Some((ring, true)) = c.poly_ring(&field)? else {
        return Err(bela_core::Error::Type("expected a fraction field".into()).into());
    };
    let read = |name| -> Result<Coef> {
        let value = attr::get(c, value, name)?;
        if let Some((domain, coef)) = super::sparse_element_general14::snapshot(c, &value)? {
            return crate::elements::convert_from(
                c,
                &Value::element(&domain, coef),
                &Dom::Poly(ring.clone()),
                &domain,
            );
        }
        crate::elements::convert(c, &value, &Dom::Poly(ring.clone()))
    };
    let numer = read("numer")?;
    let denom = read("denom")?;
    let coef = match (numer, denom) {
        (Coef::Poly(n), Coef::Poly(d)) => {
            Coef::Frac(Arc::new(SFrac::raw(n.as_ref().clone(), d.as_ref().clone())))
        }
        (n, d) => {
            let wide = |p| match p {
                Coef::Poly(p) => Ok(BigPoly::from_small(&p)),
                Coef::BigPoly(p) => Ok(p.as_ref().clone()),
                _ => Err(bela_core::Error::Type(
                    "expected polynomial numerator and denominator".into(),
                )),
            };
            Coef::BigFrac(Arc::new(BigFrac::raw(wide(n)?, wide(d)?)))
        }
    };
    Ok(Some(Value::Elem(Arc::new(crate::Element {
        rational_source: Default::default(),
        parent: owner,
        dom: Dom::Frac(ring),
        coef,
    }))))
}

/// `raw_new(f, numer, denom=None)`
pub static FRACELEMENT_RAW_NEW: Op = Op::method(
    "FracElement.raw_new",
    "sympy.polys.fields.FracElement.raw_new",
    "FracElement",
    &[
        pos("f", Ty::Any),
        pos("numer", Ty::Any),
        opt("denom", Ty::Any, Lit::None),
    ],
    Ty::Any,
    fracelement_raw_new,
)
.borrow_objects();

pub fn fracelement_raw_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let class = attr::get(c, &this, "__class__")?;
    let field = attr::get(c, &this, "field")?;
    crate::object::base::construct(c, &class, vec![field, a.value(1), a.value(2)], vec![])
}

/// `new(f, numer, denom)`
pub static FRACELEMENT_NEW: Op = Op::method(
    "FracElement.new",
    "sympy.polys.fields.FracElement.new",
    "FracElement",
    &[
        pos("f", Ty::Any),
        pos("numer", Ty::Any),
        pos("denom", Ty::Any),
    ],
    Ty::Any,
    fracelement_new,
)
.borrow_objects();

pub fn fracelement_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let constructor = attr::get(c, &this, "raw_new")?;
    let pair = attr::call(c, &a.value(1), "cancel", vec![a.value(2)])?;
    crate::object::base::construct(
        c,
        &constructor,
        crate::object::iter::items(c, &pair)?,
        vec![],
    )
}

/// `copy(self)`
pub static FRACELEMENT_COPY: Op = Op::method(
    "FracElement.copy",
    "sympy.polys.fields.FracElement.copy",
    "FracElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fracelement_copy,
)
.borrow_objects();

pub fn fracelement_copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let constructor = attr::get(c, &this, "raw_new")?;
    let numer = attr::call(c, &attr::get(c, &this, "numer")?, "copy", vec![])?;
    let denom = attr::call(c, &attr::get(c, &this, "denom")?, "copy", vec![])?;
    crate::object::base::construct(c, &constructor, vec![numer, denom], vec![])
}

/// `__getnewargs__(self)`
pub static FRACELEMENT_DUNDER_GETNEWARGS: Op = Op::method(
    "FracElement.__getnewargs__",
    "sympy.polys.fields.FracElement.__getnewargs__",
    "FracElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fracelement_dunder_getnewargs,
)
.borrow_objects();

pub fn fracelement_dunder_getnewargs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = super::fraction_views60::source_owner(c, a.value(0))?;
    Ok(Value::Tuple(vec![
        attr::get(c, &this, "field")?,
        attr::get(c, &this, "numer")?,
        attr::get(c, &this, "denom")?,
    ]))
}

/// `to_poly(f)`
pub static FRACELEMENT_TO_POLY: Op = Op::method(
    "FracElement.to_poly",
    "sympy.polys.fields.FracElement.to_poly",
    "FracElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    fracelement_to_poly,
)
.borrow_objects();

pub fn fracelement_to_poly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let denom = attr::get(c, &this, "denom")?;
    if c.host.truthy(&crate::object::compare::rich_not_equal(
        c,
        &denom,
        &Value::int(1),
    )?)? {
        return Err(bela_core::Error::InvalidArgument("f.denom should be 1".into()).into());
    }
    attr::get(c, &this, "numer")
}

/// `parent(self)`
pub static FRACELEMENT_PARENT: Op = Op::method(
    "FracElement.parent",
    "sympy.polys.fields.FracElement.parent",
    "FracElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fracelement_parent,
)
.borrow_objects();

pub fn fracelement_parent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(c, &attr::get(c, &a.value(0), "field")?, "to_domain", vec![])
}

/// `__bool__(f)`
pub static FRACELEMENT_DUNDER_BOOL: Op = Op::method(
    "FracElement.__bool__",
    "sympy.polys.fields.FracElement.__bool__",
    "FracElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    fracelement_dunder_bool,
)
.borrow_objects();

pub fn fracelement_dunder_bool(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function =
        crate::object::base::global_value(c, "sympy.polys.fields", "bool", Value::Builtin("bool"))?;
    let numer = attr::get(c, &a.value(0), "numer")?;
    if matches!(function, Value::Builtin("bool")) {
        Ok(Value::Bool(c.host.truthy(&numer)?))
    } else {
        crate::object::base::construct(c, &function, vec![numer], vec![])
    }
}

/// `sort_key(self)`
pub static FRACELEMENT_SORT_KEY: Op = Op::method(
    "FracElement.sort_key",
    "sympy.polys.fields.FracElement.sort_key",
    "FracElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fracelement_sort_key,
)
.borrow_objects();

pub fn fracelement_sort_key(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = super::fraction_views60::source_owner(c, a.value(0))?;
    let denom = super::sparse_element_general14::source_owner(c, attr::get(c, &this, "denom")?)?;
    let denom = attr::call(c, &denom, "sort_key", vec![])?;
    let numer = super::sparse_element_general14::source_owner(c, attr::get(c, &this, "numer")?)?;
    let numer = attr::call(c, &numer, "sort_key", vec![])?;
    Ok(Value::Tuple(vec![denom, numer]))
}

/// `_cmp(f1, f2, op)`
pub static FRACELEMENT_CMP: Op = Op::method(
    "FracElement._cmp",
    "sympy.polys.fields.FracElement._cmp",
    "FracElement",
    &[pos("f1", Ty::Any), pos("f2", Ty::Any), pos("op", Ty::Any)],
    Ty::Any,
    fracelement_cmp,
)
.borrow_objects();

pub fn fracelement_cmp(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = super::fraction_views60::source_owner(c, a.value(0))?;
    let other = super::fraction_views60::source_owner(c, a.value(1))?;
    let field = attr::get(c, &this, "field")?;
    if !c
        .host
        .truthy(&attr::call(c, &field, "is_element", vec![other.clone()])?)?
    {
        return Ok(Value::NotImplemented);
    }
    let left = attr::call(c, &this, "sort_key", vec![])?;
    let right = attr::call(c, &other, "sort_key", vec![])?;
    crate::object::base::construct(c, &a.value(2), vec![left, right], vec![])
}

/// `__lt__(f1, f2)`
pub static FRACELEMENT_DUNDER_LT: Op = Op::method(
    "FracElement.__lt__",
    "sympy.polys.fields.FracElement.__lt__",
    "FracElement",
    &[pos("f1", Ty::Any), pos("f2", Ty::Any)],
    Ty::Any,
    fracelement_dunder_lt,
)
.borrow_objects();

pub fn fracelement_dunder_lt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    relation(c, a, "sympy.polys.fields", "lt", &SOURCE_LT)
}

/// `__le__(f1, f2)`
pub static FRACELEMENT_DUNDER_LE: Op = Op::method(
    "FracElement.__le__",
    "sympy.polys.fields.FracElement.__le__",
    "FracElement",
    &[pos("f1", Ty::Any), pos("f2", Ty::Any)],
    Ty::Any,
    fracelement_dunder_le,
)
.borrow_objects();

pub fn fracelement_dunder_le(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    relation(c, a, "sympy.polys.fields", "le", &SOURCE_LE)
}

/// `__gt__(f1, f2)`
pub static FRACELEMENT_DUNDER_GT: Op = Op::method(
    "FracElement.__gt__",
    "sympy.polys.fields.FracElement.__gt__",
    "FracElement",
    &[pos("f1", Ty::Any), pos("f2", Ty::Any)],
    Ty::Any,
    fracelement_dunder_gt,
)
.borrow_objects();

pub fn fracelement_dunder_gt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    relation(c, a, "sympy.polys.fields", "gt", &SOURCE_GT)
}

/// `__ge__(f1, f2)`
pub static FRACELEMENT_DUNDER_GE: Op = Op::method(
    "FracElement.__ge__",
    "sympy.polys.fields.FracElement.__ge__",
    "FracElement",
    &[pos("f1", Ty::Any), pos("f2", Ty::Any)],
    Ty::Any,
    fracelement_dunder_ge,
)
.borrow_objects();

pub fn fracelement_dunder_ge(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    relation(c, a, "sympy.polys.fields", "ge", &SOURCE_GE)
}

/// `__pos__(f)`
pub static FRACELEMENT_DUNDER_POS: Op = Op::method(
    "FracElement.__pos__",
    "sympy.polys.fields.FracElement.__pos__",
    "FracElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    fracelement_dunder_pos,
)
.borrow_objects();

pub fn fracelement_dunder_pos(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let function = attr::get(c, &this, "raw_new")?;
    let numer = attr::get(c, &this, "numer")?;
    let denom = attr::get(c, &this, "denom")?;
    crate::object::base::construct(c, &function, vec![numer, denom], vec![])
}

pub static FRACELEMENT_DUNDER_EQ: Op = Op::method(
    "FracElement.__eq__",
    "sympy.polys.fields.FracElement.__eq__",
    "FracElement",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    |c, a| {
        use crate::object::{base, compare};
        let this = super::fraction_views60::source_owner(c, a.value(0))?;
        let other = a.value(1);
        let test = base::global_value(
            c,
            "sympy.polys.fields",
            "isinstance",
            Value::Builtin("isinstance"),
        )?;
        let class = base::global_value(
            c,
            "sympy.polys.fields",
            "FracElement",
            Value::ClassIdentity(CLASS.identity()),
        )?;
        let fraction = if matches!(test, Value::Builtin("isinstance")) {
            c.host.instance_of(&other, &class)?
        } else {
            c.host.truthy(&base::construct(
                c,
                &test,
                vec![other.clone(), class],
                vec![],
            )?)?
        };
        let same_field = fraction
            && c.host.truthy(&compare::rich_equal(
                c,
                &attr::get(c, &this, "field")?,
                &attr::get(c, &other, "field")?,
            )?)?;
        let numerator = compare::rich_equal(
            c,
            &attr::get(c, &this, "numer")?,
            &if same_field {
                attr::get(c, &other, "numer")?
            } else {
                other.clone()
            },
        )?;
        if !c.host.truthy(&numerator)? {
            return Ok(numerator);
        }
        let denominator = attr::get(c, &this, "denom")?;
        let other_denominator = if same_field {
            attr::get(c, &other, "denom")?
        } else {
            attr::get(
                c,
                &attr::get(c, &attr::get(c, &this, "field")?, "ring")?,
                "one",
            )?
        };
        compare::rich_equal(c, &denominator, &other_denominator)
    },
)
.borrow_objects();
pub static FRACELEMENT_DUNDER_NE: Op = Op::method(
    "FracElement.__ne__",
    "sympy.polys.fields.FracElement.__ne__",
    "FracElement",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(!c.host.truthy(
            &crate::object::compare::rich_equal(c, &a.value(0), &a.value(1))?,
        )?))
    },
)
.borrow_objects();

/// Source power keeps raw_new bound before either operand is evaluated.
/// In the inverse branch the two unary negations are separate protocol calls.
pub static FRACELEMENT_DUNDER_POW: Op = Op::method(
    "FracElement.__pow__",
    "sympy.polys.fields.FracElement.__pow__",
    "FracElement",
    &[pos("f", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = super::fraction_views60::source_owner(c, a.value(0))?;
        let exponent = a.value(1);
        let inverse = !c
            .host
            .truthy(&c.host.rich_compare(">=", &exponent, &Value::int(0))?)?;
        if inverse && !c.host.truthy(&this)? {
            return Err(bela_core::Error::ZeroDivision(String::new()).into());
        }
        attr::call_lazy(c, &this, "raw_new", || {
            let numerator = fraction_power_operand(
                c,
                &this,
                if inverse { "denom" } else { "numer" },
                &exponent,
                inverse,
            )?;
            let denominator = fraction_power_operand(
                c,
                &this,
                if inverse { "numer" } else { "denom" },
                &exponent,
                inverse,
            )?;
            Ok(vec![numerator, denominator])
        })
    },
)
.borrow_objects();

fn fraction_power_operand(
    c: &Ctx<'_>,
    this: &Value,
    name: &str,
    exponent: &Value,
    inverse: bool,
) -> Result<Value> {
    let operand = attr::get(c, this, name)?;
    let exponent = if inverse {
        crate::raw_ops::negate(c, exponent)?
    } else {
        exponent.clone()
    };
    if let Some(value) = crate::object::slot::binary(c, "**", &operand, &exponent)? {
        return Ok(value);
    }
    c.host
        .binary_object("**", &operand, &exponent)?
        .ok_or_else(|| {
            bela_core::Error::Type(format!(
                "unsupported operand type(s) for **: '{}' and '{}'",
                c.host.type_name(&operand),
                c.host.type_name(&exponent),
            ))
            .into()
        })
}

// The imported operator functions are ordinary callable values, not names
// interpreted by _cmp. Rebindings and explicitly passed comparison functions
// must remain observable.
macro_rules! source_relation {
    ($id:ident,$name:literal,$operator:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("operator.", $name),
            &[
                pos("captures", Ty::Any),
                pos("a", Ty::Any),
                pos("b", Ty::Any),
            ],
            Ty::Any,
            |c, a| c.host.rich_compare($operator, &a.value(1), &a.value(2)),
        );
    };
}
source_relation!(SOURCE_LT, "lt", "<");
source_relation!(SOURCE_LE, "le", "<=");
source_relation!(SOURCE_GT, "gt", ">");
source_relation!(SOURCE_GE, "ge", ">=");
pub fn relation(
    c: &Ctx<'_>,
    a: &Args,
    module: &'static str,
    name: &'static str,
    op: &'static Op,
) -> Result<Value> {
    let this = super::fraction_views60::source_owner(c, a.value(0))?;
    let method = attr::get(c, &this, "_cmp")?;
    let native = crate::object::callable::function(crate::object::callable::Function {
        op,
        captures: Value::None,
        capture_names: &[],
        defaults: vec![],
        name,
        qualname: name,
        module: "operator",
    });
    let function = crate::object::base::global_value(c, module, name, native)?;
    crate::object::base::construct(c, &method, vec![a.value(1), function], vec![])
}

/// `__hash__(self)`
pub static FRACELEMENT_DUNDER_HASH: Op = Op::method(
    "FracElement.__hash__",
    "sympy.polys.fields.FracElement.__hash__",
    "FracElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fracelement_dunder_hash,
)
.borrow_objects();

pub fn fracelement_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    HASH_PROGRAM.run(c, &[a.value(0)])
}

static HASH_PROGRAM: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 1,
        locals: 1,
        body: &[
            S::Assign(0, E::Attribute(&E::Argument(0), "_hash")),
            S::ReturnIfNotNone(E::Local(0)),
            S::Assign(
                0,
                E::Call(
                    &E::Global("sympy.polys.fields", "hash", "hash"),
                    &[E::Tuple(&[
                        E::Attribute(&E::Argument(0), "field"),
                        E::Attribute(&E::Argument(0), "numer"),
                        E::Attribute(&E::Argument(0), "denom"),
                    ])],
                ),
            ),
            S::SetAttribute(E::Argument(0), "_hash", E::Local(0)),
            S::Return(E::Local(0)),
        ],
    }
};

pub static ATTRS: crate::object::class::ClassAttrs = crate::object::class::ClassAttrs {
    class: &CLASS,
    attrs: &[("_hash", || Value::None)],
};
crate::register_class_attrs! { ATTRS, }

crate::register_ops! {
    FRACELEMENT_DUNDER_INIT, FRACELEMENT_RAW_NEW, FRACELEMENT_NEW, FRACELEMENT_DUNDER_EQ, FRACELEMENT_DUNDER_NE, FRACELEMENT_DUNDER_POW,
}
