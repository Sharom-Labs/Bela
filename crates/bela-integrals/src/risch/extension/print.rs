//! `repr(DE)` and `str(DE)`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::display::to_str;
use crate::expr::{Context, Expr};

use super::{DiffExt, TFunc};

fn list<T>(xs: &[T], f: impl Fn(&T) -> String) -> String {
    let parts: Vec<String> = xs.iter().map(f).collect();
    format!("[{}]", parts.join(", "))
}

fn opt<T>(x: &Option<T>, f: impl Fn(&T) -> String) -> String {
    match x {
        Some(v) => f(v),
        None => "None".into(),
    }
}

fn opt_expr(x: &Option<Expr>) -> String {
    opt(x, to_str)
}

fn tfunc(t: &TFunc) -> String {
    match &t.shown {
        Some(s) => s.clone(),
        None => format!("Lambda({}, {})", to_str(&t.var), to_str(&t.body)),
    }
}

impl DiffExt {
    /// `repr(DE)`: `DifferentialExtension(dict([(attr, value), ...]))`.
    pub fn repr(&self, c: &Context) -> String {
        let poly = |p: &bela_polytools::poly::Poly| c.poly_str(p);
        let mut items: Vec<(&str, String)> = vec![
            ("f", opt_expr(&self.f)),
            ("x", to_str(&self.x)),
            ("T", list(&self.t_list, to_str)),
            ("D", list(&self.d_list, poly)),
            ("fa", opt(&self.fa, poly)),
            ("fd", opt(&self.fd, poly)),
            ("Tfuncs", opt(&self.tfuncs, |v| list(v, tfunc))),
            (
                "backsubs",
                opt(&self.backsubs, |v| {
                    list(v, |(a, b)| format!("({}, {})", to_str(a), to_str(b)))
                }),
            ),
            (
                "exts",
                opt(&self.exts, |v| list(v, |e| opt(e, |s| format!("'{s}'")))),
            ),
            ("extargs", opt(&self.extargs, |v| list(v, opt_expr))),
            ("cases", list(&self.cases, |k| format!("'{}'", k.name()))),
            ("case", format!("'{}'", self.case.name())),
            ("t", to_str(&self.t)),
            ("d", poly(&self.d)),
            ("newf", opt_expr(&self.newf)),
            ("level", self.level.to_string()),
        ];
        if self.ts.is_none() {
            items.push(("ts", "None".into()));
        }
        items.push((
            "dummy",
            opt(&self.dummy, |b| if *b { "True" } else { "False" }.into()),
        ));
        let parts: Vec<String> = items
            .into_iter()
            .map(|(k, v)| format!("('{k}', {v})"))
            .collect();
        format!("DifferentialExtension(dict([{}]))", parts.join(", "))
    }

    /// `str(DE)`: `DifferentialExtension({fa=..., fd=..., D=[...]})`.
    pub fn str(&self, c: &Context) -> String {
        let poly = |p: &bela_polytools::poly::Poly| c.poly_str(p);
        format!(
            "DifferentialExtension({{fa={}, fd={}, D={}}})",
            opt(&self.fa, poly),
            opt(&self.fd, poly),
            list(&self.d_list, poly)
        )
    }
}
