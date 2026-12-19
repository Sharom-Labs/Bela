//! Indexed code generation, ported from SymPy 1.14 codeprinter/c/fortran.
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
//! Analysis is exclusively indexed::index_methods; printers only schedule loops.
use super::classes::Family;
use super::{Class, CodePrinter, PrintError, R};
use crate::Expr;
use bela_core::indexed::{
    self, Kind,
    index_methods::{self, Key, Value},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Rate,
    Sort,
    Indices,
    Loops,
    Print,
    SetOrder,
    TermOrder,
}
impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rate => "_rate_index_position",
            Self::Sort => "_sort_optimized",
            Self::Indices => "_get_expression_indices",
            Self::Loops => "_get_loop_opening_ending",
            Self::Print => "_doprint_loops",
            Self::SetOrder | Self::TermOrder => "",
        }
    }
}
pub enum Request<'a> {
    Rate(i64),
    Sort(&'a [Expr], &'a Expr),
    Indices(&'a Expr, Option<&'a Expr>),
    Loops(&'a [Expr]),
    Print(&'a Expr, Option<&'a Expr>),
    SetOrder(&'a [Expr]),
    TermOrder(&'a [Expr]),
}
pub enum Reply {
    Rate(i64),
    Indices(Vec<Expr>),
    Loops(Vec<String>, Vec<String>),
    Text(String),
}
pub type Hook<'a> = Box<dyn FnMut(Method, Request<'_>) -> R<Option<Reply>> + 'a>;

#[derive(Clone, Debug, Default)]
pub enum Strides {
    #[default]
    C,
    F,
    Explicit(Vec<Expr>),
    Invalid,
}
#[derive(Clone, Debug)]
pub struct Layout {
    pub base: Expr,
    pub offset: Expr,
    pub strides: Strides,
}

pub fn contains(e: &Expr) -> bool {
    indexed::kind(e) == Some(Kind::Indexed) || e.args().iter().any(contains)
}
/// `e.has(IndexedBase)`.
pub fn has_base(e: &Expr) -> bool {
    indexed::kind(e) == Some(Kind::Base) || e.args().iter().any(has_base)
}
fn atoms(e: &Expr, out: &mut Vec<Expr>) {
    if indexed::kind(e) == Some(Kind::Indexed) && !out.contains(e) {
        out.push(e.clone());
    }
    for a in e.args() {
        atoms(a, out);
    }
}
fn has(e: &Expr, x: &Expr) -> bool {
    e == x || e.args().iter().any(|a| has(a, x))
}

impl CodePrinter<'_> {
    fn indexed_callback(&mut self, method: Method, request: Request<'_>) -> R<Option<Reply>> {
        if self.skip_indexed_method == Some(method) {
            self.skip_indexed_method = None;
            return Ok(None);
        }
        match self.indexed_hook.as_mut() {
            Some(h) => h(method, request),
            None => Ok(None),
        }
    }

    fn host_set_order(&mut self, xs: Vec<Expr>) -> R<Vec<Expr>> {
        match self.indexed_callback(Method::SetOrder, Request::SetOrder(&xs))? {
            Some(Reply::Indices(xs)) => Ok(xs),
            _ => Ok(xs),
        }
    }
    fn contraction_structure(&mut self, e: &Expr) -> R<index_methods::Structure> {
        let mut failed = None;
        let structure = index_methods::contraction_with_order(e, &mut |xs| {
            self.host_set_order(xs).map_err(|err| {
                failed = Some(err);
                crate::Error::InvalidArgument("indexed set conversion".into())
            })
        });
        if let Some(err) = failed {
            return Err(err);
        }
        let mut structure = structure?;
        for (_, value) in &mut structure {
            if let Value::Terms(xs) = value {
                if let Some(Reply::Indices(ordered)) =
                    self.indexed_callback(Method::TermOrder, Request::TermOrder(xs))?
                {
                    *xs = ordered;
                }
            }
        }
        Ok(structure)
    }
    pub(crate) fn indexed_access(&mut self, name: &str, e: &Expr) -> Option<R<String>> {
        let k = indexed::kind(e)?;
        if !matches!(
            self.class.family(),
            Family::C
                | Family::Fortran
                | Family::Python
                | Family::Js
                | Family::Glsl
                | Family::R
                | Family::Rust
                | Family::Matlab
        ) {
            return None;
        }
        Some((|| match (name, k) {
            // `RustCodePrinter._print_Idx`: the label's name
            ("Idx", Kind::Idx) if self.class.family() == Family::Rust => {
                Ok(match e.args()[0].node() {
                    crate::expr::Node::Symbol(s) => s.name().to_string(),
                    _ => crate::display::to_str(&e.args()[0]),
                })
            }
            ("Idx", Kind::Idx) => self.print(&e.args()[0]),
            ("IndexedBase", Kind::Base) => Ok(crate::display::to_str(&e.args()[0])),
            ("Indexed", Kind::Indexed) => {
                let a = e.args();
                if matches!(
                    self.class.family(),
                    Family::C | Family::Js | Family::Glsl | Family::Rust
                ) {
                    let layout = self
                        .s
                        .indexed_layouts
                        .iter()
                        .find(|l| l.base == a[0])
                        .cloned();
                    let offset = layout
                        .as_ref()
                        .map(|l| l.offset.clone())
                        .unwrap_or_else(|| e.context().int(0));
                    let strides = layout.map(|l| l.strides).unwrap_or_default();
                    let c = e.context();
                    let mut indices = a[1..].to_vec();
                    let strides = match strides {
                            Strides::Explicit(s) => s,
                            Strides::Invalid => return Err(PrintError::UnboundLocal("cannot access local variable 'traversal' where it is not associated with a value".into())),
                            order => {
                                let dims = indexed::shape(e)?.ok_or_else(|| PrintError::Value("missing indexed shape".into()))?;
                                let mut dims = dims.args().to_vec();
                                if matches!(order, Strides::C) { dims.reverse(); indices.reverse(); }
                                let mut shift = c.int(1);
                                let mut s = vec![];
                                for d in dims { s.push(shift.clone()); shift = c.mul([shift, d])?; }
                                s
                            }
                        };
                    let mut terms = vec![offset];
                    for (i, s) in indices.into_iter().zip(strides) {
                        terms.push(c.mul([i, s])?);
                    }
                    let flat = c.add(terms)?;
                    let label = if indexed::kind(&a[0]) == Some(Kind::Base) {
                        &a[0].args()[0]
                    } else {
                        &a[0]
                    };
                    Ok(format!("{}[{}]", self.print(label)?, self.print(&flat)?))
                } else {
                    // Julia's `_print_Indexed` joins the indices with ","
                    let sep = if self.class == Class::Julia {
                        ","
                    } else {
                        ", "
                    };
                    let inds = a[1..]
                        .iter()
                        .map(|i| self.print(i))
                        .collect::<R<Vec<_>>>()?
                        .join(sep);
                    let label = if indexed::kind(&a[0]) == Some(Kind::Base) {
                        &a[0].args()[0]
                    } else {
                        &a[0]
                    };
                    if self.class.family() == Family::Fortran || self.class == Class::Octave {
                        Ok(format!("{}({inds})", self.print(label)?))
                    } else if matches!(self.class.family(), Family::R | Family::Matlab) {
                        Ok(format!("{}[{inds}]", self.print(label)?))
                    } else {
                        Ok(format!("{}[{inds}]", crate::display::to_str(&a[0])))
                    }
                }
            }
            _ => self.str_method(name, e),
        })())
    }

    pub fn rate_index_position(&mut self, position: i64) -> R<i64> {
        if let Some(Reply::Rate(r)) =
            self.indexed_callback(Method::Rate, Request::Rate(position))?
        {
            return Ok(r);
        }
        match self.class.family() {
            Family::C | Family::Js | Family::Glsl | Family::R | Family::Rust | Family::Matlab => {
                Ok(position * 5)
            }
            Family::Fortran => Ok(-position * 5),
            _ => Err(PrintError::NotImplemented(
                "This function must be implemented by subclass of CodePrinter.".into(),
            )),
        }
    }
    pub fn sort_optimized(&mut self, indices: &[Expr], expr: &Expr) -> R<Vec<Expr>> {
        if let Some(Reply::Indices(r)) =
            self.indexed_callback(Method::Sort, Request::Sort(indices, expr))?
        {
            return Ok(r);
        }
        if indices.is_empty() {
            return Ok(vec![]);
        }
        let mut arrays = vec![];
        atoms(expr, &mut arrays);
        let mut scored = indices
            .iter()
            .map(|i| (i.clone(), 0i64))
            .collect::<Vec<_>>();
        for arr in arrays {
            for (pos, ind) in arr.args()[1..].iter().enumerate() {
                if let Some((_, score)) = scored.iter_mut().find(|(i, _)| i == ind) {
                    *score += self.rate_index_position(pos as i64)?;
                }
            }
        }
        scored.sort_by_key(|(_, score)| *score);
        Ok(scored.into_iter().map(|(i, _)| i).collect())
    }
    pub fn expression_indices(&mut self, expr: &Expr, lhs: Option<&Expr>) -> R<Vec<Expr>> {
        if let Some(Reply::Indices(r)) =
            self.indexed_callback(Method::Indices, Request::Indices(expr, lhs))?
        {
            return Ok(r);
        }
        let mut rhs = index_methods::get_indices(expr)?;
        let left = lhs
            .map(index_methods::get_indices)
            .transpose()?
            .unwrap_or_default();
        if !left.is_empty() && rhs.is_empty() {
            rhs = left.clone();
        }
        if rhs.len() != left.len() || rhs.iter().any(|i| !left.contains(i)) {
            return Err(PrintError::Value(format!(
                "lhs indices must match non-dummy rhs indices in {expr}"
            )));
        }
        let rhs = self.host_set_order(rhs)?;
        self.sort_optimized(&rhs, lhs.unwrap_or(expr))
    }
    pub fn loop_opening_ending(&mut self, indices: &[Expr]) -> R<(Vec<String>, Vec<String>)> {
        if let Some(Reply::Loops(a, b)) =
            self.indexed_callback(Method::Loops, Request::Loops(indices))?
        {
            return Ok((a, b));
        }
        if !matches!(
            self.class,
            Class::C99
                | Class::C11
                | Class::Fortran
                | Class::Js
                | Class::Glsl
                | Class::R
                | Class::Rust
                | Class::Octave
                | Class::Julia
        ) {
            return Err(PrintError::NotImplemented(
                "This function must be implemented by subclass of CodePrinter.".into(),
            ));
        }
        let mut open = vec![];
        let mut close = vec![];
        for i in indices {
            let Some((lower, upper)) = indexed::bounds(i) else {
                return Err(PrintError::Other(crate::Error::Attribute(format!(
                    "'{}' object has no attribute 'label'",
                    crate::order::class_name(i)
                ))));
            };
            let (Some(lower), Some(upper)) = (lower, upper) else {
                return Err(PrintError::Type(
                    "unsupported operand type(s) for +: 'NoneType' and 'int'".into(),
                ));
            };
            let c = i.context();
            let var = self.print(&i.args()[0])?;
            let end = self.print(&c.add([upper, c.int(1)])?)?;
            if self.class.family() == Family::Fortran {
                let start = self.print(&c.add([lower, c.int(1)])?)?;
                open.push(format!("do {var} = {start}, {end}"));
                close.push("end do".into());
            } else if self.class == Class::Rust {
                // Rust arrays start at 0 and end at the dimension - 1.
                let start = self.print(&lower)?;
                open.push(format!("for {var} in {start}..{end} {{"));
                close.push("}".into());
            } else if self.class == Class::R {
                // R arrays start at 1 and end at the dimension.
                let start = self.print(&c.add([lower, c.int(1)])?)?;
                open.push(format!("for ({var} in {start}:{end}){{"));
                close.push("}".into());
            } else if self.class.family() == Family::Matlab {
                // Octave and Julia arrays start at 1 and end at the dimension.
                let start = self.print(&c.add([lower, c.int(1)])?)?;
                open.push(format!("for {var} = {start}:{end}"));
                close.push("end".into());
            } else if matches!(
                self.class,
                Class::C99 | Class::C11 | Class::Js | Class::Glsl
            ) {
                let start = self.print(&lower)?;
                let ty = if self.class == Class::Js {
                    "var"
                } else {
                    "int"
                };
                open.push(format!("for ({ty} {var}={start}; {var}<{end}; {var}++){{"));
                close.push("}".into());
            } else {
                return Err(PrintError::NotImplemented(
                    "This function must be implemented by subclass of CodePrinter.".into(),
                ));
            }
        }
        Ok((open, close))
    }
    pub fn doprint_loops(&mut self, expr: &Expr, lhs: Option<&Expr>) -> R<String> {
        if let Some(Reply::Text(r)) =
            self.indexed_callback(Method::Print, Request::Print(expr, lhs))?
        {
            return Ok(r);
        }
        let (indices, structure) = if self.s.contract {
            (
                self.expression_indices(expr, lhs)?,
                self.contraction_structure(expr)?,
            )
        } else {
            (vec![], vec![(Key::None, Value::Terms(vec![expr.clone()]))])
        };
        let (open, close) = self.loop_opening_ending(&indices)?;
        let c = expr.context();
        let initial = structure
            .iter()
            .find_map(|(k, v)| {
                if *k == Key::None {
                    match v {
                        Value::Terms(ts) => Some(c.add(ts.clone())),
                        Value::Single(e) => Some(Ok(e.clone())),
                        _ => None,
                    }
                } else {
                    None
                }
            })
            .transpose()?;
        let text = match initial {
            Some(e) => self.print(&e)?,
            // `StrPrinter.doprint(self, 0)`: the Python int, which only
            // GLSL prints as a float.
            None if self.class == Class::Glsl => "0.0".into(),
            None => self.print(&c.int(0))?,
        };
        let target = lhs
            .map(|l| self.print(l))
            .transpose()?
            .unwrap_or_else(|| "None".into());
        let mut lines = vec![];
        if text != target {
            lines.extend(open.clone());
            lines.push(if lhs.is_some() {
                self.statement(format!("{target} = {text}"))?
            } else {
                text
            });
            lines.extend(close.clone());
        }
        for (key, value) in &structure {
            let Key::Indices(dummies) = key else {
                continue;
            };
            let ordered = self.sort_optimized(dummies, expr)?;
            let (inner, end) = self.loop_opening_ending(&ordered)?;
            let Value::Terms(terms) = value else {
                continue;
            };
            for term in terms {
                if structure.iter().any(|(k,v)| matches!(k, Key::Expr(e) if e == term) && matches!(v, Value::Nested(groups) if groups.iter().any(|g| g.len()!=1 || g[0].0!=Key::None))) {
                    return Err(PrintError::NotImplemented("FIXME: no support for contractions in factor yet".into()));
                }
                let Some(lhs) = lhs else {
                    return Err(PrintError::Assignment(
                        "need assignment variable for loops".into(),
                    ));
                };
                if has(term, lhs) {
                    return Err(PrintError::Value("FIXME: lhs present in rhs,                                this is undefined in CodePrinter".into()));
                }
                lines.extend(open.clone());
                lines.extend(inner.clone());
                let sum = c.add([lhs.clone(), term.clone()])?;
                let rhs = self.print(&sum)?;
                lines.push(self.statement(format!("{target} = {rhs}"))?);
                lines.extend(end.clone());
                lines.extend(close.clone());
            }
        }
        Ok(lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, assume::Fact};
    use bela_core::indexed::construct;
    fn idx(c: &Context, name: &str, n: i64) -> Expr {
        construct(
            c,
            Kind::Idx,
            vec![
                c.symbol_with(name, &[(Fact::Integer, true)]).unwrap(),
                c.int(n),
            ],
            vec![],
        )
        .unwrap()
    }
    fn base(c: &Context, name: &str) -> Expr {
        construct(c, Kind::Base, vec![c.symbol(name)], vec![]).unwrap()
    }
    fn at(c: &Context, b: &Expr, indices: &[Expr]) -> Expr {
        construct(
            c,
            Kind::Indexed,
            std::iter::once(b.clone())
                .chain(indices.iter().cloned())
                .collect(),
            vec![],
        )
        .unwrap()
    }

    #[test]
    fn indexed_codegen_layout_and_optimized_order() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let i = idx(&c, "i", 2);
        let j = idx(&c, "j", 3);
        let b = base(&c, "A");
        let e = at(&c, &b, &[i.clone(), j.clone()]);
        let mut p = CodePrinter::with_defaults(Class::C99);
        p.s.indexed_layouts.push(Layout {
            base: b,
            offset: c.int(7),
            strides: Strides::F,
        });
        assert_eq!(p.print(&e).unwrap(), "A[i + 2*j + 7]");
        assert_eq!(
            p.sort_optimized(&[j.clone(), i.clone()], &e).unwrap(),
            vec![i.clone(), j.clone()]
        );
        let mut p = CodePrinter::with_defaults(Class::Fortran);
        assert_eq!(
            p.sort_optimized(&[i.clone(), j.clone()], &e).unwrap(),
            vec![j, i]
        );
    }
}
