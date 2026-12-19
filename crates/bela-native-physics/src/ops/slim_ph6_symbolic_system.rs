//! SymbolicSystem's source equation forms and lazy matrix caches.
use crate::object::{attr, base, slot};
use crate::ops::slim_ph6_util::*;
use crate::{Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
fn none(c: &Ctx<'_>, v: &Value) -> bool {
    crate::ops::slim_ph5_body::none(c, v)
}
fn own(c: &Ctx<'_>, v: Value) -> Result<Value> {
    crate::ops::slim_ph5_joint::matrix_owner(c, v)
}
fn initialize(c: &Ctx<'_>, this: &Value, v: &Value) -> Result<Value> {
    let coords = item(c, v, 0)?;
    let rhs = item(c, v, 1)?;
    let speeds = item(c, v, 2)?;
    let mass = item(c, v, 3)?;
    let kd = item(c, v, 4)?;
    let mut alg = item(c, v, 5)?;
    if none(c, &speeds) {
        attr::set(c, this, "_states", matrix(c, &coords)?)?;
        for (index, name) in [(7, "_coordinates"), (8, "_speeds")] {
            let idx = item(c, v, index)?;
            let value = if none(c, &idx) {
                Value::None
            } else {
                let out = source_list(c, vec![])?;
                let it = c.host.iterator(&idx)?;
                while let Some(i) = c.host.next_object(&it)? {
                    attr::call(c, &out, "append", vec![slot::get_item(c, &coords, &i)?])?;
                }
                matrix(c, &out)?
            };
            attr::set(c, this, name, value)?;
        }
    } else {
        attr::set(c, this, "_coordinates", matrix(c, &coords)?)?;
        attr::set(c, this, "_speeds", matrix(c, &speeds)?)?;
        attr::set(
            c,
            this,
            "_states",
            own(
                c,
                attr::call(
                    c,
                    &attr::get(c, this, "_coordinates")?,
                    "col_join",
                    vec![attr::get(c, this, "_speeds")?],
                )?,
            )?,
        )?;
    }
    if !none(c, &kd) {
        attr::set(c, this, "_kin_explicit_rhs", kd.clone())?;
        attr::set(c, this, "_dyn_implicit_rhs", rhs)?;
        attr::set(c, this, "_dyn_implicit_mat", mass)?;
        for name in [
            "_comb_implicit_rhs",
            "_comb_implicit_mat",
            "_comb_explicit_rhs",
        ] {
            attr::set(c, this, name, Value::None)?;
        }
    } else if !none(c, &mass) {
        for name in [
            "_kin_explicit_rhs",
            "_dyn_implicit_rhs",
            "_dyn_implicit_mat",
            "_comb_explicit_rhs",
        ] {
            attr::set(c, this, name, Value::None)?;
        }
        attr::set(c, this, "_comb_implicit_rhs", rhs)?;
        attr::set(c, this, "_comb_implicit_mat", mass)?;
    } else {
        for name in [
            "_kin_explicit_rhs",
            "_dyn_implicit_rhs",
            "_dyn_implicit_mat",
            "_comb_implicit_rhs",
            "_comb_implicit_mat",
        ] {
            attr::set(c, this, name, Value::None)?;
        }
        attr::set(c, this, "_comb_explicit_rhs", rhs)?;
    }
    if !none(c, &alg) && !none(c, &kd) {
        let out = source_list(c, vec![])?;
        let it = c.host.iterator(&alg)?;
        while let Some(i) = c.host.next_object(&it)? {
            let shifted =
                raw_ops::binary(c, Arith::Add, &i, &Value::int(slot::len(c, &kd)? as i64))?;
            attr::call(c, &out, "append", vec![shifted])?;
        }
        alg = out;
    }
    attr::set(c, this, "_alg_con", alg)?;
    attr::set(c, this, "output_eqns", item(c, v, 6)?)?;
    for (i, name) in [(9, "_bodies"), (10, "_loads")] {
        let value = item(c, v, i)?;
        let value = if !none(c, &value) && !c.host.builtin_type_is(&value, "tuple", false)? {
            let ctor = base::global_value(c, "builtins", "tuple", Value::Class("tuple".into()))?;
            base::construct(c, &ctor, vec![value], vec![])?
        } else {
            value
        };
        attr::set(c, this, name, value)?;
    }
    Ok(Value::None)
}
fn required(c: &Ctx<'_>, this: &Value, field: &str, error: &str) -> Result<Value> {
    let v = attr::get(c, this, field)?;
    if none(c, &v) {
        Err(Error::Attribute(error.into()).into())
    } else {
        Ok(v)
    }
}
fn property(c: &Ctx<'_>, this: &Value, kind: &str) -> Result<Value> {
    let direct = match kind {
        "coordinates" => Some(("_coordinates", "The coordinates were not specified.")),
        "speeds" => Some(("_speeds", "The speeds were not specified.")),
        "dyn_implicit_mat" => Some((
            "_dyn_implicit_mat",
            "dyn_implicit_mat is not specified for equations of motion form [1] or [2].",
        )),
        "dyn_implicit_rhs" => Some((
            "_dyn_implicit_rhs",
            "dyn_implicit_rhs is not specified for equations of motion form [1] or [2].",
        )),
        "comb_explicit_rhs" => Some((
            "_comb_explicit_rhs",
            "Please run .combute_explicit_form before attempting to access comb_explicit_rhs.",
        )),
        "kin_explicit_rhs" => Some((
            "_kin_explicit_rhs",
            "kin_explicit_rhs is not specified for equations of motion form [1] or [2].",
        )),
        "bodies" => Some(("_bodies", "bodies were not specified for the system.")),
        "loads" => Some(("_loads", "loads were not specified for the system.")),
        _ => None,
    };
    if let Some((field, message)) = direct {
        return required(c, this, field, message);
    }
    match kind {
        "comb_implicit_mat" => {
            if none(c, &attr::get(c, this, "_comb_implicit_mat")?) {
                if !none(c, &attr::get(c, this, "_dyn_implicit_mat")?) {
                    let nk = slot::len(c, &attr::get(c, this, "_kin_explicit_rhs")?)?;
                    let nd = slot::len(c, &attr::get(c, this, "_dyn_implicit_rhs")?)?;
                    let z1 = root_function(
                        c,
                        "zeros",
                        vec![Value::int(nk as i64), Value::int(nd as i64)],
                    )?;
                    let z2 = root_function(
                        c,
                        "zeros",
                        vec![Value::int(nd as i64), Value::int(nk as i64)],
                    )?;
                    let i1 = attr::call(
                        c,
                        &root_function(c, "eye", vec![Value::int(nk as i64)])?,
                        "row_join",
                        vec![z1],
                    )?;
                    let i2 = attr::call(
                        c,
                        &z2,
                        "row_join",
                        vec![attr::get(c, this, "_dyn_implicit_mat")?],
                    )?;
                    attr::set(
                        c,
                        this,
                        "_comb_implicit_mat",
                        own(c, attr::call(c, &i1, "col_join", vec![i2])?)?,
                    )?;
                } else {
                    return Err(Error::Attribute(
                        "comb_implicit_mat is not specified for equations of motion form [1]."
                            .into(),
                    )
                    .into());
                }
            }
            attr::get(c, this, "_comb_implicit_mat")
        }
        "comb_implicit_rhs" => {
            if none(c, &attr::get(c, this, "_comb_implicit_rhs")?) {
                if !none(c, &attr::get(c, this, "_dyn_implicit_rhs")?) {
                    attr::set(
                        c,
                        this,
                        "_comb_implicit_rhs",
                        own(
                            c,
                            attr::call(
                                c,
                                &attr::get(c, this, "_kin_explicit_rhs")?,
                                "col_join",
                                vec![attr::get(c, this, "_dyn_implicit_rhs")?],
                            )?,
                        )?,
                    )?;
                } else {
                    return Err(Error::Attribute(
                        "comb_implicit_mat is not specified for equations of motion in form [1]."
                            .into(),
                    )
                    .into());
                }
            }
            attr::get(c, this, "_comb_implicit_rhs")
        }
        _ => unreachable!(),
    }
}
fn root_function(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let f = base::global_value(c, "sympy", name, Value::Builtin(name))?;
    base::construct(c, &f, args, vec![])
}

use crate::object::class::{ClassSpec, Property};
use crate::op::{Lit, Op, Ty, opt, pos};
pub static INIT: Op = Op::method(
    "SymbolicSystem.__init__",
    "sympy.physics.mechanics.system.SymbolicSystem.__init__",
    "SymbolicSystem",
    &[
        pos("self", Ty::Any),
        pos("coord_states", Ty::Any),
        pos("right_hand_side", Ty::Any),
        opt("speeds", Ty::Any, Lit::None),
        opt("mass_matrix", Ty::Any, Lit::None),
        opt("coordinate_derivatives", Ty::Any, Lit::None),
        opt("alg_con", Ty::Any, Lit::None),
        opt(
            "output_eqns",
            Ty::Any,
            Lit::SharedDict("SymbolicSystem.__init__.output_eqns"),
        ),
        opt("coord_idxs", Ty::Any, Lit::None),
        opt("speed_idxs", Ty::Any, Lit::None),
        opt("bodies", Ty::Any, Lit::None),
        opt("loads", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        initialize(
            c,
            &a.value(0),
            &Value::Tuple((1..12).map(|i| a.value(i)).collect()),
        )
    },
)
.source_frame();
pub static INIT_CODEC: Op = Op::function(
    "_slim_ph6_symsys_init",
    "sympy_bela._sympy_bela._slim_ph6_symsys_init",
    &[pos("self", Ty::Any), pos("values", Ty::Any)],
    Ty::Any,
    |c, a| initialize(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static PROPERTY: Op = Op::function(
    "_slim_ph6_symsys_property",
    "sympy_bela._sympy_bela._slim_ph6_symsys_property",
    &[pos("self", Ty::Any), pos("kind", Ty::Str)],
    Ty::Any,
    |c, a| property(c, &a.value(0), &c.string(&a.value(1), "kind")?),
)
.borrow_objects();
macro_rules! property {
    ($name:literal) => {
        Property {
            name: $name,
            get: |c, t| property(c, t, $name),
            set: None,
        }
    };
}
macro_rules! field {
    ($name:literal, $raw:literal) => {
        Property {
            name: $name,
            get: |c, t| attr::get(c, t, $raw),
            set: None,
        }
    };
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.system.SymbolicSystem",
    name: "SymbolicSystem",
    module: "sympy.physics.mechanics.system",
    methods: &[
        &INIT,
        &crate::ops::system_rhs44::EXPLICIT,
        &crate::ops::symsys_symbols52::DYNAMIC,
        &crate::ops::symsys_symbols52::CONSTANT,
    ],
    properties: &[
        property!("coordinates"),
        property!("speeds"),
        property!("dyn_implicit_mat"),
        property!("dyn_implicit_rhs"),
        property!("comb_implicit_mat"),
        property!("comb_implicit_rhs"),
        property!("comb_explicit_rhs"),
        property!("kin_explicit_rhs"),
        property!("bodies"),
        property!("loads"),
        field!("states", "_states"),
        field!("alg_con", "_alg_con"),
    ],
};
crate::register_classes! { CLASS, }
crate::register_ops! { INIT, INIT_CODEC, PROPERTY, }
