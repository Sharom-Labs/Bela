//! `VectorKind.__new__` (object-N's G28 proof): its source default
//! `element_kind=NumberKind` is the object captured when the class is
//! defined (`Lit::Captured`), so `VectorKind().element_kind is` that
//! default and the signature shows it.
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};

crate::register_ops! { VECTOR_KIND_DUNDER_NEW, }

pub static VECTOR_KIND_DUNDER_NEW: Op = Op::method(
    "VectorKind.__new__",
    "sympy.vector.kind.VectorKind.__new__",
    "VectorKind",
    &[
        pos("cls", Ty::Any),
        opt(
            "element_kind",
            Ty::Any,
            Lit::Captured("sympy.vector.kind", "NumberKind"),
        ),
    ],
    Ty::Any,
    vector_kind_new,
)
.staticmethod()
.borrow_objects();

/// `obj = super().__new__(cls, element_kind)` (`Kind.__new__`, which
/// caches by class and arguments), then `obj.element_kind = element_kind`.
fn vector_kind_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let element_kind = a.value(1);
    let obj = base::call_on_class(
        c,
        base::Base::Named("sympy.core.kind", "Kind"),
        "__new__",
        vec![a.value(0), element_kind.clone()],
        vec![],
    )?;
    attr::set(c, &obj, "element_kind", element_kind)?;
    Ok(obj)
}
