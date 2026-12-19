use crate::core_typed::{Ty, rows};
use std::fmt::Write;

fn result(t: Ty) -> (&'static str, &'static str, &'static str) {
    match t {
        Ty::Expr => ("Expr", "Expr", "expr"),
        Ty::Matrix => ("Matrix", "Matrix", "matrix"),
        Ty::List => ("Vec<Expr>", "List", "list"),
        Ty::Text => ("String", "Text", "text"),
        Ty::Approx => ("Float", "Approx", "approx"),
        _ => unreachable!("judged result type"),
    }
}

/// Emit the source-level Rust entry points from the same typed rows.
pub fn rust_projections() -> String {
    let mut out = String::new();
    for r in rows() {
        writeln!(
            out,
            "#[doc = {:?}]\npub fn {}(ctx:&Context,",
            r.domain, r.name
        )
        .unwrap();
        for &(n, t) in &r.args {
            writeln!(
                out,
                "arg_{n}: {},",
                match t {
                    Ty::Expr | Ty::Symbol => "&Expr",
                    Ty::Matrix => "&Matrix",
                    Ty::List => "&[Expr]",
                    Ty::Size => "u32",
                    Ty::Text => "&str",
                    Ty::Approx => unreachable!(),
                }
            )
            .unwrap();
        }
        let (ty, variant, _) = result(r.result);
        writeln!(out,"minimum:Evidence)->Result<Envelope<{ty}>>{{let r = execute(ctx,bela_operation_schema::core_typed::declaration({:?}).expect(\"admitted typed row\"),&[",r.id).unwrap();
        for &(n, t) in &r.args {
            let s = match t {
                Ty::Expr | Ty::Symbol => format!("Expr(arg_{n}.clone())"),
                Ty::Matrix => format!("Matrix(arg_{n}.clone())"),
                Ty::List => format!("List(arg_{n}.to_vec())"),
                Ty::Size => format!("Size(arg_{n})"),
                Ty::Text => format!("Text(arg_{n}.to_owned())"),
                Ty::Approx => unreachable!(),
            };
            writeln!(out, "NativeValue::{s},").unwrap();
        }
        writeln!(out, "],minimum)?; let NativeValue::{variant}(value)=r.result else {{return Err(Failure::Domain)}}; Ok(Envelope {{ result:value, conditions:r.conditions, evidence:r.evidence, evidence_detail:r.evidence_detail, certificate:r.certificate }})}} ").unwrap();
    }
    out
}

/// Emit PyO3 wrappers for admitted opt-in Python projections.
pub fn python_projections() -> String {
    let mut out = String::new();
    let selected: Vec<_> = rows()
        .iter()
        .filter(|r| r.adapter.starts_with("handover_"))
        .collect();
    for r in &selected {
        let names = r.args.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(",");
        writeln!(out,"#[pyfunction(signature=({names}, *, verified=false, minimum_evidence=None))]\nfn {}(py:Python<'_>,",r.name).unwrap();
        for &(n, t) in &r.args {
            let ty = match t {
                Ty::Expr | Ty::Symbol | Ty::Matrix => "#[pyo3(from_py_with=crate::require)] Expr",
                Ty::Text => "&str",
                Ty::Size => "u32",
                Ty::List => "Vec<Bound<'_, PyAny>>",
                _ => unreachable!(),
            };
            if let Some(expr) = ty.strip_prefix("#[pyo3(from_py_with=crate::require)] ") {
                writeln!(out, "#[pyo3(from_py_with=crate::require)] {n}: {expr},").unwrap();
            } else {
                writeln!(out, "{n}: {ty},").unwrap();
            }
        }
        writeln!(out,"verified:bool, minimum_evidence:Option<&str>)->PyResult<Py<PyAny>>{{let minimum=typed_minimum(verified,minimum_evidence)?; let report=bela::typed_core::{}(crate::ctx(),",r.name).unwrap();
        for &(n, t) in &r.args {
            let arg = match t {
                Ty::Expr | Ty::Symbol => format!("&{n}"),
                Ty::Matrix => {
                    format!("&bela_core::matrix_node::to_matrix(&{n}).map_err(crate::err)?")
                }
                Ty::List => format!("&crate::require_all(&{n})?"),
                Ty::Text | Ty::Size => n.to_owned(),
                _ => unreachable!(),
            };
            writeln!(out, "{arg},").unwrap();
        }
        let encode = match r.result {
            Ty::Expr => "Out",
            Ty::List => "solution_list",
            Ty::Matrix => "|m| Out(bela_core::matrix_node::from_matrix(crate::ctx(), &m))",
            Ty::Text => "core::convert::identity",
            _ => unreachable!(),
        };
        writeln!(
            out,
            "minimum); typed_report(py, report, minimum_evidence.is_some(), {encode}) }}"
        )
        .unwrap();
    }
    writeln!(
        out,
        "fn install_typed(m:&Bound<'_,PyModule>)->PyResult<()>{{"
    )
    .unwrap();
    for r in &selected {
        writeln!(out, "m.add_function(wrap_pyfunction!({},m)?)?;", r.name).unwrap();
    }
    writeln!(out, "Ok(())}}").unwrap();
    out
}
