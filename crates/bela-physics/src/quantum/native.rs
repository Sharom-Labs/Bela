//! Native built-in quantum classes for clients without a Python runtime.
use super::registry::{QRole, register_class};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{
    Expr,
    opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks},
};
use std::{collections::HashMap, sync::OnceLock};

struct NativeQuantum;
impl OpaqueDef for NativeQuantum {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn str(&self, e: &Expr) -> Option<String> {
        if super::registry::is(e, QRole::HBar) {
            return Some("hbar".into());
        }
        super::print::text(e, false, &mut crate::display::to_str)
    }
    fn evalf(&self, e: &Expr, prec: u32) -> Option<Expr> {
        if !super::registry::is(e, QRole::HBar) {
            return None;
        }
        let value = crate::bela_mp::mpf::from_float(
            1.05457162e-34,
            prec as i64,
            crate::bela_mp::Rnd::Nearest,
        );
        Some(e.context().float_mpf(value, prec as i64, false))
    }
    fn repr(&self, e: &Expr) -> Option<String> {
        super::print::text(e, true, &mut crate::display::srepr)
    }
}

mod specs;
use specs::SPECS;

pub fn class_module(role: QRole) -> Option<&'static str> {
    SPECS.iter().find(|s| s.0 == role).map(|s| s.1)
}

pub(super) fn builtin(role: QRole) -> Option<OpaqueClass> {
    static CLASSES: OnceLock<HashMap<QRole, OpaqueClass>> = OnceLock::new();
    CLASSES
        .get_or_init(|| {
            SPECS
                .iter()
                .map(|&(role, _, roles, commutative, kind)| {
                    let class = OpaqueClass::new(
                        ClassSpec {
                            name: if role == QRole::Wigner3jFn {
                                "Wigner3j"
                            } else {
                                role.name()
                            }
                            .into(),
                            class_key: match role {
                                QRole::HBar => (2, 0),
                                QRole::Wigner3jFn => (4, 0),
                                _ => (5, 0),
                            },
                            kind,
                            precedence: None,
                            given: if role == QRole::HBar {
                                vec![
                                    (crate::assume::Fact::Positive, true),
                                    (crate::assume::Fact::Irrational, true),
                                ]
                            } else {
                                commutative
                                    .map(|b| vec![(crate::assume::Fact::Commutative, b)])
                                    .unwrap_or_default()
                            },
                            fact_hooks: 0,
                            hooks: hooks::STR
                                | hooks::REPR
                                | if role == QRole::HBar { hooks::EVALF } else { 0 },
                        },
                        Box::new(NativeQuantum),
                    )
                    .expect("native quantum class assumptions");
                    register_class(&class, roles.to_vec(), vec![]);
                    (role, class)
                })
                .collect()
        })
        .get(&role)
        .cloned()
}
