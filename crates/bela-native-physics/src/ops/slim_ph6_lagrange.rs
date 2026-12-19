//! Lagrange state policy over the unchanged mechanics engine kernels.
use crate::object::{attr, base, slot};
use crate::ops::slim_ph6_util::*;
use crate::{Arith, Ctx, MatrixHost, Result, Value, raw_ops};
use bela_core::Error;
use bela_core::matrix_data::Matrix;
use bela_physics::mechanics::{lagrange, linearize};
fn none(c: &Ctx<'_>, v: &Value) -> bool {
    crate::ops::slim_ph5_body::none(c, v)
}
fn stacked(c: &Ctx<'_>, v: Vec<Value>) -> Result<Value> {
    let ctor = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph6_lagrange_matrix"))?;
    if !matches!(ctor, Value::Builtin("_ph6_lagrange_matrix")) {
        return base::construct(c, &ctor, vec![source_list(c, v)?], vec![]);
    }
    let matrices = v
        .iter()
        .map(|v| c.host.matrix(v))
        .collect::<Result<Vec<_>>>()?;
    py_matrix(c, linearize::stack(&matrices.iter().collect::<Vec<_>>())?)
}
fn initialize(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    let this = a.value(0);
    let sympify = base::global_value(c, "sympy", "sympify", Value::Builtin("sympify"))?;
    let l = if matches!(sympify, Value::Builtin("sympify")) {
        c.sympify(&a.value(1))?
    } else {
        base::construct(c, &sympify, vec![a.value(1)], vec![])?
    };
    attr::set(c, &this, "_L", matrix(c, &source_list(c, vec![l])?)?)?;
    attr::set(c, &this, "eom", Value::None)?;
    for name in ["_m_cd", "_m_d", "_f_cd", "_f_d", "lam_coeffs"] {
        attr::set(c, &this, name, empty(c)?)?;
    }
    let fl = a.value(3);
    let fl = if c.truthy(&fl)? {
        fl
    } else {
        source_list(c, vec![])?
    };
    if !iterable(c, &fl)? {
        return Err(Error::Type("Force pairs must be supplied in an iterable.".into()).into());
    }
    attr::set(c, &this, "_forcelist", fl)?;
    let frame = a.value(5);
    if c.truthy(&frame)? && !crate::ops::slim_ph5_joint::instance(c, &frame, "ReferenceFrame")? {
        return Err(Error::Type("frame must be a valid ReferenceFrame".into()).into());
    }
    attr::set(c, &this, "_bodies", a.value(4))?;
    attr::set(c, &this, "inertial", frame)?;
    for name in ["lam_vec", "_term1", "_term2", "_term3", "_term4"] {
        attr::set(c, &this, name, empty(c)?)?;
    }
    let qs = a.value(2);
    if !iterable(c, &qs)? {
        return Err(Error::Type("Generalized coordinates must be an iterable".into()).into());
    }
    attr::set(c, &this, "_q", matrix(c, &qs)?)?;
    attr::set(
        c,
        &this,
        "_qdots",
        crate::ops::slim_ph5_joint::matrix_owner(
            c,
            attr::call(c, &attr::get(c, &this, "q")?, "diff", vec![time(c)?])?,
        )?,
    )?;
    attr::set(
        c,
        &this,
        "_qdoubledots",
        crate::ops::slim_ph5_joint::matrix_owner(
            c,
            attr::call(c, &attr::get(c, &this, "_qdots")?, "diff", vec![time(c)?])?,
        )?,
    )?;
    let validate = base::global_value(
        c,
        "sympy.physics.mechanics.functions",
        "_validate_coordinates",
        Value::Builtin("_ph6_validate"),
    )?;
    let args = vec![attr::get(c, &this, "q")?];
    if matches!(validate, Value::Builtin("_ph6_validate")) {
        invoke(c, "_validate_coordinates", args)?;
    } else {
        base::construct(c, &validate, args, vec![])?;
    }
    let hol = optional(c, &a.value(6))?;
    let nonhol = optional(c, &a.value(7))?;
    attr::set(
        c,
        &this,
        "coneqs",
        stacked(
            c,
            vec![attr::call(c, &hol, "diff", vec![time(c)?])?, nonhol],
        )?,
    )?;
    attr::set(c, &this, "_hol_coneqs", hol)?;
    Ok(Value::None)
}
fn property(c: &Ctx<'_>, this: &Value, kind: &str) -> Result<Value> {
    if none(c, &attr::get(c, this, "eom")?) {
        return Err(
            Error::InvalidArgument("Need to compute the equations of motion first".into()).into(),
        );
    }
    let con = c.truthy(&attr::get(c, this, "coneqs")?)?;
    let get = |name: &str| engine_matrix(c, &attr::get(c, this, name)?);
    let opt =
        |name: &str| -> Result<Option<Matrix>> { if con { get(name).map(Some) } else { Ok(None) } };
    let m = match kind {
        "mass_matrix" => lagrange::mass_matrix(&get("_m_d")?, opt("lam_coeffs")?.as_ref())?,
        "forcing" => return attr::get(c, this, "_f_d"),
        "forcing_full" => {
            lagrange::forcing_full(&get("_qdots")?, &get("forcing")?, opt("_f_cd")?.as_ref())?
        }
        "mass_matrix_full" => {
            let n = slot::len(c, &attr::get(c, this, "q")?)?;
            let m = slot::len(c, &attr::get(c, this, "coneqs")?)?;
            let mm = get("mass_matrix")?;
            lagrange::mass_matrix_full(c.core, n, m, &mm, opt("_m_cd")?.as_ref())?
        }
        _ => unreachable!(),
    };
    py_matrix(c, m)
}
fn to_linearizer(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    let this = a.value(0);
    let get = |name: &str| engine_matrix(c, &attr::get(c, &this, name)?);
    let (q, qdots, lam_vec) = (get("q")?, get("_qdots")?, get("lam_vec")?);
    let (hol, coneqs) = (get("_hol_coneqs")?, get("coneqs")?);
    let terms = [
        get("_term1")?,
        get("_term2")?,
        get("_term3")?,
        get("_term4")?,
    ];
    let part = |v: Value| engine_matrix(c, &optional(c, &v)?);
    let (qi, qd, ui, ud) = (
        part(a.value(1))?,
        part(a.value(3))?,
        part(a.value(2))?,
        part(a.value(4))?,
    );
    let state = lagrange::LinearizerState {
        q: &q,
        qdots: &qdots,
        lam_vec: &lam_vec,
        hol_coneqs: &hol,
        coneqs: &coneqs,
        term1: &terms[0],
        term2: &terms[1],
        term3: &terms[2],
        term4: &terms[3],
    };
    let t = c.convert(&time(c)?)?;
    let inputs = lagrange::linearizer_inputs(c.core, &t, &state, qi, ui, qd, ud)?;
    let mut args = Vec::with_capacity(16);
    for m in inputs.f {
        args.push(py_matrix(c, m)?);
    }
    for m in [
        inputs.q, inputs.u, inputs.q_i, inputs.q_d, inputs.u_i, inputs.u_d,
    ] {
        args.push(py_matrix(c, m)?);
    }
    args.push(source_list(
        c,
        inputs.r.data.into_iter().map(Value::Expr).collect(),
    )?);
    args.push(py_matrix(c, inputs.lams)?);
    let class = base::global_value(
        c,
        "sympy.physics.mechanics.linearize",
        "Linearizer",
        Value::ClassIdentity(crate::ops::slim_ph6_linearizer::CLASS.identity()),
    )?;
    base::construct(c, &class, args, vec![("linear_solver".into(), a.value(5))])
}
fn linearize(c: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    let this = a.value(0);
    let method = attr::get(c, &this, "to_linearizer")?;
    let lin = base::construct(
        c,
        &method,
        (1..5).map(|i| a.value(i)).collect(),
        vec![("linear_solver".into(), a.value(5))],
    )?;
    let out = base::construct(
        c,
        &attr::get(c, &lin, "linearize")?,
        vec![],
        a.varkw.clone(),
    )?;
    raw_ops::binary(
        c,
        Arith::Add,
        &out,
        &Value::Tuple(vec![attr::get(c, &lin, "r")?]),
    )
}

