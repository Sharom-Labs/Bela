//! Actual inherited builtin descriptors used by source dict subclasses.
//! Container behavior stays in the shared builtin implementation.
use crate::object::{base, class::ClassSpec};
use crate::op::{Op, Ty, posonly, varargs, varkw};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static CLASS: ClassSpec = ClassSpec {
    key: "builtins.dict",
    name: "dict",
    module: "builtins",
    properties: &[],
    methods: &[&GET],
};
static GET: Op = Op::function(
    "_dict.get",
    "sympy_bela._runtime.get",
    &[
        posonly("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    get,
)
.borrow_objects()
.published_signature("(self, key, default=None, /)");
crate::register_ops! { GET }
/// PRIVATE_FUNCTIONS: bind the actual inherited dict.get descriptor; no
/// polynomial representation, field projection or alternate lookup behavior.
fn get(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    base::call_on_class(
        c,
        base::Base::Named("builtins", "dict"),
        "get",
        std::iter::once(a.value(0))
            .chain(a.varargs.iter().cloned())
            .collect(),
        a.varkw.clone(),
    )
}
