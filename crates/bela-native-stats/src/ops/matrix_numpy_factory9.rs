//! The source's empty NumPy matrix-sampler factory, on the general model.
//! Scaffolded by `just new-op --class SampleMatrixNumpy`.
use crate::object::{attr, class::ClassSpec, dict, slot};
use crate::op::{Lit, opt, pos};
use crate::{Ctx, Op, Result, Ty, Value};

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.stats.matrix_distributions.SampleMatrixNumpy",
    name: "SampleMatrixNumpy",
    module: "sympy.stats.matrix_distributions",
    properties: &[],
    methods: &[
        &SAMPLEMATRIXNUMPY_DUNDER_NEW,
        &SAMPLEMATRIXNUMPY_SAMPLE_NUMPY,
    ],
};
crate::register_classes! { CLASS, }
crate::register_ops! { SAMPLEMATRIXNUMPY_DUNDER_NEW, SAMPLEMATRIXNUMPY_SAMPLE_NUMPY, }

pub static SAMPLEMATRIXNUMPY_DUNDER_NEW: Op = Op::method(
    "SampleMatrixNumpy.__new__",
    "sympy.stats.matrix_distributions.SampleMatrixNumpy.__new__",
    "SampleMatrixNumpy",
    &[
        pos("cls", Ty::Any),
        pos("dist", Ty::Any),
        pos("size", Ty::Any),
        opt("seed", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        attr::call(
            c,
            &a.value(0),
            "_sample_numpy",
            vec![a.value(1), a.value(2), a.value(3)],
        )
    },
)
.staticmethod()
.borrow_objects();

pub static SAMPLEMATRIXNUMPY_SAMPLE_NUMPY: Op = Op::method(
    "SampleMatrixNumpy._sample_numpy",
    "sympy.stats.matrix_distributions.SampleMatrixNumpy._sample_numpy",
    "SampleMatrixNumpy",
    &[
        pos("cls", Ty::Any),
        pos("dist", Ty::Any),
        pos("size", Ty::Any),
        pos("seed", Ty::Any),
    ],
    Ty::Any,
    |c, a| empty_table_lookup(c, &a.value(1)),
)
.classmethod()
.borrow_objects();

pub fn empty_table_lookup(c: &Ctx<'_>, dist: &Value) -> Result<Value> {
    let numpy_rv_map = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let _sample_shape = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let dist_list = attr::call(c, &numpy_rv_map, "keys", vec![])?;
    let class = attr::get(c, dist, "__class__")?;
    let name = attr::get(c, &class, "__name__")?;
    // Membership still hashes the key (and can raise), even though the
    // source's literal sampler dictionary has no entries. There is no import,
    // size conversion or seed inspection on any reachable source path.
    slot::contains(c, &dist_list, &name)?;
    Ok(Value::None)
}
