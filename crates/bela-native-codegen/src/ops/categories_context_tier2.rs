//! Portable category identities and immutable-node constructors.
//! Runtime registration is a mechanical codec; both frontends use this registry.
use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::object::{attr, class, iter};
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::{Ctx, Result, Value};
use std::sync::Mutex;
use bela_categories::Cat;
use bela_categories::Classes;
use bela_categories::Diagram;
use bela_categories::Morphisms;
use bela_categories::OrdMap;
use bela_categories::Role;
use bela_core::opaque::OpaqueClass;
use bela_core::{Context, Error, Expr};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

struct Registry {
    classes: Option<Classes>,
    roles: Vec<(OpaqueClass, Role)>,
}
static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
    classes: None,
    roles: Vec::new(),
});

pub fn register(classes: Classes) {
    for (spec, node) in [
        (&IDENTITY, &classes.identity),
        (&NAMED, &classes.named),
        (&COMPOSITE, &classes.composite),
        (&DIAGRAM, &classes.diagram),
        (&super::dict_accessors::CLASS, &classes.dict),
        (&CLASS, &classes.class),
    ] {
        class::set_host_node_class(spec, node.clone());
    }
    let mut registry = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    let mut classes = classes;
    for (class, role) in &registry.roles {
        classes.add_role(class, *role);
    }
    registry.classes = Some(classes);
}

pub fn register_role(class: OpaqueClass, name: &str) -> bela_core::Result<()> {
    let role = match name {
        "morphism" => Role::Morphism,
        "identity" => Role::Identity,
        "named" => Role::Named,
        "composite" => Role::Composite,
        "category" => Role::Category,
        "diagram" => Role::Diagram,
        _ => return Err(Error::InvalidArgument(format!("unknown role {name:?}"))),
    };
    let mut registry = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(classes) = registry.classes.as_mut() {
        classes.add_role(&class, role);
    }
    registry.roles.push((class, role));
    Ok(())
}

pub fn classes() -> Classes {
    let mut registry = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    if registry.classes.is_none() {
        let mut classes = Classes::new(
            class::node_class(&IDENTITY),
            class::node_class(&NAMED),
            class::node_class(&COMPOSITE),
            class::node_class(&DIAGRAM),
            class::node_class(&super::dict_accessors::CLASS),
            class::node_class(&CLASS),
        );
        for (class, role) in &registry.roles {
            classes.add_role(class, *role);
        }
        registry.classes = Some(classes);
    }
    registry.classes.as_ref().unwrap().clone()
}

