//! `sympy.algebras.quaternion.Quaternion` as a Basic-backed class on the
//! generic object model (`Layout::BasicBacked`): each instance owns its
//! `__dict__` (`_real_field`, `_norm`) and points at an interned node of
//! its four components, so two equal quaternions are equal and hash alike
//! but keep separate norms. `set_norm` follows SymPy's source.
use crate::object::attr;
use crate::object::base;
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Op, Value};
#[allow(unused_imports)]
use bela_algebras::prelude::*;

crate::register_ops! { QUATERNION_SET_NORM, CHECK_NORM, QUATERNION_NEW, }
crate::register_classes! { QUATERNION, }
crate::register_shapes! { QUATERNION_SHAPE, }
crate::register_class_attrs! { QUATERNION_ATTRS, }

/// SymPy's class-body attributes (`_op_priority = 11.0`,
/// `is_commutative = False`).
static QUATERNION_ATTRS: ClassAttrs = ClassAttrs {
    class: &QUATERNION,
    attrs: &[
        ("_op_priority", || Value::Float(11.0)),
        ("is_commutative", || Value::Bool(false)),
    ],
};

pub static QUATERNION: ClassSpec = ClassSpec {
    key: "sympy.algebras.quaternion.Quaternion",
    name: "Quaternion",
    module: "sympy.algebras.quaternion",
    properties: &[
        Property {
            name: "real_field",
            get: |c, this| attr::get(c, this, "_real_field"),
            set: None,
        },
        Property {
            name: "a",
            get: |c, this| {
                let args = attr::get(c, this, "args")?;
                crate::object::slot::get_item(c, &args, &Value::int(0))
            },
            set: None,
        },
        Property {
            name: "b",
            get: |c, this| {
                let args = attr::get(c, this, "args")?;
                crate::object::slot::get_item(c, &args, &Value::int(1))
            },
            set: None,
        },
        Property {
            name: "c",
            get: |c, this| {
                let args = attr::get(c, this, "args")?;
                crate::object::slot::get_item(c, &args, &Value::int(2))
            },
            set: None,
        },
        Property {
            name: "d",
            get: |c, this| {
                let args = attr::get(c, this, "args")?;
                crate::object::slot::get_item(c, &args, &Value::int(3))
            },
            set: None,
        },
    ],
    methods: &[
        &super::quaternion_euler_projection::QUATERNION_TO_EULER,
        &super::quaternion_euler::QUATERNION_FROM_EULER,
        &super::quaternion_axis_projection::QUATERNION_TO_AXIS_ANGLE,
        &super::quaternion_wrappers11::QUATERNION_STR,
        &super::quaternion_wrappers11::QUATERNION_REPR,
        &QUATERNION_SET_NORM,
        &QUATERNION_NEW,
        &super::quaternion_more15::QUATERNION_INTEGRATE,
        &super::quaternion_exp18::QUATERNION_EXP,
        &super::quaternion_log19::QUATERNION_LOG,
        &super::quaternion_wrappers11::QUATERNION_SCALAR_PART,
        &super::quaternion_wrappers11::QUATERNION_VECTOR_PART,
        &super::quaternion_wrappers11::QUATERNION_NORM,
        &super::quaternion_normalize::QUATERNION_NORMALIZE,
        &super::quaternion_add::QUATERNION_ADD,
        &super::quaternion_mul::QUATERNION_MUL,
        &super::quaternion_vectors::QUATERNION_VECTOR_COPLANAR,
        &super::quaternion_vectors::QUATERNION_PARALLEL,
        &super::quaternion_vectors::QUATERNION_ORTHOGONAL,
        &super::quaternion_power::QUATERNION_POW,
        &super::quaternion_power::QUATERNION_INVERSE,
        &super::quaternion_power::QUATERNION_EVAL_CONJUGATE,
        &super::quaternion_mul::QUATERNION_GENERIC_MUL,
        &super::quaternion_wrappers11::QUATERNION_IS_PURE,
        &super::quaternion_wrappers11::QUATERNION_IS_ZERO_QUATERNION,
        &super::quaternion_wrappers11::QUATERNION_ANGLE,
        &super::quaternion_wrappers11::QUATERNION_MENSOR,
        &super::quaternion_wrappers11::QUATERNION_TO_MATRIX,
        &super::quaternion_rotation::QUATERNION_TO_ROTATION_MATRIX,
        &super::quaternion_wrappers11::QUATERNION_FROM_MATRIX,
        &super::quaternion_axis_angle::QUATERNION_FROM_AXIS_ANGLE,
        &super::quaternion_axis::QUATERNION_AXIS,
        &super::quaternion_arc::QUATERNION_ARC_COPLANAR,
    ],
};

