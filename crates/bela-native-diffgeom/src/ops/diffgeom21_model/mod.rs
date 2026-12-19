//! Canonical diffgeom class identities and live Basic-backed owners.
//!
//! A role's opaque identity is allocated before either adapter publishes it.
//! Python publication attaches metadata to that identity, never replaces it.
use crate::object::{
    attr,
    class::{self, ClassSpec, Layout, Property, Shape},
    instance,
};
use crate::{Ctx, Result, Value};
use std::sync::{Arc, OnceLock, RwLock};
use bela_core::{
    Error, Expr, assume::Fact, opaque::ClassSpec as NodeSpec, opaque::OpaqueClass,
    opaque::OpaqueDef, opaque::OpaqueKind, opaque::hooks,
};
use bela_diffgeom::Classes;
use bela_diffgeom::Dg;
use bela_diffgeom::Role;

pub const MODULE: &str = "sympy.diffgeom.diffgeom";
const ROLES: &[Role] = &[
    Role::Manifold,
    Role::Patch,
    Role::CoordSystem,
    Role::CoordinateSymbol,
    Role::Point,
    Role::BaseScalarField,
    Role::BaseVectorField,
    Role::Commutator,
    Role::Differential,
    Role::TensorProduct,
    Role::WedgeProduct,
    Role::LieDerivative,
    Role::BaseCovarDerivativeOp,
    Role::CovarDerivativeOp,
    Role::Dict,
];

pub fn name(role: Role) -> &'static str {
    match role {
        Role::Manifold => "Manifold",
        Role::Patch => "Patch",
        Role::CoordSystem => "CoordSystem",
        Role::CoordinateSymbol => "CoordinateSymbol",
        Role::Point => "Point",
        Role::BaseScalarField => "BaseScalarField",
        Role::BaseVectorField => "BaseVectorField",
        Role::Commutator => "Commutator",
        Role::Differential => "Differential",
        Role::TensorProduct => "TensorProduct",
        Role::WedgeProduct => "WedgeProduct",
        Role::LieDerivative => "LieDerivative",
        Role::BaseCovarDerivativeOp => "BaseCovarDerivativeOp",
        Role::CovarDerivativeOp => "CovarDerivativeOp",
        Role::Dict => "Dict",
    }
}

struct Definition {
    role: Role,
}
impl OpaqueDef for Definition {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn str(&self, e: &Expr) -> Option<String> {
        if self.role == Role::Dict {
            let entries = e
                .args()
                .iter()
                .map(|pair| format!("{}: {}", pair.args()[0], pair.args()[1]))
                .collect::<Vec<_>>();
            return Some(format!("{{{}}}", entries.join(", ")));
        }
        let k = classes();
        let c = crate::protocols::native_ctx();
        Dg::new(c.core, &k)
            .str(e, &|a| Ok(a.to_string()))
            .ok()
            .flatten()
    }
    fn free_symbols(&self, e: &Expr) -> Option<Vec<Expr>> {
        match self.role {
            Role::BaseScalarField => Some(Vec::new()),
            Role::Point => Some(
                crate::protocols::native_ctx()
                    .core
                    .free_symbols(&e.args()[1])
                    .into_iter()
                    .collect(),
            ),
            _ => None,
        }
    }
}

fn registry() -> &'static RwLock<Arc<Classes>> {
    static REGISTRY: OnceLock<RwLock<Arc<Classes>>> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut table = Classes::default();
        for &role in ROLES {
            let kind = match role {
                Role::Manifold | Role::Patch | Role::CoordSystem | Role::Point | Role::Dict => {
                    OpaqueKind::Basic
                }
                Role::CoordinateSymbol => OpaqueKind::AtomicExpr,
                _ => OpaqueKind::Expr,
            };
            let given = match role {
                Role::BaseScalarField => vec![(Fact::Commutative, true)],
                Role::BaseVectorField | Role::Differential => vec![(Fact::Commutative, false)],
                _ => vec![],
            };
            let opaque = OpaqueClass::new(
                NodeSpec {
                    name: name(role).into(),
                    class_key: if role == Role::CoordinateSymbol {
                        (2, 0)
                    } else {
                        (5, 0)
                    },
                    kind,
                    precedence: None,
                    given,
                    fact_hooks: 0,
                    hooks: hooks::STR
                        | if matches!(role, Role::BaseScalarField | Role::Point) {
                            hooks::FREE_SYMBOLS
                        } else {
                            0
                        },
                },
                Box::new(Definition { role }),
            )
            .expect("consistent diffgeom class facts");
            if let Some(spec) = spec(role) {
                class::set_host_node_class(spec, opaque.clone());
            }
            table.register(role, opaque);
        }
        RwLock::new(Arc::new(table))
    })
}

