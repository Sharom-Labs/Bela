//! Printable inheritance prerequisite for staged general sparse owners.
//! Scaffolded with `just new-op --class sympy.printing.defaults.Printable`.
//! These inherited bodies are not extra claimed public/table operations.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{
    base,
    class::{ClassSpec, Layout, Shape},
};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static PRINTABLE_DUNDER_STR: Op = Op::method(
    "Printable.__str__",
    "sympy.printing.defaults.Printable.__str__",
    "Printable",
    &[pos("self", Ty::Any)],
    Ty::Any,
    printable_dunder_str,
)
.borrow_objects();
pub static PRINTABLE_DUNDER_REPR: Op = Op::method(
    "Printable.__repr__",
    "sympy.printing.defaults.Printable.__repr__",
    "Printable",
    &[pos("self", Ty::Any)],
    Ty::Any,
    printable_dunder_str,
)
.borrow_objects();
pub fn printable_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let function = base::global_value(c, "sympy.printing.str", "sstr", Value::Builtin("sstr"))?;
    let settings = vec![("order".into(), Value::None)];
    if !matches!(function, Value::Builtin("sstr")) {
        return base::construct(c, &function, vec![value], settings);
    }
    // Use the existing mathematical printer on a transient leaf projection;
    // never retain a second coefficient store on a source instance.
    let value = match crate::elements::element_of(c, &value)? {
        Some((domain, coefficient)) => Value::element(&domain, coefficient),
        None => value,
    };
    let op = crate::find("sstr").expect("shared sstr operation");
    op.run(c, &crate::bind(op, vec![value], settings)?)
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.printing.defaults.Printable",
    name: "Printable",
    module: "sympy.printing.defaults",
    properties: &[],
    methods: &[&PRINTABLE_DUNDER_STR, &PRINTABLE_DUNDER_REPR],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Slots {
        names: &[],
        dict: false,
    },
    mro: &[],
};
crate::register_shapes! { SHAPE, }
