//! `CodePrinter.doprint`: the assignments built for `assign_to`, the
//! printing of containers and code nodes, and the output's header lines
//! (unsupported classes, number constants) and formatting.

use super::classes::Family;
use super::{Class, CodePrinter, Item, PrintError, R, resolve};
use crate::display::to_str;
use crate::expr::{Expr, Func, Node};
use crate::order::{SortKeys, class_name};
use bela_matrices as matrices;
use bela_matrices::MatClass;

impl CodePrinter<'_> {
    /// `self._print(expr)` of `doprint(expr, assign_to)`: the code before
    /// its header lines and formatting.
    pub fn print_body(&mut self, item: &Item, assign_to: Option<&Item>) -> R<String> {
        self.level = 0;
        let item = match assign_to {
            None => item.clone(),
            Some(lhs) => handle_assign_to(item, lhs)?,
        };
        let item = handle_unevaluated_expr(&item);
        let codegen_ast = matches!(&item, Item::Expr(e)
            if bela_codegen::codegen_class(e).is_some_and(|c| c.is_codegen_ast()));
        if self.class == Class::NumExpr
            && !codegen_ast
            && !matches!(item, Item::Assign(..) | Item::Block(_))
        {
            return self.numexpr_evaluate(&item);
        }
        self.print_item(&item)
    }

    /// `_print(NumExprEvaluate(item))`.
    pub(crate) fn numexpr_evaluate(&mut self, item: &Item) -> R<String> {
        self.level += 1;
        let inner = self.print_item(item);
        self.level -= 1;
        let f = self.module_format("numexpr.evaluate");
        Ok(format!("{f}('{}', truediv=True)", inner?))
    }

    /// `doprint`'s output from the printed code: the comments naming the
    /// unsupported classes (`(str(expr), class name)` pairs), the
    /// declarations of the number constants, and the code, formatted.
    pub fn finish(
        &mut self,
        body: &str,
        mut not_supported: Vec<(String, String)>,
        numbers: &[(Expr, Expr)],
    ) -> R<String> {
        let mut lines: Vec<String> = Vec::new();
        if !not_supported.is_empty() {
            let text = format!("Not supported in {}:", self.s.language);
            lines.push(self.comment(&text)?);
            not_supported.sort();
            for (_, t) in &not_supported {
                lines.push(self.comment(t)?);
            }
        }
        let mut consts: Vec<(String, &Expr, &Expr)> = numbers
            .iter()
            .map(|(n, v)| (format!("({}, {})", to_str(n), to_str(v)), n, v))
            .collect();
        consts.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, n, v) in consts {
            lines.push(self.declare_number_const(&to_str(n), v)?);
        }
        lines.extend(python_splitlines(body));
        Ok(self.format_code(lines)?.join("\n"))
    }

    /// `self.doprint(item)` called from a method while printing: the
    /// item's code with its own header lines; the record of unsupported
    /// classes and number constants is cleared afterwards, as SymPy's
    /// `doprint` leaves it.
    pub(crate) fn nested_doprint(&mut self, item: &Item) -> R<String> {
        let level = self.level;
        self.state.not_supported.clear();
        self.state.number_symbols.clear();
        let item = match item {
            Item::PyList(v) => Item::List(v.clone()),
            other => other.clone(),
        };
        let body = self.print_item(&item);
        let ns: Vec<(String, String)> = self
            .state
            .not_supported
            .iter()
            .map(|e| (to_str(e), class_name(e).to_string()))
            .collect();
        let numbers = std::mem::take(&mut self.state.number_symbols);
        let r = body.and_then(|b| self.finish(&b, ns, &numbers));
        self.state.not_supported.clear();
        self.level = level;
        r
    }

    /// The code of a `human=False` `doprint`: formatted, without header
    /// lines.
    /// `_format_code(lines)`.
    pub fn format_lines_list(&mut self, lines: Vec<String>) -> R<Vec<String>> {
        self.format_code(lines)
    }

    pub fn format_lines(&mut self, body: &str) -> R<String> {
        Ok(self.format_code(python_splitlines(body))?.join("\n"))
    }

    /// `doprint(expr, assign_to)` with the printer's own record of the
    /// unsupported classes and number constants.
    pub fn doprint(&mut self, item: &Item, assign_to: Option<&Item>) -> R<String> {
        self.state.not_supported.clear();
        self.state.number_symbols.clear();
        let body = self.print_body(item, assign_to)?;
        let ns: Vec<(String, String)> = self
            .state
            .not_supported
            .iter()
            .map(|e| (to_str(e), class_name(e).to_string()))
            .collect();
        let numbers = std::mem::take(&mut self.state.number_symbols);
        let r = self.finish(&body, ns, &numbers);
        self.state.not_supported.clear();
        r
    }

    /// `_get_statement(s)`.
    pub fn statement(&self, s: String) -> R<String> {
        match self.class.family() {
            Family::Python => Ok(super::python::statement(s)),
            Family::C => Ok(super::c::statement(s)),
            Family::Fortran => Ok(s),
            Family::Matlab => Ok(super::matlab::statement(self, s)),
            Family::Js | Family::R | Family::Maple | Family::Glsl | Family::Rust => {
                Ok(format!("{s};"))
            }
            _ => Err(not_implemented()),
        }
    }

    /// `_get_comment(text)`.
    pub fn comment(&self, text: &str) -> R<String> {
        match self.class.family() {
            Family::Python => Ok(super::python::comment(text)),
            Family::C => Ok(super::c::comment(text)),
            Family::Fortran => Ok(format!("! {text}")),
            Family::Matlab => Ok(super::matlab::comment(self, text)),
            Family::Js | Family::R | Family::Glsl | Family::Rust => Ok(format!("// {text}")),
            Family::Maple => Ok(format!("# {text}")),
            Family::Mathematica => Ok(format!("(* {text} *)")),
            _ => Err(not_implemented()),
        }
    }

    /// `_declare_number_const(name, value)`.
    fn declare_number_const(&mut self, name: &str, value: &Expr) -> R<String> {
        match self.class.family() {
            Family::Python => Ok(super::python::declare_number_const(name, &to_str(value))),
            Family::C => super::c::declare_number_const(self, name, value),
            Family::Fortran => super::fortran::declare_number_const(self, name, value),
            Family::Matlab => Ok(super::matlab::declare_number_const(self, name, value)),
            Family::Js => super::js::declare_number_const(self, name, value),
            Family::R => Ok(format!("{name} = {};", to_str(value))),
            Family::Maple => Ok(format!("{name} := {};", to_str(value))),
            Family::Glsl => Ok(format!("float {name} = {};", to_str(value))),
            Family::Rust => Ok(super::rust::declare_number_const(name, value)),
            _ => Err(not_implemented()),
        }
    }

    /// `_format_code(lines)`.
    fn format_code(&mut self, lines: Vec<String>) -> R<Vec<String>> {
        match self.class.family() {
            Family::Python | Family::Maple | Family::Mathematica => Ok(lines),
            Family::C => Ok(super::c::indent_code(lines)),
            Family::Fortran => Ok(super::fortran::format_code(self, lines)),
            Family::Matlab => Ok(super::matlab::indent_code(
                self.class == Class::Julia,
                lines,
            )),
            Family::Js | Family::R | Family::Glsl => Ok(super::c::indent_code(lines)),
            Family::Rust => Ok(super::rust::indent_code(lines)),
            _ => Err(not_implemented()),
        }
    }
}