pub fn classes() -> Arc<Classes> {
    registry().read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Metadata registration for a genuine subclass; canonical Dg bases stay fixed.
/// Dict is an independent dependency, not a migrated diffgeom owner: retain its
/// actual factory, mapping state and contextual printer rather than replacing it.
pub fn register(role: Role, class: OpaqueClass) {
    let mut guard = registry().write().unwrap_or_else(|e| e.into_inner());
    let mut next = (**guard).clone();
    if role == Role::Dict {
        next.register_factory(role, class);
    } else {
        next.register(role, class);
    }
    *guard = Arc::new(next);
}

pub fn canonical(role: Role) -> OpaqueClass {
    classes()
        .class(role)
        .expect("registered diffgeom role")
        .clone()
}

pub fn role(e: &Expr) -> Option<Role> {
    classes().role(e)
}

/// The source's live global constructor, not a default mathematical callback.
pub fn resolve(c: &Ctx<'_>, class_name: &str) -> Result<Value> {
    let role =
        Role::from_name(class_name).ok_or_else(|| Error::Type("unknown diffgeom class".into()))?;
    let spec = spec(role).ok_or_else(|| Error::Type("diffgeom class has no constructor".into()))?;
    c.host
        .module_value(MODULE, class_name, Value::ClassIdentity(spec.identity()))
}
pub fn construct(c: &Ctx<'_>, class_name: &str, args: Vec<Value>) -> Result<Value> {
    c.host.call_object(&resolve(c, class_name)?, args)
}

/// Basic.__new__, retaining original parent objects even when they are Basic.
pub fn make(c: &Ctx<'_>, role: Role, cls: Value, args: Vec<Value>) -> Result<Value> {
    let identity = c.host.class_identity(&cls)?;
    let spec = spec(role).expect("native diffgeom owner");
    let opaque = if !c.host.exports_containers()
        && crate::class_identity::Identity::same(&identity, &spec.identity())
    {
        // Native class construction stays native even after Python publishes
        // its own opaque type. Derived/captured identities are not retagged.
        canonical(role)
    } else {
        c.host
            .expression_node_class(&cls)?
            .unwrap_or_else(|| canonical(role))
    };
    let _ = classes();
    let args = args
        .iter()
        .map(|value| c.host.adopt(value))
        .collect::<Result<Vec<_>>>()?;
    if c.host.exports_containers()
        && args
            .iter()
            .any(|value| matches!(value, Value::Foreign(_) | Value::RuntimeObject(_)))
    {
        // Basic.__new__ is a representation primitive, not the diffgeom
        // mathematical constructor. A genuine runtime-only parent cannot be
        // placed in a Native-born export candidate (A7.3b).
        let given = std::iter::once(cls).chain(args).collect();
        return crate::object::base::call_on_class(
            c,
            crate::object::base::Base::Named("sympy.core.basic", "Basic"),
            "__new__",
            given,
            vec![],
        );
    }
    // A live constructor can be called through a different Ctx than its
    // parent. Import mathematical nodes, but retain the exact owners below.
    let projected = args
        .iter()
        .map(|arg| {
            let node = match instance::basic(arg) {
                Some((_, node)) => node,
                None => {
                    match crate::payload::request(c, "tensor.array.project_snapshot", arg, &[])? {
                        crate::payload::Attempt::Handled(Value::Expr(node)) => node,
                        crate::payload::Attempt::Declined => c.basic(arg)?,
                        _ => {
                            return Err(Error::Type("invalid array projection reply".into()).into());
                        }
                    }
                }
            };
            Ok(c.core.import(&node)?)
        })
        .collect::<Result<Vec<_>>>()?;
    let node = c.core.opaque(&opaque, &projected)?;
    Ok(Value::Shared(
        instance::new_basic_raw(spec, identity, node, Some(args)).object(),
    ))
}

/// Basic's mathematical equality for native diffgeom owners. Retained raw
/// parents are aliases, not identity components of the symbolic node. Runtime
/// values still use their actual rich-comparison slot, including overrides.
pub fn compare(c: &Ctx<'_>, left: &Value, right: &Value, unequal: bool) -> Result<Value> {
    if let (Some((_, left)), Some((_, right))) = (instance::basic(left), instance::basic(right)) {
        let equal = c.core.import(&left)? == c.core.import(&right)?;
        return Ok(Value::Bool(if unequal { !equal } else { equal }));
    }
    c.host
        .rich_compare(if unequal { "!=" } else { "==" }, left, right)
}

/// A mathematical input in this invocation's arena; owner values stay intact.
pub fn node(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    Ok(c.core.import(&c.convert(value)?)?)
}

/// PRIVATE_FUNCTIONS: primitive algebra on default native mathematical owners.
/// Captured/subclass identities keep their real numeric slots.
pub fn binary(c: &Ctx<'_>, op: crate::Arith, left: &Value, right: &Value) -> Result<Value> {
    let (direct, reflected) = match op {
        crate::Arith::Add => ("__add__", "__radd__"),
        crate::Arith::Sub => ("__sub__", "__rsub__"),
        crate::Arith::Mul => ("__mul__", "__rmul__"),
    };
    let project = |value: &Value| -> Result<Value> {
        if !c.host.exports_containers()
            && let Some(state) = instance::of(value)
            && let Some((specification, node)) = instance::basic(value)
            && crate::class_identity::Identity::same(
                &instance::class(&state)?,
                &specification.identity(),
            )
            && role(&node)
                .and_then(spec)
                .is_some_and(|expected| std::ptr::eq(expected, specification))
            && class::first_entry(specification, direct).is_none()
            && class::first_entry(specification, reflected).is_none()
        {
            return Ok(Value::Expr(c.core.import(&node)?));
        }
        Ok(value.clone())
    };
    crate::raw_ops::binary(c, op, &project(left)?, &project(right)?)
}

/// Publish a calculated node through its genuine native class and live owner.
pub fn value(e: &Expr) -> Result<Option<Value>> {
    materialize(e, false)
}

/// Node-only runtime conversion must not adopt an unrelated native owner's
/// mutable dictionaries just because its mathematical node is equal. Already
/// published views retain their aliases. Explicit owner Values still use the
/// ordinary object bridge, including its protected key-publication rules.
pub fn runtime_value(e: &Expr) -> Result<Option<Value>> {
    materialize(e, true)
}

fn materialize(e: &Expr, runtime: bool) -> Result<Option<Value>> {
    let Some(role) = role(e) else {
        return Ok(None);
    };
    let Some(spec) = spec(role) else {
        return Ok(None);
    };
    if let Some(value) = instance::live_for_node(spec, e)
        && (!runtime
            || matches!(
                instance::split(&instance::of(&value).expect("live owner"))?,
                instance::Split::Hosted(_)
            ))
    {
        return Ok(Some(value));
    }
    let owner = if matches!(
        role,
        Role::Manifold
            | Role::Patch
            | Role::CoordSystem
            | Role::Point
            | Role::BaseScalarField
            | Role::BaseVectorField
            | Role::Commutator
            | Role::LieDerivative
            | Role::BaseCovarDerivativeOp
            | Role::CovarDerivativeOp
            | Role::Differential
            | Role::TensorProduct
            | Role::WedgeProduct
    ) {
        let args = e
            .args()
            .iter()
            .map(|arg| Ok(materialize(arg, runtime)?.unwrap_or_else(|| Value::Expr(arg.clone()))))
            .collect::<Result<Vec<_>>>()?;
        Value::Shared(
            instance::new_basic_raw(spec, spec.identity(), e.clone(), Some(args)).object(),
        )
    } else {
        Value::Shared(instance::new_basic(spec, spec.identity(), e.clone()).object())
    };
    let c = crate::protocols::native_ctx();
    match role {
        Role::CoordinateSymbol => {
            if let bela_core::Node::Symbol(symbol) = e.node()
                && let Some(key) = symbol.subclass_key()
            {
                let parent = materialize(&key.args()[0], runtime)?
                    .unwrap_or_else(|| Value::Expr(key.args()[0].clone()));
                attr::set(&c, &owner, "coord_sys", parent)?;
                let index = match key.args()[1].as_number() {
                    Some(bela_core::Number::Integer(index)) => Value::Int(index.clone()),
                    _ => Value::Expr(key.args()[1].clone()),
                };
                attr::set(&c, &owner, "index", index)?;
            }
        }
        Role::Point => {
            let parent = materialize(&e.args()[0], runtime)?
                .unwrap_or_else(|| Value::Expr(e.args()[0].clone()));
            attr::set(&c, &owner, "_coord_sys", parent)?;
            attr::set(&c, &owner, "_coords", Value::Expr(e.args()[1].clone()))?;
        }
        Role::BaseScalarField | Role::BaseVectorField => {
            let parent = materialize(&e.args()[0], runtime)?
                .unwrap_or_else(|| Value::Expr(e.args()[0].clone()));
            attr::set(&c, &owner, "_coord_sys", parent)?;
            attr::set(&c, &owner, "_index", Value::Expr(e.args()[1].clone()))?;
        }
        Role::Differential
        | Role::Commutator
        | Role::LieDerivative
        | Role::BaseCovarDerivativeOp
        | Role::CovarDerivativeOp => {
            let names: &[&str] = match role {
                Role::Differential => &["_form_field"],
                Role::Commutator => &["_v1", "_v2"],
                Role::LieDerivative => &["_v_field", "_expr"],
                Role::BaseCovarDerivativeOp => &["_coord_sys", "_index", "_christoffel"],
                Role::CovarDerivativeOp => &["_wrt", "_christoffel"],
                _ => unreachable!(),
            };
            let args = attr::get(&c, &owner, "args")?;
            for (i, name) in names.iter().enumerate() {
                let value = crate::object::slot::get_item(&c, &args, &Value::int(i as i64))?;
                attr::set(&c, &owner, name, value)?;
            }
        }
        Role::Manifold => {
            attr::set(&c, &owner, "patches", deprecated(&c, false, PATCHES)?)?;
        }
        Role::Patch => {
            attr::set(
                &c,
                &owner,
                "coord_systems",
                deprecated(&c, false, COORD_SYSTEMS)?,
            )?;
        }
        Role::CoordSystem => {
            attr::set(&c, &owner, "transforms", deprecated(&c, true, TRANSFORMS)?)?;
            let mut dummies = Vec::new();
            for symbol in e.args()[2].args() {
                let bela_core::Node::Symbol(symbol) = symbol.node() else {
                    return Err(Error::Type("coordinate symbol expected".into()).into());
                };
                dummies.push(Value::Expr(c.core.dummy(Some(symbol.name()), &[], None)?));
            }
            attr::set(&c, &owner, "_dummies", Value::List(dummies))?;
            attr::set(
                &c,
                &owner,
                "_dummy",
                Value::Expr(c.core.dummy(None, &[], None)?),
            )?;
        }
        _ => {}
    }
    Ok(Some(owner))
}

pub fn spec(role: Role) -> Option<&'static ClassSpec> {
    Some(match role {
        Role::Manifold => &MANIFOLD,
        Role::Patch => &PATCH,
        Role::CoordSystem => &COORDSYSTEM,
        Role::CoordinateSymbol => &COORDINATESYMBOL,
        Role::Point => &POINT,
        Role::BaseScalarField => &BASESCALARFIELD,
        Role::BaseVectorField => &BASEVECTORFIELD,
        Role::Differential => &DIFFERENTIAL,
        Role::TensorProduct => &TENSORPRODUCT,
        Role::WedgeProduct => &WEDGEPRODUCT,
        Role::Commutator => &COMMUTATOR,
        Role::LieDerivative => &LIE_DERIVATIVE,
        Role::BaseCovarDerivativeOp => &BASE_COVAR,
        Role::CovarDerivativeOp => &COVAR,
        Role::Dict => &DICT,
    })
}

