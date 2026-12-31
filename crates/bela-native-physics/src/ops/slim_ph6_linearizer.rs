//! Linearizer initialization and setup over the existing engine algorithms.
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::slim_ph6_util::*;
use crate::{Args, Ctx, NativeError, Result, Value};
use bela_core::matrix_data::Matrix;
use bela_physics::mechanics::linearize as lin;

const INPUTS: [&str; 15] = [
    "f_0", "f_1", "f_2", "f_3", "f_4", "f_c", "f_v", "f_a", "q", "u", "_qd", "_ud", "_qd_dup", "r",
    "lams",
];
fn dims(c: &Ctx<'_>, t: &Value) -> Result<lin::Dims> {
    let d = attr::get(c, t, "_dims")?;
    let g = |i| c.index(&item(c, &d, i)?, "dimension");
    Ok(lin::Dims {
        l: g(0)?,
        m: g(1)?,
        n: g(2)?,
        o: g(3)?,
        s: g(4)?,
        k: g(5)?,
    })
}
fn mat(c: &Ctx<'_>, t: &Value, name: &str) -> Result<Matrix> {
    engine_matrix(c, &attr::get(c, t, name)?)
}
fn opt_mat(c: &Ctx<'_>, t: &Value, name: &str) -> Result<Option<Matrix>> {
    let v = attr::get(c, t, name)?;
    if crate::ops::slim_ph5_body::none(c, &v) {
        Ok(None)
    } else {
        engine_matrix(c, &v).map(Some)
    }
}
struct Inputs {
    m: Vec<Matrix>,
}
impl Inputs {
    fn of(c: &Ctx<'_>, t: &Value) -> Result<Self> {
        Ok(Self {
            m: INPUTS.iter().map(|n| mat(c, t, n)).collect::<Result<_>>()?,
        })
    }
    fn view(&self) -> lin::System<'_> {
        let m = &self.m;
        lin::System {
            f_0: &m[0],
            f_1: &m[1],
            f_2: &m[2],
            f_3: &m[3],
            f_4: &m[4],
            f_c: &m[5],
            f_v: &m[6],
            f_a: &m[7],
            q: &m[8],
            u: &m[9],
            qd: &m[10],
            ud: &m[11],
            qd_dup: &m[12],
            r: &m[13],
            lams: &m[14],
        }
    }
}
struct SourceLinear<'a, 'h> {
    c: &'a Ctx<'h>,
    this: Value,
}
impl lin::Linear for SourceLinear<'_, '_> {
    type Err = NativeError;
    fn solve(&mut self, a: &Matrix, b: &Matrix) -> Result<Matrix> {
        let f = attr::get(self.c, &self.this, "linear_solver")?;
        let r = base::construct(
            self.c,
            &f,
            vec![py_matrix(self.c, a.clone())?, py_matrix(self.c, b.clone())?],
            vec![],
        )?;
        engine_matrix(self.c, &r)
    }
    fn msubs(&mut self, m: &Matrix) -> Result<Matrix> {
        let point = new_dict(self.c)?;
        let r = function(self.c, "msubs", vec![py_matrix(self.c, m.clone())?, point])?;
        engine_matrix(self.c, &r)
    }
    fn simplify(&mut self, m: &Matrix) -> Result<Matrix> {
        let value = py_matrix(self.c, m.clone())?;
        bela_core::ext::simplify::for_engine(|| attr::call(self.c, &value, "simplify", vec![]))?;
        engine_matrix(self.c, &value)
    }
}
fn initialize(c: &Ctx<'_>, this: &Value, values: &Value, linear_solver: &Value) -> Result<Value> {
    attr::set(c, this, "linear_solver", solver(c, linear_solver)?)?;
    for (i, name) in INPUTS[..10].iter().enumerate() {
        attr::set(c, this, name, matrix(c, &item(c, values, i)?)?)?;
    }
    for (i, name) in ["q_i", "q_d", "u_i", "u_d", "r", "lams"]
        .into_iter()
        .enumerate()
    {
        attr::set(c, this, name, optional(c, &item(c, values, i + 10)?)?)?;
    }
    let t = c.sympify_expr(&time(c)?)?;
    let (qd, ud, dup) =
        lin::time_derivatives(c.core, &mat(c, this, "q")?, &mat(c, this, "u")?, &t)?;
    attr::set(c, this, "_qd", py_matrix(c, qd)?)?;
    attr::set(c, this, "_ud", py_matrix(c, ud)?)?;
    attr::set(c, this, "_qd_dup", py_matrix(c, dup)?)?;
    let factory = base::global_value(c, "collections", "namedtuple", Value::Builtin("_ph6_dims"))?;
    let cls = if matches!(factory, Value::Builtin("_ph6_dims")) {
        Value::ClassIdentity(DIMS.identity())
    } else {
        base::construct(
            c,
            &factory,
            vec![
                Value::str("dims"),
                Value::List(
                    ["l", "m", "n", "o", "s", "k"]
                        .into_iter()
                        .map(Value::str)
                        .collect(),
                ),
            ],
            vec![],
        )?
    };
    let mut dimensions = vec![];
    for name in ["f_c", "f_v", "q", "u", "r", "lams"] {
        dimensions.push(Value::int(
            crate::object::slot::len(c, &attr::get(c, this, name)?)? as i64,
        ));
    }
    attr::set(
        c,
        this,
        "_dims",
        base::construct(c, &cls, dimensions, vec![])?,
    )?;
    for name in [
        "_Pq", "_Pqi", "_Pqd", "_Pu", "_Pui", "_Pud", "_C_0", "_C_1", "_C_2", "perm_mat",
    ] {
        attr::set(c, this, name, Value::None)?;
    }
    attr::set(c, this, "_setup_done", Value::Bool(false))?;
    Ok(Value::None)
}
fn store(c: &Ctx<'_>, t: &Value, name: &str, m: Option<Matrix>) -> Result<()> {
    attr::set(
        c,
        t,
        name,
        match m {
            Some(m) => py_matrix(c, m)?,
            None => Value::None,
        },
    )
}
fn setup(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    for name in [
        "_form_permutation_matrices",
        "_form_block_matrices",
        "_form_coefficient_matrices",
    ] {
        attr::call(c, &t, name, vec![])?;
    }
    attr::set(c, &t, "_setup_done", Value::Bool(true))?;
    Ok(Value::None)
}
fn permutations(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    let d = dims(c, &t)?;
    let m = ["q", "q_i", "q_d", "u", "u_i", "u_d"]
        .iter()
        .map(|n| mat(c, &t, n))
        .collect::<Result<Vec<_>>>()?;
    let mut out = lin::Perms {
        pqi: opt_mat(c, &t, "_Pqi")?,
        pui: opt_mat(c, &t, "_Pui")?,
        ..Default::default()
    };
    let r = lin::permutations(
        c.core,
        d,
        lin::Partition {
            all: &m[0],
            ind: &m[1],
            dep: &m[2],
        },
        lin::Partition {
            all: &m[3],
            ind: &m[4],
            dep: &m[5],
        },
        &mut out,
    );
    for (name, v) in [
        ("_Pq", out.pq),
        ("_Pqi", out.pqi),
        ("_Pqd", out.pqd),
        ("_Pu", out.pu),
        ("_Pui", out.pui),
        ("_Pud", out.pud),
    ] {
        if v.is_some() {
            store(c, &t, name, v)?;
        }
    }
    r?;
    store(c, &t, "perm_mat", out.perm_mat)?;
    Ok(Value::None)
}
fn blocks(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    let d = dims(c, &t)?;
    let inputs = Inputs::of(c, &t)?;
    let mut out = Vec::with_capacity(lin::BLOCK_NAMES.len());
    let r = lin::blocks(c.core, d, &inputs.view(), &mut out);
    for (name, m) in lin::BLOCK_NAMES.iter().zip(out) {
        store(c, &t, name, Some(m))?;
    }
    r?;
    Ok(Value::None)
}
fn coefficients(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let t = a.value(0);
    let d = dims(c, &t)?;
    let inputs = Inputs::of(c, &t)?;
    let p = lin::Perms {
        pqi: opt_mat(c, &t, "_Pqi")?,
        pqd: opt_mat(c, &t, "_Pqd")?,
        pui: opt_mat(c, &t, "_Pui")?,
        pud: opt_mat(c, &t, "_Pud")?,
        ..Default::default()
    };
    let mut l = SourceLinear { c, this: t.clone() };
    let mut out = Vec::with_capacity(3);
    let r = lin::coefficients(&mut l, c.core, d, &inputs.view(), &p, &mut out);
    for (name, m) in ["_C_0", "_C_1", "_C_2"].iter().zip(out) {
        store(c, &t, name, Some(m))?;
    }
    r?;
    Ok(Value::None)
}
fn permutation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let flatten = base::global_value(
        c,
        "sympy.utilities.iterables",
        "flatten",
        Value::Builtin("flatten"),
    )?;
    let flat = |v: Value| {
        if c.host.builtin_type_is(&v, "list", false)?
            || c.host.builtin_type_is(&v, "tuple", false)?
        {
            exprs(c, &v)
        } else {
            exprs(c, &base::construct(c, &flatten, vec![v], vec![])?)
        }
    };
    py_matrix(
        c,
        lin::permutation_matrix(c.core, &flat(a.value(0))?, &flat(a.value(1))?)?,
    )
}
pub static INIT: Op = Op::method(
    "Linearizer.__init__",
    "sympy.physics.mechanics.linearize.Linearizer.__init__",
    "Linearizer",
    &[
        pos("self", Ty::Any),
        pos("f_0", Ty::Any),
        pos("f_1", Ty::Any),
        pos("f_2", Ty::Any),
        pos("f_3", Ty::Any),
        pos("f_4", Ty::Any),
        pos("f_c", Ty::Any),
        pos("f_v", Ty::Any),
        pos("f_a", Ty::Any),
        pos("q", Ty::Any),
        pos("u", Ty::Any),
        opt("q_i", Ty::Any, Lit::None),
        opt("q_d", Ty::Any, Lit::None),
        opt("u_i", Ty::Any, Lit::None),
        opt("u_d", Ty::Any, Lit::None),
        opt("r", Ty::Any, Lit::None),
        opt("lams", Ty::Any, Lit::None),
        opt("linear_solver", Ty::Any, Lit::Str("LU")),
    ],
    Ty::Any,
    |c, a| {
        initialize(
            c,
            &a.value(0),
            &Value::Tuple((1..17).map(|i| a.value(i)).collect()),
            &a.value(17),
        )
    },
)
.source_frame();
macro_rules! method {
    ($id:ident, $name:literal, $kernel:expr $(, $doc:expr)?) => {
        pub static $id: Op = Op::method(
            concat!("Linearizer.", $name),
            concat!("sympy.physics.mechanics.linearize.Linearizer.", $name),
            "Linearizer",
            &[pos("self", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects()$(.source_documentation(Some($doc)))?;
    };
}
method!(SETUP, "_setup", setup);
method!(
    PERMUTATIONS,
    "_form_permutation_matrices",
    permutations,
    crate::ops::slim_ph6_docs::LINEARIZER_PERMUTATIONS
);
method!(
    BLOCKS,
    "_form_block_matrices",
    blocks,
    crate::ops::slim_ph6_docs::LINEARIZER_BLOCKS
);
method!(
    COEFFICIENTS,
    "_form_coefficient_matrices",
    coefficients,
    crate::ops::slim_ph6_docs::LINEARIZER_COEFFICIENTS
);
pub static PERMUTATION: Op = Op::function(
    "permutation_matrix",
    "sympy.physics.mechanics.linearize.permutation_matrix",
    &[pos("orig_vec", Ty::Any), pos("per_vec", Ty::Any)],
    Ty::Any,
    permutation,
)
.source_documentation(Some(crate::ops::slim_ph6_docs::PERMUTATION_MATRIX))
.borrow_objects();
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.linearize.Linearizer",
    name: "Linearizer",
    module: "sympy.physics.mechanics.linearize",
    properties: &[],
    methods: &[
        &INIT,
        &SETUP,
        &PERMUTATIONS,
        &BLOCKS,
        &COEFFICIENTS,
        &crate::ops::linearizer67::LINEARIZE,
    ],
};
pub static DIMS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.linearize.dims",
    name: "dims",
    module: "sympy.physics.mechanics.linearize",
    properties: &[],
    methods: &[],
};
static DIM_SHAPE: Shape = Shape {
    class: &DIMS,
    mro: &[],
    layout: Layout::TupleSubclass {
        typename: "dims",
        fields: &["l", "m", "n", "o", "s", "k"],
        dict: false,
    },
};
crate::register_ops! { INIT, SETUP, PERMUTATIONS, BLOCKS, COEFFICIENTS, PERMUTATION, INIT_CODEC, }
crate::register_classes! { CLASS, DIMS, }
crate::register_shapes! { DIM_SHAPE, }

// The Python constructor keeps its real frame for namedtuple's caller module.
// It transports values only; C calls the full shared constructor directly.
pub static INIT_CODEC: Op = Op::function(
    "_slim_ph6_lin_init",
    "sympy_bela._sympy_bela._slim_ph6_lin_init",
    &[
        pos("self", Ty::Any),
        pos("values", Ty::Any),
        pos("solver", Ty::Any),
    ],
    Ty::Any,
    |c, a| initialize(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