fn not_implemented() -> PrintError {
    PrintError::NotImplemented(
        "This function must be implemented by subclass of CodePrinter.".into(),
    )
}

/// The length of a container item, if it is one.
fn seq(item: &Item) -> Option<Vec<Item>> {
    match item {
        Item::PyList(v) | Item::PyTuple(v) | Item::List(v) => Some(v.clone()),
        Item::Expr(e) if matches!(e.node(), Node::Compound(crate::Compound::Tuple, _)) => {
            Some(e.args().iter().cloned().map(Item::Expr).collect())
        }
        // Iterating a matrix gives its entries, row by row.
        Item::Expr(e) if matrices::expressions::is_explicit(e) => {
            let m = crate::matrix_node::to_matrix(e).ok()?;
            Some(m.data.into_iter().map(Item::Expr).collect())
        }
        _ => None,
    }
}

/// `_handle_assign_to(expr, assign_to)`.
/// `_handle_UnevaluatedExpr`: `re(u)` of an `UnevaluatedExpr` `u` of a
/// real expression is `u` (`UnevaluatedExpr.is_real` is always None).
fn handle_unevaluated_expr(item: &Item) -> Item {
    let each = |items: &[Item]| items.iter().map(handle_unevaluated_expr).collect();
    match item {
        Item::Expr(e) => Item::Expr(release_re(e)),
        Item::Str(_) => item.clone(),
        Item::PyList(v) => Item::PyList(each(v)),
        Item::PyTuple(v) => Item::PyTuple(each(v)),
        Item::List(v) => Item::List(each(v)),
        Item::Block(v) => Item::Block(each(v)),
        Item::Dict(v) => Item::Dict(
            v.iter()
                .map(|(k, i)| (release_re(k), handle_unevaluated_expr(i)))
                .collect(),
        ),
        Item::Assign(l, r) => Item::Assign(
            Box::new(handle_unevaluated_expr(l)),
            Box::new(handle_unevaluated_expr(r)),
        ),
        Item::Piecewise(v) => Item::Piecewise(
            v.iter()
                .map(|(i, c)| (handle_unevaluated_expr(i), release_re(c)))
                .collect(),
        ),
    }
}