fn argument<const I: usize>(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    let args = attr::get(c, receiver, "args")?;
    crate::object::slot::get_item(c, &args, &Value::int(I as i64))
}
fn jacobian_matrix(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    alias(
        c,
        receiver,
        "jacobian_matrix",
        &super::diffgeom21_jacobians::COORDSYSTEM_JACOBIAN,
    )
}
fn set_jacobian_matrix(c: &Ctx<'_>, receiver: &Value, value: Value) -> Result<()> {
    set_alias(c, receiver, "jacobian_matrix", value)
}
fn coord_function(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    alias(
        c,
        receiver,
        "coord_function",
        &super::diffgeom21_basis::COORDSYSTEM_BASE_SCALAR,
    )
}
fn coord_functions(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    alias(
        c,
        receiver,
        "coord_functions",
        &super::diffgeom21_basis::COORDSYSTEM_BASE_SCALARS,
    )
}
fn alias(c: &Ctx<'_>, receiver: &Value, name: &str, op: &'static crate::Op) -> Result<Value> {
    if let Some(state) = instance::of(receiver)
        && let instance::Split::Native(_, _, dict) = instance::split(&state)?
        && crate::object::dict::contains(c, &dict, &Value::str(name))?
    {
        return crate::object::dict::get_item(c, &dict, &Value::str(name));
    }
    Ok(crate::object::callable::bound(receiver.clone(), op))
}
fn set_coord_function(c: &Ctx<'_>, receiver: &Value, value: Value) -> Result<()> {
    set_alias(c, receiver, "coord_function", value)
}
fn set_coord_functions(c: &Ctx<'_>, receiver: &Value, value: Value) -> Result<()> {
    set_alias(c, receiver, "coord_functions", value)
}
fn set_alias(c: &Ctx<'_>, receiver: &Value, name: &str, value: Value) -> Result<()> {
    let state = instance::of(receiver).expect("native alias owner");
    match instance::split(&state)? {
        instance::Split::Native(_, _, dict) => {
            crate::object::dict::set_item(c, &dict, Value::str(name), value)
        }
        instance::Split::Hosted(view) => view.set_attr(name, value),
    }
}

