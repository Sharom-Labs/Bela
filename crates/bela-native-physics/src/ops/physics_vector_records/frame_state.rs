//! ReferenceFrame construction over the canonical live record fields.
use super::kinematics::item;
use crate::object::{attr, base, dict, iter, list};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::{Error, matrix_node};

fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}

fn strings(c: &Ctx<'_>, value: &Value, kind: &str, length: &str, entry: &str) -> Result<()> {
    if !c.host.builtin_type_is(value, "list", false)?
        && !c.host.builtin_type_is(value, "tuple", false)?
    {
        return Err(Error::Type(kind.into()).into());
    }
    if c.host.len_object(value)? != 3 {
        return Err(Error::InvalidArgument(length.into()).into());
    }
    let cursor = iter::of(c, value)?;
    while let Some(value) = c.host.next_object(&cursor)? {
        if !c.host.builtin_type_is(&value, "str", false)? {
            return Err(Error::Type(entry.into()).into());
        }
    }
    Ok(())
}

fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let name = a.value(1);
    let indices = a.value(2);
    let latexs = a.value(3);
    let variables = a.value(4);
    if !c.host.builtin_type_is(&name, "str", false)? {
        return Err(Error::Type("Need to supply a valid name".into()).into());
    }
    let text = c.string(&name, "name")?;
    let lower = if !c.host.exports_containers() && matches!(&name, Value::Str(_)) {
        text.to_lowercase()
    } else {
        c.string(&attr::call(c, &name, "lower", vec![])?, "lower")?
    };
    let default_indices = none(c, &indices);
    let labels = if !default_indices {
        strings(
            c,
            &indices,
            "Supply the indices as a list",
            "Supply 3 indices",
            "Indices must be strings",
        )?;
        indices
    } else {
        Value::Shared(list::new(["x", "y", "z"].into_iter().map(Value::str).collect()).object())
    };
    let mut strs = Vec::new();
    let mut pretty = Vec::new();
    let mut latex = Vec::new();
    for i in 0..3 {
        let index = c.string(&item(c, &labels, i)?, "index")?;
        strs.push(Value::str(&if default_indices {
            format!("{text}.{index}")
        } else {
            format!("{text}['{index}']")
        }));
        pretty.push(Value::str(&format!("{lower}_{index}")));
        latex.push(Value::str(&if default_indices {
            format!("\\mathbf{{\\hat{{{lower}}}_{index}}}")
        } else {
            format!("\\mathbf{{\\hat{{{lower}}}_{{{index}}}}}")
        }));
    }
    attr::set(
        c,
        &this,
        "str_vecs",
        Value::Shared(list::new(strs).object()),
    )?;
    attr::set(
        c,
        &this,
        "pretty_vecs",
        Value::Shared(list::new(pretty).object()),
    )?;
    attr::set(
        c,
        &this,
        "latex_vecs",
        Value::Shared(list::new(latex).object()),
    )?;
    attr::set(c, &this, "indices", labels)?;
    if !none(c, &latexs) {
        strings(
            c,
            &latexs,
            "Supply the indices as a list",
            "Supply 3 indices",
            "Latex entries must be strings",
        )?;
        attr::set(c, &this, "latex_vecs", latexs)?;
    }
    attr::set(c, &this, "name", name)?;
    for field in [
        "_var_dict",
        "_dcm_dict",
        "_dcm_cache",
        "_ang_vel_dict",
        "_ang_acc_dict",
    ] {
        attr::set(
            c,
            &this,
            field,
            Value::Shared(dict::new(dict::Flavor::Dict).object()),
        )?;
    }
    let relations = ["_dcm_dict", "_ang_vel_dict", "_ang_acc_dict"]
        .into_iter()
        .map(|field| attr::get(c, &this, field))
        .collect::<Result<Vec<_>>>()?;
    attr::set(
        c,
        &this,
        "_dlist",
        Value::Shared(list::new(relations).object()),
    )?;
    attr::set(c, &this, "_cur", Value::int(0))?;
    let vector = base::global_value(
        c,
        "sympy.physics.vector.vector",
        "Vector",
        Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
    )?;
    for (i, field) in ["_x", "_y", "_z"].into_iter().enumerate() {
        let entries = (0..3)
            .map(|j| Value::int(i64::from(i == j)))
            .collect::<Vec<_>>();
        let constructor = base::global_value(
            c,
            "sympy",
            "ImmutableMatrix",
            Value::Builtin("_physics_basis_matrix"),
        )?;
        let matrix = if matches!(constructor, Value::Builtin("_physics_basis_matrix")) {
            Value::Expr(matrix_node::new(
                c.core,
                3,
                1,
                entries
                    .iter()
                    .map(|v| c.convert(v))
                    .collect::<Result<_>>()?,
            )?)
        } else {
            base::construct(
                c,
                &constructor,
                vec![Value::Shared(list::new(entries).object())],
                vec![],
            )?
        };
        let input =
            Value::Shared(list::new(vec![Value::Tuple(vec![matrix, this.clone()])]).object());
        let axis = base::construct(c, &vector, vec![input], vec![])?;
        attr::set(c, &this, field, axis)?;
    }
    let variables = if !none(c, &variables) {
        strings(
            c,
            &variables,
            "Supply the variable names as a list/tuple",
            "Supply 3 variable names",
            "Variable names must be strings",
        )?;
        variables
    } else {
        Value::Shared(
            list::new(
                ["x", "y", "z"]
                    .into_iter()
                    .map(|axis| Value::str(&format!("{text}_{axis}")))
                    .collect(),
            )
            .object(),
        )
    };
    let coordinate = base::global_value(
        c,
        "sympy.physics.vector.frame",
        "CoordinateSym",
        Value::ClassIdentity(super::coordinate::CLASS.identity()),
    )?;
    let mut coordinates = Vec::new();
    for i in 0..3 {
        coordinates.push(base::construct(
            c,
            &coordinate,
            vec![item(c, &variables, i)?, this.clone(), Value::int(i as i64)],
            vec![],
        )?);
    }
    attr::set(c, &this, "varlist", Value::Tuple(coordinates))?;
    let class = base::global_value(
        c,
        "sympy.physics.vector.frame",
        "ReferenceFrame",
        Value::ClassIdentity(super::frame::CLASS.identity()),
    )?;
    let count = raw_ops::binary(
        c,
        Arith::Add,
        &attr::get(c, &class, "_count")?,
        &Value::int(1),
    )?;
    attr::set(c, &class, "_count", count.clone())?;
    attr::set(c, &this, "index", count)?;
    Ok(Value::None)
}