static QUATERNION_SHAPE: Shape = Shape {
    class: &QUATERNION,
    mro: &[],
    layout: Layout::BasicBacked,
};

/// `set_norm(self, norm)`: `norm = sympify(norm)`;
/// `_check_norm(self.args, norm)`; `self._norm = norm`.
pub static QUATERNION_SET_NORM: Op = Op::method(
    "Quaternion.set_norm",
    "sympy.algebras.quaternion.Quaternion.set_norm",
    "Quaternion",
    &[pos("self", Ty::Any), pos("norm", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let given = a.value(1);
        // `sympify(None)` is None.
        let norm = if given.is_none() || c.host.same_object(&given, &Value::None) {
            Value::None
        } else {
            c.host.sympify(c.core, &given)?
        };
        // `_check_norm(self.args, norm)`: the module's live helper (the
        // shared kernel unless it was replaced).
        let args = attr::get(c, &this, "args")?;
        base::call_helper(
            c,
            QUATERNION.module,
            "_check_norm",
            vec![args, norm.clone()],
            |c, a| check_norm(c, &a[0], &a[1]),
        )?;
        attr::set(c, &this, "_norm", norm)?;
        Ok(Value::None)
    },
)
.borrow_objects();

/// SymPy's `_check_norm(elements, norm)`: the norm-only check.
fn check_norm(c: &crate::Ctx<'_>, elements: &Value, norm: &Value) -> crate::Result<Value> {
    let elements = c
        .host
        .tuple_items(&c.host.tuple_value(elements)?)?
        .iter()
        .map(|v| c.host.convert(c.core, v))
        .collect::<crate::Result<Vec<_>>>()?;
    let norm = match norm {
        Value::None => None,
        v if c.host.same_object(v, &Value::None) => None,
        v => Some(c.host.convert(c.core, v)?),
    };
    c.core.check_norm(&elements, norm.as_ref())?;
    Ok(Value::None)
}

/// `sympy.algebras.quaternion._check_norm`.
pub static CHECK_NORM: Op = Op::function(
    "_check_norm",
    "sympy.algebras.quaternion._check_norm",
    &[pos("elements", Ty::Any), pos("norm", Ty::Any)],
    Ty::Any,
    |c, a| check_norm(c, &a.value(0), &a.value(1)),
)
.borrow_objects();

/// `Quaternion.__new__(cls, a=0, b=0, c=0, d=0, real_field=True,
/// norm=None)` for native construction (and native copies, which call
/// `cls.__new__(cls, *args)`). Its receiver name keeps it off the Python
/// class, whose own `__new__` serves Python callers.
pub static QUATERNION_NEW: Op = Op::method(
    "Quaternion.__new__",
    "sympy.algebras.quaternion.Quaternion.__new__",
    "_QuaternionNativeConstruction",
    &[
        pos("cls", Ty::Any),
        opt("a", Ty::Any, Lit::Int(0)),
        opt("b", Ty::Any, Lit::Int(0)),
        opt("c", Ty::Any, Lit::Int(0)),
        opt("d", Ty::Any, Lit::Int(0)),
        opt("real_field", Ty::Any, Lit::Bool(true)),
        opt("norm", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let Value::ClassIdentity(class) = a.value(0) else {
            return Err(
                bela_core::Error::Type("Quaternion.__new__(X): X is not a class".into()).into(),
            );
        };
        // `a, b, c, d = map(sympify, (a, b, c, d))`; the commutativity check.
        let parts = (1..=4)
            .map(|i| {
                let value = c.host.sympify(c.core, &a.value(i))?;
                super::quaternion_wrappers11::math_argument(c, value)
            })
            .collect::<crate::Result<Vec<_>>>()?;
        let exprs = parts
            .iter()
            .map(|v| c.host.convert(c.core, v))
            .collect::<crate::Result<Vec<_>>>()?;
        if exprs.iter().any(|e| {
            bela_core::assume::ask(e, bela_core::assume::Fact::Commutative) == Some(false)
        }) {
            return Err(bela_core::Error::InvalidArgument(
                "arguments have to be commutative".into(),
            )
            .into());
        }
        // `obj = super().__new__(cls, a, b, c, d)` (Basic.__new__).
        let obj = crate::object::class::basic_new(c, &QUATERNION, &class, &parts)?;
        attr::set(c, &obj, "_real_field", a.value(5))?;
        attr::call(c, &obj, "set_norm", vec![a.value(6)])?;
        Ok(obj)
    },
)
.borrow_objects();