use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
pub static INIT: Op = Op::method(
    "LagrangesMethod.__init__",
    "sympy.physics.mechanics.lagrange.LagrangesMethod.__init__",
    "LagrangesMethod",
    &[
        pos("self", Ty::Any),
        pos("Lagrangian", Ty::Any),
        pos("qs", Ty::Any),
        opt("forcelist", Ty::Any, Lit::None),
        opt("bodies", Ty::Any, Lit::None),
        opt("frame", Ty::Any, Lit::None),
        opt("hol_coneqs", Ty::Any, Lit::None),
        opt("nonhol_coneqs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    initialize,
)
.source_frame();
pub static INIT_CODEC: Op = Op::function(
    "_slim_ph6_lagrange_init",
    "sympy_bela._sympy_bela._slim_ph6_lagrange_init",
    &[
        pos("self", Ty::Any),
        pos("Lagrangian", Ty::Any),
        pos("qs", Ty::Any),
        pos("forcelist", Ty::Any),
        pos("bodies", Ty::Any),
        pos("frame", Ty::Any),
        pos("hol_coneqs", Ty::Any),
        pos("nonhol_coneqs", Ty::Any),
    ],
    Ty::Any,
    initialize,
)
.borrow_objects();
pub static PROPERTY: Op = Op::function(
    "_slim_ph6_lagrange_property",
    "sympy_bela._sympy_bela._slim_ph6_lagrange_property",
    &[pos("self", Ty::Any), pos("kind", Ty::Str)],
    Ty::Any,
    |c, a| property(c, &a.value(0), &c.string(&a.value(1), "kind")?),
)
.borrow_objects();
pub static TO_LINEARIZER: Op = Op::method(
    "LagrangesMethod.to_linearizer",
    "sympy.physics.mechanics.lagrange.LagrangesMethod.to_linearizer",
    "LagrangesMethod",
    &[
        pos("self", Ty::Any),
        opt("q_ind", Ty::Any, Lit::None),
        opt("qd_ind", Ty::Any, Lit::None),
        opt("q_dep", Ty::Any, Lit::None),
        opt("qd_dep", Ty::Any, Lit::None),
        opt("linear_solver", Ty::Any, Lit::Str("LU")),
    ],
    Ty::Any,
    to_linearizer,
)
.borrow_objects();
pub static LINEARIZE: Op = Op::method(
    "LagrangesMethod.linearize",
    "sympy.physics.mechanics.lagrange.LagrangesMethod.linearize",
    "LagrangesMethod",
    &[
        pos("self", Ty::Any),
        opt("q_ind", Ty::Any, Lit::None),
        opt("qd_ind", Ty::Any, Lit::None),
        opt("q_dep", Ty::Any, Lit::None),
        opt("qd_dep", Ty::Any, Lit::None),
        opt("linear_solver", Ty::Any, Lit::Str("LU")),
        varkw("kwargs"),
    ],
    Ty::Any,
    linearize,
)
.borrow_objects();
pub static FORM: Op = Op::method(
    "LagrangesMethod._form_eoms",
    "sympy.physics.mechanics.lagrange.LagrangesMethod._form_eoms",
    "LagrangesMethod",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| attr::call(c, &a.value(0), "form_lagranges_equations", vec![]),
)
.borrow_objects();
macro_rules! field {
    ($name:literal, $raw:literal) => {
        Property {
            name: $name,
            get: |c, t| attr::get(c, t, $raw),
            set: None,
        }
    };
}
macro_rules! matrix_property {
    ($name:literal) => {
        Property {
            name: $name,
            get: |c, t| property(c, t, $name),
            set: None,
        }
    };
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.lagrange.LagrangesMethod",
    name: "LagrangesMethod",
    module: "sympy.physics.mechanics.lagrange",
    methods: &[
        &INIT,
        &TO_LINEARIZER,
        &LINEARIZE,
        &FORM,
        &crate::ops::lagrange_form68::FORM,
        &crate::ops::eom_rhs34::LAGRANGE,
        &crate::ops::multipliers58::SOLVE,
    ],
    properties: &[
        field!("q", "_q"),
        field!("u", "_qdots"),
        field!("bodies", "_bodies"),
        field!("forcelist", "_forcelist"),
        field!("loads", "_forcelist"),
        matrix_property!("mass_matrix"),
        matrix_property!("forcing"),
        matrix_property!("mass_matrix_full"),
        matrix_property!("forcing_full"),
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[&crate::ops::mechanics_abc9::METHODS],
    layout: Layout::Dict,
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }
crate::register_ops! { INIT, INIT_CODEC, PROPERTY, TO_LINEARIZER, LINEARIZE, FORM, }