fn coordinate_symbols(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    let signature = argument::<2>(c, receiver)?;
    let constructor = resolve(c, "CoordinateSymbol")?;
    let mut symbols = Vec::new();
    for (index, symbol) in crate::object::iter::items(c, &signature)?
        .iter()
        .enumerate()
    {
        c.host.check_runtime_signals()?;
        let node = c.basic(symbol)?;
        let given = match node.node() {
            bela_core::Node::Symbol(symbol) => symbol
                .given()
                .iter()
                .map(|(fact, value)| (fact.name().to_string(), Value::Bool(*value)))
                .collect(),
            _ => vec![],
        };
        symbols.push(c.host.call_kw_preserving(
            &constructor,
            vec![receiver.clone(), Value::int(index as i64)],
            given,
        )?);
    }
    Ok(Value::Tuple(symbols))
}

fn manifold(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    let parent = attr::get(c, receiver, "patch")?;
    attr::get(c, &parent, "manifold")
}
fn patch_dim(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    attr::get(c, &attr::get(c, receiver, "manifold")?, "dim")
}
fn system_dim(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    attr::get(c, &attr::get(c, receiver, "patch")?, "dim")
}
fn field_patch(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    attr::get(c, &argument::<0>(c, receiver)?, "patch")
}
fn field_manifold(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    attr::get(c, &argument::<0>(c, receiver)?, "manifold")
}
fn field_dim(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    attr::get(c, &argument::<0>(c, receiver)?, "dim")
}