fn release_re(e: &Expr) -> Expr {
    let unevaluated = |n: &Expr| {
        matches!(
            n.node(),
            Node::Compound(crate::Compound::UnevaluatedExpr, _)
        )
    };
    let nodes = crate::traverse::post_order(std::slice::from_ref(e));
    if !nodes.iter().any(unevaluated) {
        return e.clone();
    }
    let map: crate::hash::ExprMap<Expr> = nodes
        .into_iter()
        .filter_map(|n| match n.node() {
            Node::Func(Func::Re, a)
                if unevaluated(&a[0])
                    && crate::assume::ask(&a[0].args()[0], crate::assume::Fact::Real)
                        == Some(true) =>
            {
                Some((n.clone(), a[0].clone()))
            }
            _ => None,
        })
        .collect();
    e.context().xreplace_one(e, &map)
}

fn handle_assign_to(item: &Item, lhs: &Item) -> R<Item> {
    if let Some(targets) = match lhs {
        Item::PyList(v) | Item::PyTuple(v) => Some(v),
        _ => None,
    } {
        let items = seq(item).unwrap_or_default();
        if items.len() != targets.len() {
            return Err(PrintError::Value(format!(
                "Failed to assign an expression of length {} to {} variables",
                items.len(),
                targets.len()
            )));
        }
        let block: R<Vec<Item>> = items
            .iter()
            .zip(targets)
            .map(|(e, t)| handle_assign_to(e, t))
            .collect();
        return Ok(Item::Block(block?));
    }
    let lhs = match lhs {
        Item::Str(name) => {
            let c = crate::Context::global();
            match item {
                Item::Expr(e) if matrices::is_matrix(e) => {
                    let (r, k) = matrices::shape(e)?;
                    let n = c.intern(Node::Str(name.as_str().into()));
                    Item::Expr(matrices::expressions::matexpr::symbol(c, &n, &r, &k)?)
                }
                _ => Item::Expr(c.symbol(name)),
            }
        }
        Item::Expr(_) => lhs.clone(),
        _ => {
            return Err(PrintError::Type(
                "cannot assign to object of this type".into(),
            ));
        }
    };
    check_assignment(&lhs, item)?;
    Ok(Item::Assign(Box::new(lhs), Box::new(item.clone())))
}

/// `Assignment._check_args(lhs, rhs)`.
fn check_assignment(lhs: &Item, rhs: &Item) -> R<()> {
    let Item::Expr(l) = lhs else {
        return Ok(());
    };
    let assignable = bela_core::indexed::kind(l) == Some(bela_core::indexed::Kind::Indexed)
        || matches!(l.node(), Node::Symbol(_))
        || matches!(
            matrices::expressions::class(l),
            Some(MatClass::MatrixSymbol | MatClass::MatrixElement)
        );
    if !assignable {
        return Err(PrintError::Type(format!(
            "Cannot assign to lhs of type {}.",
            class_name(l)
        )));
    }
    let lhs_mat = matrices::is_matrix(l);
    let rhs_mat = matches!(rhs, Item::Expr(r) if matrices::is_matrix(r));
    if lhs_mat {
        let Item::Expr(r) = rhs else {
            return Err(PrintError::Value(
                "Cannot assign a scalar to a matrix.".into(),
            ));
        };
        if !rhs_mat {
            return Err(PrintError::Value(
                "Cannot assign a scalar to a matrix.".into(),
            ));
        }
        if matrices::shape(l)? != matrices::shape(r)? {
            return Err(PrintError::Value(
                "Dimensions of lhs and rhs do not align.".into(),
            ));
        }
    } else if rhs_mat {
        return Err(PrintError::Value(
            "Cannot assign a matrix to a scalar.".into(),
        ));
    }
    Ok(())
}

