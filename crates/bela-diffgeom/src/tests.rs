use super::*;
use crate::assume::Fact;
use crate::opaque::{ClassSpec, OpaqueDef, OpaqueKind};

struct Plain;

impl OpaqueDef for Plain {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn class(name: &str, kind: OpaqueKind, commutative: Option<bool>) -> OpaqueClass {
    let spec = ClassSpec {
        name: name.into(),
        class_key: (5, 0),
        kind,
        precedence: None,
        given: commutative
            .map(|c| vec![(Fact::Commutative, c)])
            .unwrap_or_default(),
        fact_hooks: 0,
        hooks: 0,
    };
    OpaqueClass::new(spec, Box::new(Plain)).unwrap()
}

fn classes() -> Classes {
    use OpaqueKind::*;
    let mut k = Classes::default();
    for (name, kind, comm) in [
        ("Manifold", Basic, None),
        ("Patch", Basic, None),
        ("CoordSystem", Basic, None),
        ("CoordinateSymbol", AtomicExpr, None),
        ("Point", Basic, None),
        ("BaseScalarField", Expr, Some(true)),
        ("BaseVectorField", Expr, Some(false)),
        ("Commutator", Expr, None),
        ("Differential", Expr, Some(false)),
        ("TensorProduct", Expr, None),
        ("WedgeProduct", Expr, None),
        ("LieDerivative", Expr, None),
        ("BaseCovarDerivativeOp", Expr, None),
        ("CovarDerivativeOp", Expr, None),
        ("Dict", Basic, None),
    ] {
        k.register(Role::from_name(name).unwrap(), class(name, kind, comm));
    }
    k
}

/// R^2 with its rectangular and polar systems.
fn r2(dg: &Dg<'_>) -> (Expr, Expr) {
    let c = dg.c;
    let m = dg.manifold(&c.str_atom("R^2"), &c.integer(2)).unwrap();
    let p = dg.patch(&c.str_atom("origin"), &m).unwrap();
    let systems = rn::rn_systems(c, 2).unwrap();
    let syms: Vec<Vec<Expr>> = systems.iter().map(|(_, s)| s.clone()).collect();
    let rels: Vec<coordsys::Relation> = rn::rn_relations(c, 2, &syms)
        .unwrap()
        .into_iter()
        .map(|(a, b, e)| {
            let name = |i: usize| c.str_atom(systems[i].0);
            ((name(a), name(b)), (syms[a].clone(), e))
        })
        .collect();
    let make = |i: usize| {
        let s = syms[i]
            .iter()
            .cloned()
            .map(coordsys::SymbolArg::Symbol)
            .collect();
        dg.coord_system(&c.str_atom(systems[i].0), &p, Some(s), None, rels.clone())
            .unwrap()
            .0
    };
    (make(0), make(1))
}

#[test]
fn fields_orders_and_transforms() {
    let c = Context::new();
    bela_engine::install_all();
    let k = classes();
    let dg = Dg::new(&c, &k);
    let (rect, polar) = r2(&dg);
    let [x, y] =
        <[Expr; 2]>::try_from(dg.base_fields(&rect, Role::BaseScalarField).unwrap()).unwrap();
    let [ex, ey] =
        <[Expr; 2]>::try_from(dg.base_fields(&rect, Role::BaseVectorField).unwrap()).unwrap();
    let dx = dg.base_field(&rect, Role::Differential, 0).unwrap();
    let print = |e: &Expr| Ok(e.to_string());
    assert_eq!(dg.str(&x, &print).unwrap().as_deref(), Some("x"));
    assert_eq!(dg.str(&ey, &print).unwrap().as_deref(), Some("e_y"));
    assert_eq!(dg.str(&dx, &print).unwrap().as_deref(), Some("dx"));

    assert_eq!(dg.contravariant_order(&ex, false).unwrap(), 1);
    assert_eq!(dg.covariant_order(&dx, false).unwrap(), 1);
    assert!(
        dg.contravariant_order(&c.mul([ex.clone(), ey.clone()]).unwrap(), false)
            .is_err()
    );

    // e_x(x**2 + y) = 2*x
    let two = c.integer(2);
    let f = c.add([c.pow(&x, &two).unwrap(), y.clone()]).unwrap();
    let r = dg.call(&ex, &[Some(f)]).unwrap();
    assert_eq!(r, c.mul([two.clone(), x.clone()]).unwrap());
    // dx(e_x) = 1, dx(e_y) = 0
    assert_eq!(dg.call(&dx, &[Some(ex.clone())]).unwrap(), c.one());
    assert_eq!(dg.call(&dx, &[Some(ey.clone())]).unwrap(), c.zero());
    assert_eq!(dg.commutator(&ex, &ey).unwrap(), c.zero());

    // The polar coordinates of a rectangular point, and back.
    let pt = dg.point(&polar, &[c.integer(1), c.zero()]).unwrap();
    assert_eq!(dg.call(&x, &[Some(pt.clone())]).unwrap(), c.one());
    assert_eq!(dg.call(&y, &[Some(pt)]).unwrap(), c.zero());
    let det = dg.jacobian_determinant(&polar, &rect, None).unwrap();
    let rho = dg.coord_symbols(&polar).unwrap()[0].clone();
    assert_eq!(c.simplify(&det, Default::default()).unwrap(), rho);
}

#[test]
fn products_and_metric() {
    let c = Context::new();
    bela_engine::install_all();
    let k = classes();
    let dg = Dg::new(&c, &k);
    let (rect, _) = r2(&dg);
    let forms = dg.base_fields(&rect, Role::Differential).unwrap();
    let vectors = dg.base_fields(&rect, Role::BaseVectorField).unwrap();
    let tp = |a: &Expr, b: &Expr| {
        dg.tensor_product(Role::TensorProduct, &[a.clone(), b.clone()])
            .unwrap()
    };
    let wp = dg
        .tensor_product(Role::WedgeProduct, &[forms[0].clone(), forms[1].clone()])
        .unwrap();
    // dx^dy(e_x, e_y) = 1, dx^dy(e_y, e_x) = -1
    let v = |i: usize| Some(vectors[i].clone());
    assert_eq!(dg.call(&wp, &[v(0), v(1)]).unwrap(), c.one());
    assert_eq!(dg.call(&wp, &[v(1), v(0)]).unwrap(), c.integer(-1));
    // The flat metric has no curvature.
    let metric = c
        .add([tp(&forms[0], &forms[0]), tp(&forms[1], &forms[1])])
        .unwrap();
    let m = dg.twoform_to_matrix(&metric).unwrap();
    assert_eq!(m, vec![vec![c.one(), c.zero()], vec![c.zero(), c.one()]]);
    let (ricci, shape) = dg.ricci_components(&metric).unwrap();
    assert_eq!(shape, vec![2, 2]);
    assert!(ricci.iter().all(Expr::is_zero));
}