pub static MANIFOLD: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.Manifold",
    name: "Manifold",
    module: MODULE,
    properties: &[
        Property {
            name: "name",
            get: argument::<0>,
            set: None,
        },
        Property {
            name: "dim",
            get: argument::<1>,
            set: None,
        },
    ],
    methods: &[&super::diffgeom21_manifold_ctor::MANIFOLD_DUNDER_NEW],
};
pub static PATCH: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.Patch",
    name: "Patch",
    module: MODULE,
    properties: &[
        Property {
            name: "name",
            get: argument::<0>,
            set: None,
        },
        Property {
            name: "manifold",
            get: argument::<1>,
            set: None,
        },
        Property {
            name: "dim",
            get: patch_dim,
            set: None,
        },
    ],
    methods: &[&super::diffgeom21_patch_ctor::PATCH_DUNDER_NEW],
};
pub static COORDSYSTEM: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.CoordSystem",
    name: "CoordSystem",
    module: MODULE,
    properties: &[
        Property {
            name: "name",
            get: argument::<0>,
            set: None,
        },
        Property {
            name: "patch",
            get: argument::<1>,
            set: None,
        },
        Property {
            name: "manifold",
            get: manifold,
            set: None,
        },
        Property {
            name: "dim",
            get: system_dim,
            set: None,
        },
        Property {
            name: "relations",
            get: argument::<3>,
            set: None,
        },
        Property {
            name: "symbols",
            get: coordinate_symbols,
            set: None,
        },
        Property {
            name: "jacobian_matrix",
            get: jacobian_matrix,
            set: Some(set_jacobian_matrix),
        },
        Property {
            name: "coord_function",
            get: coord_function,
            set: Some(set_coord_function),
        },
        Property {
            name: "coord_functions",
            get: coord_functions,
            set: Some(set_coord_functions),
        },
    ],
    methods: &[
        &super::diffgeom21_coordsystem_ctor::COORDSYSTEM_DUNDER_NEW,
        &super::diffgeom21_basis::COORDSYSTEM_BASE_SCALAR,
        &super::diffgeom21_basis::COORDSYSTEM_BASE_SCALARS,
        &super::diffgeom21_basis::COORDSYSTEM_BASE_VECTOR,
        &super::diffgeom21_basis::COORDSYSTEM_BASE_VECTORS,
        &super::diffgeom21_basis::COORDSYSTEM_BASE_ONEFORM,
        &super::diffgeom21_basis::COORDSYSTEM_BASE_ONEFORMS,
        &super::diffgeom21_points::COORDSYSTEM_POINT,
        &super::diffgeom21_points::COORDSYSTEM_POINT_TO_COORDS,
        &super::diffgeom21_transform::COORDSYSTEM_TRANSFORM,
        &super::diffgeom21_transform::COORDSYSTEM_TRANSFORMATION,
        &super::diffgeom21_jacobians::COORDSYSTEM_JACOBIAN,
        &super::diffgeom21_jacobians::COORDSYSTEM_JACOBIAN_DETERMINANT,
        &super::diffgeom21_legacy::COORDSYSTEM_CONNECT_TO,
        &super::diffgeom21_legacy::COORDSYSTEM_COORD_TUPLE_TRANSFORM_TO,
        &super::diffgeom21_legacy_helpers::COORDSYSTEM_INV_TRANSF,
        &super::diffgeom21_legacy_helpers::COORDSYSTEM_FILL_GAPS_IN_TRANSFORMATIONS,
    ],
};
pub static COORDINATESYMBOL: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.CoordinateSymbol",
    name: "CoordinateSymbol",
    module: MODULE,
    properties: &[],
    methods: &[&super::diffgeom21_coordinatesymbol_ctor::COORDINATESYMBOL_DUNDER_NEW],
};
pub static POINT: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.Point",
    name: "Point",
    module: MODULE,
    properties: &[],
    methods: &[
        &super::diffgeom21_point_ctor::POINT_DUNDER_NEW,
        &super::diffgeom21_coords::POINT_COORDS,
    ],
};
const FIELD_PROPERTIES: &[Property] = &[
    Property {
        name: "coord_sys",
        get: argument::<0>,
        set: None,
    },
    Property {
        name: "index",
        get: argument::<1>,
        set: None,
    },
    Property {
        name: "patch",
        get: field_patch,
        set: None,
    },
    Property {
        name: "manifold",
        get: field_manifold,
        set: None,
    },
    Property {
        name: "dim",
        get: field_dim,
        set: None,
    },
];
pub static BASESCALARFIELD: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.BaseScalarField",
    name: "BaseScalarField",
    module: MODULE,
    properties: FIELD_PROPERTIES,
    methods: &[
        &super::diffgeom21_basescalarfield_ctor::BASESCALARFIELD_DUNDER_NEW,
        &super::diffgeom21_scalar_call::BASESCALARFIELD_DUNDER_CALL,
    ],
};
pub static BASEVECTORFIELD: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.BaseVectorField",
    name: "BaseVectorField",
    module: MODULE,
    properties: FIELD_PROPERTIES,
    methods: &[
        &super::diffgeom21_basevectorfield_ctor::BASEVECTORFIELD_DUNDER_NEW,
        &super::diffgeom21_vector_call::BASEVECTORFIELD_DUNDER_CALL,
    ],
};
pub static DICT: ClassSpec = ClassSpec {
    key: "sympy.core.containers.Dict",
    name: "Dict",
    module: "sympy.core.containers",
    properties: &[],
    methods: &[],
};
static DICT_SHAPE: Shape = Shape {
    class: &DICT,
    mro: &[],
    layout: Layout::BasicBacked,
};