pub static INIT: Op = Op::method(
    "ReferenceFrame.__init__",
    "sympy.physics.vector.frame.ReferenceFrame.__init__",
    "ReferenceFrame",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        opt("indices", Ty::Any, Lit::None),
        opt("latexs", Ty::Any, Lit::None),
        opt("variables", Ty::Any, Lit::None),
    ],
    Ty::Any,
    initialize,
)
.source_frame();

pub static GETITEM: Op = Op::method(
    "ReferenceFrame.__getitem__",
    "sympy.physics.vector.frame.ReferenceFrame.__getitem__",
    "ReferenceFrame",
    &[pos("self", Ty::Any), pos("ind", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let index = a.value(1);
        if !c.host.builtin_type_is(&index, "str", false)? {
            if c.truthy(&c.host.rich_compare("<", &index, &Value::int(3))?)? {
                return crate::object::slot::get_item(c, &attr::get(c, &this, "varlist")?, &index);
            }
            return Err(Error::InvalidArgument("Invalid index provided".into()).into());
        }
        for (i, axis) in ["x", "y", "z"].into_iter().enumerate() {
            let label = item(c, &attr::get(c, &this, "indices")?, i)?;
            if c.truthy(&c.host.rich_compare("==", &label, &index)?)? {
                return attr::get(c, &this, axis);
            }
        }
        Err(Error::InvalidArgument("Not a defined index".into()).into())
    },
)
.source_frame();

crate::register_ops! { INIT, GETITEM, }