pub fn with_cat<T>(core: &Context, f: impl FnOnce(&Cat<'_>) -> T) -> T {
    let classes = classes();
    f(&Cat::new(core, &classes))
}

/// Runtime-free immutable category nodes use their registered engine roles.
/// Runtime receivers retain ordinary live attribute dispatch.
pub fn attribute(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(node) = value.to_expr()
        && let Some(role) = with_cat(c.core, |cat| cat.role(&node))
    {
        let native = Value::Expr(node);
        match (role, name) {
            (Role::Morphism | Role::Identity | Role::Named | Role::Composite, "domain") => {
                return domain(c, &native);
            }
            (Role::Morphism | Role::Identity | Role::Named | Role::Composite, "codomain") => {
                return codomain(c, &native);
            }
            (Role::Diagram, "objects") => return objects(c, &native),
            _ => {}
        }
    }
    attr::get(c, value, name)
}
fn domain(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let value = c.convert(value)?;
    Ok(Value::Expr(with_cat(c.core, |cat| cat.domain(&value))?))
}
fn codomain(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let value = c.convert(value)?;
    Ok(Value::Expr(with_cat(c.core, |cat| cat.codomain(&value))?))
}
fn name(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let value = c.convert(value)?;
    Ok(Value::str(&with_cat(c.core, |cat| {
        cat.name(&value).map(str::to_owned)
    })?))
}
fn components(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let value = c.convert(value)?;
    Ok(Value::Expr(c.core.tuple(&with_cat(c.core, |cat| {
        cat.components(&value).to_vec()
    }))?))
}
fn premise(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    argument(c, value, 0)
}
fn conclusion(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    argument(c, value, 1)
}
fn objects(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    argument(c, value, 2)
}
fn argument(c: &Ctx<'_>, value: &Value, index: usize) -> Result<Value> {
    let value = c.convert(value)?;
    Ok(Value::Expr(value.args().get(index).cloned().ok_or_else(
        || Error::Index("tuple index out of range".into()),
    )?))
}
const MORPHISM_PROPERTIES: &[Property] = &[
    Property {
        name: "domain",
        get: domain,
        set: None,
    },
    Property {
        name: "codomain",
        get: codomain,
        set: None,
    },
];
macro_rules! category_class {
    ($spec:ident, $shape:ident, $name:literal, $properties:expr, $methods:expr) => {
        pub static $spec: ClassSpec = ClassSpec {
            key: concat!("sympy.categories.baseclasses.", $name),
            name: $name,
            module: "sympy.categories.baseclasses",
            properties: $properties,
            methods: $methods,
        };
        static $shape: Shape = Shape {
            class: &$spec,
            mro: &[],
            layout: Layout::BasicBacked,
        };
    };
}
category_class!(
    IDENTITY,
    IDENTITY_SHAPE,
    "IdentityMorphism",
    MORPHISM_PROPERTIES,
    &[
        &IDENTITY_NEW,
        &super::categories_remaining_tier2::MORPHISM_COMPOSE
    ]
);
category_class!(
    NAMED,
    NAMED_SHAPE,
    "NamedMorphism",
    &[
        Property {
            name: "domain",
            get: domain,
            set: None
        },
        Property {
            name: "codomain",
            get: codomain,
            set: None
        },
        Property {
            name: "name",
            get: name,
            set: None
        },
    ],
    &[
        &NAMED_NEW,
        &super::categories_remaining_tier2::MORPHISM_COMPOSE
    ]
);
category_class!(
    COMPOSITE,
    COMPOSITE_SHAPE,
    "CompositeMorphism",
    &[
        Property {
            name: "domain",
            get: domain,
            set: None
        },
        Property {
            name: "codomain",
            get: codomain,
            set: None
        },
        Property {
            name: "components",
            get: components,
            set: None
        },
    ],
    &[
        &COMPOSITE_NEW,
        &super::categories_remaining_tier2::MORPHISM_COMPOSE,
        &super::categories_remaining_tier2::COMPOSITEMORPHISM_FLATTEN
    ]
);
category_class!(
    DIAGRAM,
    DIAGRAM_SHAPE,
    "Diagram",
    &[
        Property {
            name: "premises",
            get: premise,
            set: None
        },
        Property {
            name: "conclusions",
            get: conclusion,
            set: None
        },
        Property {
            name: "objects",
            get: objects,
            set: None
        },
    ],
    &[
        &DIAGRAM_NEW,
        &super::categories_diagram_tier2::DIAGRAM_IS_SUBDIAGRAM,
        &super::categories_remaining_tier2::DIAGRAM_HOM,
        &super::categories_remaining_tier2::DIAGRAM_SUBDIAGRAM_FROM_OBJECTS
    ]
);
category_class!(CLASS, CLASS_SHAPE, "Class", &[], &[]);

// These private native constructors implement the C class codecs. Python's
// source constructors keep their current binding and existing subclass hooks.
pub static IDENTITY_NEW: Op = Op::method(
    "_NativeIdentityMorphism.__new__",
    "sympy_bela._probes.category_identity_new",
    "_NativeIdentityMorphism",
    &[pos("cls", Ty::Any), pos("domain", Ty::Any)],
    Ty::Any,
    |c, a| {
        let domain = a.expr(c, 1)?;
        Ok(Value::Expr(with_cat(c.core, |cat| {
            cat.identity(None, &domain)
        })?))
    },
)
.staticmethod();
pub static NAMED_NEW: Op = Op::method(
    "_NativeNamedMorphism.__new__",
    "sympy_bela._probes.category_named_new",
    "_NativeNamedMorphism",
    &[
        pos("cls", Ty::Any),
        pos("domain", Ty::Any),
        pos("codomain", Ty::Any),
        pos("name", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let name = super::slim_lv1_categories::name_argument(
            c,
            &a.value(3),
            "Empty morphism names not allowed.",
        )?;
        let domain = a.expr(c, 1)?;
        let codomain = a.expr(c, 2)?;
        Ok(Value::Expr(with_cat(c.core, |cat| {
            cat.named(None, &domain, &codomain, &name)
        })?))
    },
)
.staticmethod();
pub static COMPOSITE_NEW: Op = Op::method(
    "_NativeCompositeMorphism.__new__",
    "sympy_bela._probes.category_composite_new",
    "_NativeCompositeMorphism",
    &[pos("cls", Ty::Any), varargs("components", Ty::Any)],
    Ty::Any,
    |c, a| {
        let values =
            if a.varargs.len() == 1 && matches!(&a.varargs[0], Value::List(_) | Value::Tuple(_)) {
                iter::items(c, &a.varargs[0])?
            } else {
                a.varargs.clone()
            };
        let values = values
            .iter()
            .map(|v| c.convert(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(with_cat(c.core, |cat| {
            cat.composite(None, &values)
        })?))
    },
)
.staticmethod();
pub static DIAGRAM_NEW: Op = Op::method(
    "_NativeDiagram.__new__",
    "sympy_bela._probes.category_diagram_new",
    "_NativeDiagram",
    &[
        pos("cls", Ty::Any),
        opt("premises", Ty::Any, Lit::None),
        opt("conclusions", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let premises = morphisms(c, &a.value(1))?;
        let conclusions = morphisms(c, &a.value(2))?;
        let diagram = with_cat(c.core, |cat| {
            cat.diagram(premises.as_ref(), conclusions.as_ref())
        })?;
        diagram_value(c, &diagram)
    },
)
.staticmethod();

fn morphisms(c: &Ctx<'_>, value: &Value) -> Result<Option<Morphisms>> {
    if value.is_none() || c.host.same_object(value, &Value::None) {
        return Ok(None);
    }
    if matches!(value, Value::Dict(_)) || crate::object::dict::of(value).is_some() {
        let value = crate::object::copy::adopt_snapshot(c, value.clone())?;
        let items = attr::call(c, &value, "items", vec![])?;
        let mut result = vec![];
        for item in iter::items(c, &items)? {
            let pair = super::fact_kb9::unpack(c, &item, 2)?;
            result.push((c.convert(&pair[0])?, c.sympify_expr(&pair[1])?));
        }
        return Ok(Some(Morphisms::Dict(result)));
    }
    Ok(Some(Morphisms::List(
        iter::items(c, value)?
            .iter()
            .map(|v| c.convert(v))
            .collect::<Result<_>>()?,
    )))
}

pub fn diagram_value(c: &Ctx<'_>, diagram: &Diagram) -> Result<Value> {
    with_cat(c.core, |cat| {
        let dict = |map: &OrdMap<Expr, Expr>| -> bela_core::Result<Expr> {
            let mut pairs = map
                .iter()
                .map(|(key, value)| c.core.tuple(&[key.clone(), value.clone()]))
                .collect::<bela_core::Result<Vec<_>>>()?;
            bela_core::order::ordered(&mut pairs);
            c.core.opaque(&cat.cls.dict, &pairs)
        };
        Ok(Value::Expr(c.core.opaque(
            &cat.cls.diagram,
            &[
                dict(&diagram.premises)?,
                dict(&diagram.conclusions)?,
                diagram.objects.clone(),
            ],
        )?))
    })
}

pub fn diagram(c: &Ctx<'_>, value: &Value) -> Result<Diagram> {
    let map = |name| -> Result<OrdMap<Expr, Expr>> {
        let mapping = super::categories_diagram_tier2::diagram_mapping(c, value, name)?;
        let items = attr::call(c, &mapping, "items", vec![])?;
        let mut result = OrdMap::new();
        let it = iter::of(c, &items)?;
        while let Some(item) = c.host.next_item(&it)? {
            let pair = super::fact_kb9::unpack(c, &item, 2)?;
            result.insert(c.convert(&pair[0])?, c.convert(&pair[1])?);
        }
        Ok(result)
    };
    let premises = map("premises")?;
    let conclusions = map("conclusions")?;
    let objects = if !c.host.exports_containers() {
        argument(c, value, 2)?
    } else {
        attr::get(c, value, "objects")?
    };
    Ok(Diagram {
        premises,
        conclusions,
        objects: c.convert(&objects)?,
    })
}

crate::register_ops! { IDENTITY_NEW, NAMED_NEW, COMPOSITE_NEW, DIAGRAM_NEW, }
crate::register_classes! { IDENTITY, NAMED, COMPOSITE, DIAGRAM, CLASS, }
crate::register_shapes! { IDENTITY_SHAPE, NAMED_SHAPE, COMPOSITE_SHAPE, DIAGRAM_SHAPE, CLASS_SHAPE, }