pub static DIFFERENTIAL: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.Differential",
    name: "Differential",
    module: MODULE,
    properties: &[Property {
        name: "form_field",
        get: argument::<0>,
        set: None,
    }],
    methods: &[
        &super::diffgeom21_differential_ctor::DIFFERENTIAL_DUNDER_NEW,
        &super::diffgeom21_differential_call::DIFFERENTIAL_DUNDER_CALL,
    ],
};

pub static TENSORPRODUCT: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.TensorProduct",
    name: "TensorProduct",
    module: MODULE,
    properties: &[],
    methods: &[
        &super::diffgeom21_tensor_ctor::TENSORPRODUCT_DUNDER_NEW,
        &super::diffgeom21_tensor_call::TENSORPRODUCT_DUNDER_CALL,
    ],
};
pub static WEDGEPRODUCT: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.WedgeProduct",
    name: "WedgeProduct",
    module: MODULE,
    properties: &[],
    methods: &[&super::diffgeom21_wedge_call::WEDGEPRODUCT_DUNDER_CALL],
};
pub static COMMUTATOR: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.Commutator",
    name: "Commutator",
    module: MODULE,
    properties: &[
        Property {
            name: "v1",
            get: argument::<0>,
            set: None,
        },
        Property {
            name: "v2",
            get: argument::<1>,
            set: None,
        },
    ],
    methods: &[
        &super::diffgeom21_commutator::COMMUTATOR_DUNDER_NEW,
        &super::diffgeom21_commutator::COMMUTATOR_DUNDER_CALL,
    ],
};
pub static LIE_DERIVATIVE: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.LieDerivative",
    name: "LieDerivative",
    module: MODULE,
    properties: &[
        Property {
            name: "v_field",
            get: argument::<0>,
            set: None,
        },
        Property {
            name: "expr",
            get: argument::<1>,
            set: None,
        },
    ],
    methods: &[
        &super::diffgeom21_lie_derivative::LIEDERIVATIVE_DUNDER_NEW,
        &super::diffgeom21_lie_derivative::LIEDERIVATIVE_DUNDER_CALL,
    ],
};
pub static BASE_COVAR: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.BaseCovarDerivativeOp",
    name: "BaseCovarDerivativeOp",
    module: MODULE,
    properties: &[
        Property {
            name: "coord_sys",
            get: argument::<0>,
            set: None,
        },
        Property {
            name: "index",
            get: argument::<1>,
            set: None,
        },
        Property {
            name: "christoffel",
            get: argument::<2>,
            set: None,
        },
    ],
    methods: &[
        &super::diffgeom21_base_covar::BASECOVARDERIVATIVEOP_DUNDER_NEW,
        &super::diffgeom21_base_covar::BASECOVARDERIVATIVEOP_DUNDER_CALL,
    ],
};
pub static COVAR: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom.CovarDerivativeOp",
    name: "CovarDerivativeOp",
    module: MODULE,
    properties: &[
        Property {
            name: "wrt",
            get: argument::<0>,
            set: None,
        },
        Property {
            name: "christoffel",
            get: argument::<1>,
            set: None,
        },
    ],
    methods: &[
        &super::diffgeom21_covar::COVARDERIVATIVEOP_DUNDER_NEW,
        &super::diffgeom21_covar::COVARDERIVATIVEOP_DUNDER_CALL,
    ],
};
static WEDGEPRODUCT_SHAPE: Shape = Shape {
    class: &WEDGEPRODUCT,
    mro: &[&TENSORPRODUCT],
    layout: Layout::BasicBacked,
};