/// The `_print_<name>` methods of `StrPrinter` and `CodePrinter` for
/// containers and code nodes.
pub(super) fn call_item(p: &mut CodePrinter, name: &str, item: &Item) -> R<String> {
    match (name, item) {
        ("list" | "List", Item::PyList(v) | Item::List(v) | Item::PyTuple(v)) => {
            if name == "List" && resolve(p.class, "list") != Some(Class::Str) {
                let l = Item::PyList(v.clone());
                return p.print_item(&l);
            }
            Ok(format!("[{}]", print_items(p, v)?))
        }
        ("tuple", Item::PyTuple(v) | Item::PyList(v) | Item::List(v)) => {
            if v.len() == 1 {
                return Ok(format!("({},)", p.print_item(&v[0])?));
            }
            Ok(format!("({})", print_items(p, v)?))
        }
        ("Dict" | "dict", Item::Dict(kv)) => {
            let mut kv: Vec<&(Expr, Item)> = kv.iter().collect();
            let mut keys = SortKeys;
            crate::order::sort_by_key(&mut kv, |(k, _)| keys.key(k));
            let parts: R<Vec<String>> = kv
                .iter()
                .map(|(k, v)| Ok(format!("{}: {}", p.print(k)?, p.print_item(v)?)))
                .collect();
            Ok(format!("{{{}}}", parts?.join(", ")))
        }
        ("str", Item::Str(s)) => Ok(s.clone()),
        ("Assignment", Item::Assign(lhs, rhs)) => assignment(p, lhs, rhs),
        ("CodeBlock", Item::Block(items)) => {
            let parts: R<Vec<String>> = items.iter().map(|i| p.print_item(i)).collect();
            Ok(parts?.join("\n"))
        }
        ("Piecewise", Item::Piecewise(pairs)) => piecewise_items(p, pairs),
        _ => Err(PrintError::NotImplemented(format!(
            "_print_{name} of {}",
            item.class_name()
        ))),
    }
}

fn print_items(p: &mut CodePrinter, v: &[Item]) -> R<String> {
    let parts: R<Vec<String>> = v.iter().map(|i| p.print_item(i)).collect();
    Ok(parts?.join(", "))
}

/// The language's `_print_Piecewise` of pieces that may be assignments.
fn piecewise_items(p: &mut CodePrinter, pairs: &[(Item, Expr)]) -> R<String> {
    if super::python::is_python(p.class) {
        return super::python::piecewise(p, pairs);
    }
    Err(PrintError::NotImplemented("_print_Piecewise".into()))
}

/// `CodePrinter._print_Assignment`.
fn assignment(p: &mut CodePrinter, lhs: &Item, rhs: &Item) -> R<String> {
    if let Item::Expr(r) = rhs
        && let Node::Func(Func::Piecewise, _) = r.node()
    {
        let pairs: Vec<(Item, Expr)> = super::python::pieces(r)
            .into_iter()
            .map(|(e, c)| (Item::Assign(Box::new(lhs.clone()), Box::new(e)), c))
            .collect();
        return p.print_item(&Item::Piecewise(pairs));
    }
    if let (Item::Expr(l), Item::Expr(r)) = (lhs, rhs)
        && matrices::expressions::is(l, MatClass::MatrixSymbol)
    {
        let c = l.context();
        let mut lines = Vec::new();
        for (i, j) in p.traverse_matrix_indices(l)? {
            let (ii, jj) = (c.int(i as i64), c.int(j as i64));
            let el = matrices::expressions::matexpr::element(&c, l, &ii, &jj)?;
            let rv = matrices::expressions::matexpr::getitem(r, &ii, &jj)?;
            let a = Item::Assign(Box::new(Item::Expr(el)), Box::new(Item::Expr(rv)));
            lines.push(p.print_item(&a)?);
        }
        return Ok(lines.join("\n"));
    }
    if matches!(
        p.class.family(),
        Family::C | Family::Fortran | Family::Js | Family::Glsl
    ) && let (Item::Expr(l), Item::Expr(r)) = (lhs, rhs)
        && p.s.contract
        && (super::indexed::contains(l) || super::indexed::contains(r))
    {
        return p.doprint_loops(r, Some(l));
    }
    let l = p.print_item(lhs)?;
    let r = p.print_item(rhs)?;
    p.statement(format!("{l} = {r}"))
}

impl CodePrinter<'_> {
    /// `_traverse_matrix_indices(mat)`: row by row.
    fn traverse_matrix_indices(&self, m: &Expr) -> R<Vec<(usize, usize)>> {
        let (r, c) = matrices::shape(m)?;
        let dim = |x: &Expr| -> R<usize> {
            match x.as_number() {
                Some(crate::Number::Integer(i)) => Ok(i.to_i64().unwrap_or(0).max(0) as usize),
                _ => Err(PrintError::Value("symbolic matrix dimensions".into())),
            }
        };
        let (r, c) = (dim(&r)?, dim(&c)?);
        if self.class == Class::Glsl {
            return Ok(super::glsl::traverse_matrix_indices(self, r, c));
        }
        if matches!(self.class, Class::Octave | Class::Julia) {
            return Ok(super::matlab::traverse_matrix_indices(r, c));
        }
        if self.class == Class::Fortran {
            return Ok(super::fortran::traverse_matrix_indices(r, c));
        }
        Ok((0..r).flat_map(|i| (0..c).map(move |j| (i, j))).collect())
    }
}

/// `str.splitlines()`.
pub(crate) fn python_splitlines(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\n' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => out.push(std::mem::take(&mut cur)),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(std::mem::take(&mut cur));
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}
