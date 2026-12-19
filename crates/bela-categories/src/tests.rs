use super::grid::{DiagramGrid, Hints};
use super::xypic::{Latex, Settings};
use super::*;
use crate::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind};
use crate::{Context, Expr, Result};

struct Plain;

impl OpaqueDef for Plain {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn class(name: &str) -> OpaqueClass {
    let spec = ClassSpec {
        name: name.into(),
        class_key: (5, 0),
        kind: OpaqueKind::Basic,
        precedence: None,
        given: vec![],
        fact_hooks: 0,
        hooks: 0,
    };
    OpaqueClass::new(spec, Box::new(Plain)).unwrap()
}

fn classes() -> Classes {
    Classes::new(
        class("IdentityMorphism"),
        class("NamedMorphism"),
        class("CompositeMorphism"),
        class("Diagram"),
        class("Dict"),
        class("Class"),
    )
}

struct Names;

impl Latex for Names {
    fn object(&self, e: &Expr) -> Result<String> {
        Ok(e.to_string())
    }
    fn name(&self, name: &str) -> Result<String> {
        Ok(name.to_string())
    }
}

#[test]
fn closure_adds_identities_and_composites() {
    bela_sets::install();
    let ctx = Context::new();
    let cls = classes();
    let cat = Cat::new(&ctx, &cls);
    let (a, b, c) = (ctx.symbol("A"), ctx.symbol("B"), ctx.symbol("C"));
    let f = cat.named_str(&a, &b, "f").unwrap();
    let g = cat.named_str(&b, &c, "g").unwrap();
    let d = cat
        .diagram(Some(&Morphisms::List(vec![f.clone(), g.clone()])), None)
        .unwrap();
    // f, id_A, id_B, g, id_C, g*f.
    assert_eq!(d.premises.len(), 6);
    assert!(d.premises.contains_key(&cat.compose(&g, &f).unwrap()));
    assert_eq!(ctx.set_elements(&d.objects).unwrap().len(), 3);
}

#[test]
fn a_line_is_laid_out_and_drawn() {
    bela_sets::install();
    let ctx = Context::new();
    let cls = classes();
    let cat = Cat::new(&ctx, &cls);
    let (a, b, c) = (ctx.symbol("A"), ctx.symbol("B"), ctx.symbol("C"));
    let f = cat.named_str(&a, &b, "f").unwrap();
    let g = cat.named_str(&b, &c, "g").unwrap();
    let d = cat
        .diagram(Some(&Morphisms::List(vec![f, g])), None)
        .unwrap();
    let grid = DiagramGrid::new(&cat, &d, None, &Hints::default()).unwrap();
    let cells: Vec<Option<String>> = grid
        .grid
        .cells()
        .map(|(_, c)| c.as_ref().map(ToString::to_string))
        .collect();
    assert_eq!(
        cells,
        [Some("A".into()), Some("B".into()), None, Some("C".into())]
    );
    let objects = ctx.set_elements(&d.objects).unwrap();
    let s = cat
        .xypic_draw(
            &Settings::default(),
            &objects,
            &grid.grid,
            &grid.morphisms,
            &[],
            "",
            &Names,
            &mut |_, _| Ok(()),
        )
        .unwrap();
    assert_eq!(
        s,
        "\\xymatrix{\nA \\ar[r]^{f} & B \\ar[d]^{g} \\\\\n& C \n}\n"
    );
}