macro_rules! shape {
    ($id:ident, $class:ident) => {
        static $id: Shape = Shape {
            class: &$class,
            mro: &[],
            layout: Layout::BasicBacked,
        };
    };
}
shape!(MANIFOLD_SHAPE, MANIFOLD);
shape!(PATCH_SHAPE, PATCH);
shape!(COORDSYSTEM_SHAPE, COORDSYSTEM);
shape!(COORDINATESYMBOL_SHAPE, COORDINATESYMBOL);
shape!(POINT_SHAPE, POINT);
shape!(BASESCALARFIELD_SHAPE, BASESCALARFIELD);
shape!(BASEVECTORFIELD_SHAPE, BASEVECTORFIELD);
shape!(DIFFERENTIAL_SHAPE, DIFFERENTIAL);
shape!(TENSORPRODUCT_SHAPE, TENSORPRODUCT);
shape!(COMMUTATOR_SHAPE, COMMUTATOR);
shape!(LIE_DERIVATIVE_SHAPE, LIE_DERIVATIVE);
shape!(BASE_COVAR_SHAPE, BASE_COVAR);
shape!(COVAR_SHAPE, COVAR);
crate::register_classes! { MANIFOLD, PATCH, COORDSYSTEM, COORDINATESYMBOL, POINT, BASESCALARFIELD, BASEVECTORFIELD, DIFFERENTIAL, TENSORPRODUCT, WEDGEPRODUCT, COMMUTATOR, LIE_DERIVATIVE, BASE_COVAR, COVAR, DICT, DEPRECATED_LIST, DEPRECATED_DICT, }
crate::register_shapes! { MANIFOLD_SHAPE, PATCH_SHAPE, COORDSYSTEM_SHAPE, COORDINATESYMBOL_SHAPE, POINT_SHAPE, BASESCALARFIELD_SHAPE, BASEVECTORFIELD_SHAPE, DIFFERENTIAL_SHAPE, TENSORPRODUCT_SHAPE, WEDGEPRODUCT_SHAPE, COMMUTATOR_SHAPE, LIE_DERIVATIVE_SHAPE, BASE_COVAR_SHAPE, COVAR_SHAPE, DICT_SHAPE, DEPRECATED_LIST_SHAPE, DEPRECATED_DICT_SHAPE, }

