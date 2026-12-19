//! Directional differentiation through actual source field protocols.
use super::{diffgeom21_base_covar as covar, diffgeom21_commutator as fields};
use super::{diffgeom21_model as model, diffgeom21_orders as orders};
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_diffgeom::Role;

pub static BASEVECTORFIELD_DUNDER_CALL: Op = Op::method(
    "BaseVectorField.__call__",
    "sympy.diffgeom.diffgeom.BaseVectorField.__call__",
    "BaseVectorField",
    &[pos("self", Ty::Any), pos("scalar_field", Ty::Any)],
    Ty::Any,
    basevectorfield_dunder_call,
)
.borrow_objects();

/// PRIVATE_FUNCTIONS: primitive differentiation, preserving runtime overrides.
fn diff(c: &Ctx<'_>, expression: &Value, variable: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        attr::call(c, expression, "diff", vec![variable.clone()])
    } else {
        let node = model::node(c, expression)?;
        if let bela_core::Node::Opaque(class, _) = node.node()
            && class.spec().kind == bela_core::opaque::OpaqueKind::Basic
        {
            return attr::call(c, expression, "diff", vec![variable.clone()]);
        }
        Ok(Value::Expr(c.core.derivative(
            &node,
            &[(model::node(c, variable)?, c.core.one())],
            true,
        )?))
    }
}
fn basevectorfield_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let argument = a.value(1);
    if c.truthy(&orders::call(c, false, vec![argument.clone()])?)?
        || c.truthy(&orders::call(c, true, vec![argument.clone()])?)?
    {
        return Err(Error::InvalidArgument(
            "Only scalar fields can be supplied as arguments to vector fields.".into(),
        )
        .into());
    }
    if c.host.same_object(&argument, &Value::None) {
        return Ok(owner);
    }
    let scalars = fields::atoms(c, &argument, Role::BaseScalarField, "BaseScalarField")?;
    // Temporary heads must not capture an existing applied function (in
    // particular the covariant operator's own _#_i placeholders).
    let mut used_heads = std::collections::BTreeSet::new();
    if let Some(node) = c.host.basic_expr(&argument)? {
        let mut pending = vec![node];
        let mut seen = bela_core::hash::ExprSet::default();
        while let Some(node) = pending.pop() {
            if !seen.insert(node.clone()) || model::role(&node) == Some(Role::BaseScalarField) {
                continue;
            }
            if let bela_core::Node::Apply(head, _) = node.node() {
                used_heads.insert(head.name().to_string());
            }
            pending.extend(node.args().iter().cloned());
        }
    }
    let system = attr::get(c, &owner, "_coord_sys")?;
    let dummy = attr::get(c, &system, "_dummy")?;
    let mut functions = Vec::new();
    for (i, scalar) in scalars.iter().enumerate() {
        // A field keeps its temporary head when a later call sees only a
        // subset of the fields. Otherwise cached chain-rule derivatives
        // acquire different bound Dummies: Subs compares equal but Basic's
        // structural substitution cannot remove the covariant placeholder.
        let mut name = if let Some(node) = c.host.basic_expr(scalar)?
            && model::role(&node) == Some(Role::BaseScalarField)
        {
            // Engine-owned structural metadata only: formatting can invoke
            // a caller's printer and is not part of vector application.
            use std::hash::{Hash, Hasher};
            let mut key = std::collections::hash_map::DefaultHasher::new();
            node.hash(&mut key);
            format!("_#_b{:x}", key.finish())
        } else {
            format!("_#_{i}")
        };
        while used_heads.contains(&name) {
            name.push('_');
        }
        used_heads.insert(name.clone());
        let function = base::call_global(
            c,
            model::MODULE,
            "Function",
            vec![Value::str(&name)],
            vec![],
            |c, args| {
                let name = c.host.to_str(&args[0])?;
                Ok(Value::Function(bela_core::raw::FunctionRef::Head(
                    bela_core::function::FunctionHead::undefined(&name, &[])?,
                )))
            },
        )?;
        functions.push(fields::call(c, &function, vec![dummy.clone()])?);
    }
    let substituted = covar::subs(c, argument, &scalars, &functions)?;
    let differentiated = diff(c, &substituted, &dummy)?;
    let system = attr::get(c, &owner, "_coord_sys")?;
    let coordinates = attr::get(c, &system, "symbols")?;
    let derivatives = functions
        .iter()
        .map(|f| diff(c, f, &dummy))
        .collect::<Result<Vec<_>>>()?;
    let mut coefficients = Vec::new();
    for scalar in &scalars {
        c.host.check_runtime_signals()?;
        let system = attr::get(c, &owner, "_coord_sys")?;
        let target = attr::get(c, scalar, "_coord_sys")?;
        let jacobian = attr::call(c, &system, "jacobian", vec![target, coordinates.clone()])?;
        let row = attr::get(c, scalar, "_index")?;
        let column = attr::get(c, &owner, "_index")?;
        coefficients.push(slot::get_item(
            c,
            &jacobian,
            &Value::Tuple(vec![row, column]),
        )?);
    }
    let result = covar::subs(c, differentiated, &derivatives, &coefficients)?;
    let result = covar::subs(c, result, &functions, &scalars)?;
    let system = attr::get(c, &owner, "_coord_sys")?;
    let final_fields = attr::call(c, &system, "coord_functions", vec![])?;
    let result = covar::subs(
        c,
        result,
        &iter::items(c, &coordinates)?,
        &iter::items(c, &final_fields)?,
    )?;
    if c.host.exports_containers() {
        attr::call(c, &result, "doit", vec![])
    } else {
        Ok(Value::Expr(c.core.doit(&model::node(c, &result)?)?))
    }
}
crate::register_ops! { BASEVECTORFIELD_DUNDER_CALL }
