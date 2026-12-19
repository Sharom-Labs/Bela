use bela_polytools::prelude::PolyFactorizationContext as _;

use crate::{GroebnerValue, Result};

/// `str(G)` (`StrPrinter._print_GroebnerBasis`): the expressions printed
/// in the basis's order, the generators, the domain and the order.
pub fn groebner_str(g: &GroebnerValue) -> Result<String> {
    use bela_core::display::settings::PrintOrder;
    use bela_core::display::settings::StrSettings;
    use bela_core::display::str::StrPrinter;
    let core = bela_core::Context::global();
    let order = bela_core::order::MonomialOrder::from_name(g.g.order.name())
        .map_or(PrintOrder::Default, |o| PrintOrder::Monomial(o, false));
    let settings = StrSettings {
        order,
        ..StrSettings::default()
    };
    let mut exprs = vec![];
    for p in &g.g.basis {
        let e = core.poly_as_expr(p);
        exprs.push(StrPrinter::new(settings.clone()).print_checked_at(&e, 0, false)?);
    }
    let mut args = vec![format!("[{}]", exprs.join(", "))];
    for x in &g.g.gens {
        args.push(bela_core::display::to_str_checked(x)?);
    }
    args.push(format!("domain='{}'", g.g.dom.name()));
    args.push(format!("order='{}'", g.g.order.name()));
    Ok(format!("GroebnerBasis({})", args.join(", ")))
}

/// What the printers print for a basis value: a `GroebnerBasis` node of
/// `(Tuple(exprs), Tuple(gens))`, as SymPy's `GroebnerBasis.args`, whose
/// str (`_print_GroebnerBasis`) is [`groebner_str`]. The node's class is
/// made for the call (it carries the basis's text).
pub fn printed_node(c: &bela_core::Context, g: &GroebnerValue) -> Result<bela_core::Expr> {
    use bela_core::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};

    struct Node(String);

    impl OpaqueDef for Node {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn str(&self, _e: &bela_core::Expr) -> Option<String> {
            Some(self.0.clone())
        }
    }

    let class = OpaqueClass::new(
        ClassSpec {
            name: "GroebnerBasis".into(),
            // `Basic.class_key()`.
            class_key: (5, 0),
            kind: OpaqueKind::Basic,
            precedence: None,
            given: vec![],
            fact_hooks: 0,
            hooks: hooks::STR,
        },
        Box::new(Node(groebner_str(g)?)),
    )?;
    let exprs: Vec<bela_core::Expr> = g.g.basis.iter().map(|p| c.poly_as_expr(p)).collect();
    let args = [c.tuple(&exprs)?, c.tuple(&g.g.gens)?];
    Ok(c.opaque(&class, &args)?)
}