pub const PATCHES: &str = "\n            Manifold.patches is deprecated. The Manifold object is now\n            immutable. Instead use a separate list to keep track of the\n            patches.\n            ";
pub const COORD_SYSTEMS: &str = "\n            Patch.coord_systms is deprecated. The Patch class is now\n            immutable. Instead use a separate list to keep track of coordinate\n            systems.\n            ";
pub const TRANSFORMS: &str = "\n            CoordSystem.transforms is deprecated. The CoordSystem class is now\n            immutable. Use the 'relations' keyword argument to the\n            CoordSystems() constructor to specify relations.\n            ";

pub fn name_argument(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(node) = c.host.basic_expr(value)?
        && matches!(node.node(), bela_core::Node::Str(_))
    {
        return Ok(Value::Expr(node));
    }
    Ok(Value::Expr(c.core.str_atom(&c.string(value, "name")?)))
}

pub fn append(c: &Ctx<'_>, list: Value, value: Value) -> Result<()> {
    attr::call(c, &list, "append", vec![value])?;
    Ok(())
}

/// The real deprecated builtin subclasses, not a tagged dictionary view.
pub fn deprecated(c: &Ctx<'_>, mapping: bool, message: &str) -> Result<Value> {
    let spec = if mapping {
        &DEPRECATED_DICT
    } else {
        &DEPRECATED_LIST
    };
    let state = instance::new(spec, spec.identity());
    let owner = Value::Shared(state.object());
    attr::set(c, &owner, "message", Value::str(message))?;
    Ok(owner)
}

pub static DEPRECATED_LIST: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom._deprecated_list",
    name: "_deprecated_list",
    module: MODULE,
    properties: &[],
    methods: &[],
};
pub static DEPRECATED_DICT: ClassSpec = ClassSpec {
    key: "sympy.diffgeom.diffgeom._deprecated_dict",
    name: "_deprecated_dict",
    module: MODULE,
    properties: &[],
    methods: &[],
};
static DEPRECATED_LIST_SHAPE: Shape = Shape {
    class: &DEPRECATED_LIST,
    mro: &[],
    layout: Layout::ListSubclass,
};
static DEPRECATED_DICT_SHAPE: Shape = Shape {
    class: &DEPRECATED_DICT,
    mro: &[],
    layout: Layout::DictSubclass,
};

/// PRIVATE_FUNCTIONS: ImmutableMatrix sequence conversion, retaining row/column shape.
pub fn matrix_input(c: &Ctx<'_>, value: &Value) -> Result<bela_core::matrix_data::Matrix> {
    if crate::owner::boolean_host(c.host, "matrix.is-base", value) {
        let matrix =
            crate::owner::data::<bela_core::matrix_data::Matrix>(c, "matrix.data", value)?;
        let data = matrix
            .data
            .iter()
            .map(|entry| c.core.import(entry).map_err(Into::into))
            .collect::<Result<Vec<_>>>()?;
        return Ok(bela_core::matrix_data::Matrix::new(
            matrix.rows,
            matrix.cols,
            data,
        ));
    }
    let Some(crate::context::Items::Sequence(items)) = c.items(value)? else {
        return Err(Error::Type(
            "Data type not understood; expecting list of lists or lists of values.".into(),
        )
        .into());
    };
    if items.is_empty() {
        return Ok(bela_core::matrix_data::Matrix::new(0, 0, vec![]));
    }
    if let Some(crate::context::Items::Sequence(first)) = c.items(&items[0])? {
        let (rows, cols) = (items.len(), first.len());
        let mut data = Vec::new();
        for row in items {
            let Some(crate::context::Items::Sequence(entries)) = c.items(&row)? else {
                return Err(Error::InvalidArgument("expecting list of lists".into()).into());
            };
            if entries.len() != cols {
                return Err(Error::InvalidArgument("mismatched dimensions".into()).into());
            }
            for entry in entries {
                data.push(c.core.import(&c.sympify_expr(&entry)?)?);
            }
        }
        Ok(bela_core::matrix_data::Matrix::new(rows, cols, data))
    } else {
        let rows = items.len();
        let mut data = Vec::with_capacity(rows);
        for entry in items {
            data.push(c.core.import(&c.sympify_expr(&entry)?)?);
        }
        Ok(bela_core::matrix_data::Matrix::new(rows, 1, data))
    }
}

/// `_sympify` keeps an existing Basic object itself, not an equal projection.
pub fn sympified_argument(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let node = c.strict_sympify(value)?;
    if c.host.basic_expr(value)?.is_some() || instance::basic(value).is_some() {
        Ok(value.clone())
    } else {
        Ok(Value::Expr(node))
    }
}

pub fn warn(c: &Ctx<'_>, message: &str) -> Result<()> {
    c.host
        .deprecation_warning(message, "1.7", "deprecated-diffgeom-mutable", 2)
}
