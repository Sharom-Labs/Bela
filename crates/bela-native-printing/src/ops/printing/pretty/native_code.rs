//! Exact source in the native vocabulary. The dialect's structural printer
//! is not a fallback: an absent constructor must not produce different code.
use crate::runtime_services::{PATTERN_SOURCE, PatternSource, PatternSourceOption};
use crate::{Ctx, Value, bind::run_op, ops::find};
use bela_assumptions_typed::{FunctionDeclaration, declare_scripted_symbol, native_symbol};
use bela_core::function::FunctionHead;
use bela_core::{Compound, Error, Expr, Func, Node, Number, Result, Special};
use bela_polytools::prelude::NativeRootOrderContext;
use bela_printing::py_str_repr;

mod functions;
mod readable;
use functions::{function, unary};

pub(super) fn to_python(c: &Ctx<'_>, e: &Expr) -> Result<String> {
    readable::to_python(c, e)
}

/// Provisional (tracker T0444): how exact code names a node that only the
/// SymPy dialect can construct, such as a symbol without a domain.
const DIALECT: &str = "to_native(sympy_bela.sympy.";

pub(super) fn repr(c: &Ctx<'_>, e: &Expr) -> Result<String> {
    let text = code(c, e)?;
    if matches!(e.as_number(), Some(Number::Rational(_)))
        || matches!(e.node(), Node::Special(Special::ImaginaryUnit))
        || text.starts_with("Expression(")
        || text.starts_with(DIALECT)
        || matches!(e.node(), Node::Symbol(s) if s.is_wild() || s.scripted_name().is_some())
    {
        Ok(text)
    } else {
        Ok(format!("Expression({text})"))
    }
}

fn unsupported(e: &Expr) -> Error {
    Error::NotImplemented(format!(
        "no exact native code spelling for {}; use str() or to_latex() for display",
        bela_core::order::class_name(e)
    ))
}

fn undefined_function_source(h: &FunctionHead) -> Option<String> {
    if h.is_undefined() && h.given().is_empty() && h.def().is_none() {
        let arity = h
            .nargs()
            .map_or_else(String::new, |nargs| format!(", nargs={nargs:?}"));
        Some(format!(
            "sympy_bela.sympy.Function({}{arity})",
            py_str_repr(h.name())
        ))
    } else {
        None
    }
}

fn code(c: &Ctx<'_>, e: &Expr) -> Result<String> {
    bela_core::recursion::nested(|| code_inner(c, e))?
}

fn code_inner(c: &Ctx<'_>, e: &Expr) -> Result<String> {
    let cx = c.core;
    use bela_core::dimension::units::{kind, offset_name, offset_view, unit_name};
    if e.has_units() {
        if let Some(name) = unit_name(e).or_else(|| offset_name(e)) {
            let (module, name) = name.split_once('.').unwrap_or(("si", name));
            return Ok(format!("sympy_bela.units.{module}.{name}"));
        }
        if let Some((name, _)) = kind(e) {
            return Ok(format!("sympy_bela.units.{name}"));
        }
        if let Some((unit, value, _)) = offset_view(e) {
            return Ok(format!("Expression({}).convert_units({})", code(c, value)?, code(c, unit)?));
        }
    }
    match e.node() {
        Node::Number(Number::Integer(i)) => Ok(i.to_string()),
        Node::Number(Number::Rational(r)) => Ok(format!("Rational({}, {})", r.numer(), r.denom())),
        // A bare float would raise on reading back (floats are opt-in).
        Node::Number(Number::Float(f)) if cx.float(f.value()) == *e => {
            Ok(format!("Float({:?})", f.value()))
        }
        Node::Special(Special::NegativeInfinity) => Ok(format!("-{}", literal("infinity"))),
        Node::Special(Special::ImaginaryUnit) => Ok("I".into()),
        Node::Special(s) => held(c, e, special(*s).map(str::to_owned)),
        Node::Symbol(s) if let Some(scripted) = s.scripted_name() => {
            let quantity = s.quantity_kind().and_then(kind);
            let domain = if is_plain_native_symbol(e) && quantity.is_none() {
                None
            } else {
                s.declared_domain().map(|d| code(c, d)).transpose()?
            };
            let mut source = scripted.source(domain.as_deref());
            if let Some((name, _)) = quantity {
                source.pop();
                source.push_str(&format!(", quantity=sympy_bela.units.{name})"));
            }
            Ok(source)
        }
        Node::Symbol(s) if let Some((name, _)) = s.quantity_kind().and_then(kind)
            && let Some(domain) = s.declared_domain() => Ok(format!(
            "Symbol({}, domain={}, quantity=sympy_bela.units.{name})",
            py_str_repr(s.name()), code(c, domain)?,
        )),
        // The plain native symbol (domain Complexes) is `Symbol(name)`.
        Node::Symbol(s) if is_plain_native_symbol(e) => {
            Ok(format!("Symbol({})", py_str_repr(s.name())))
        }
        Node::Symbol(s) if let Some(domain) = s.declared_domain() => Ok(format!(
            "Symbol({}, domain={})",
            py_str_repr(s.name()),
            code(c, domain)?
        )),
        Node::Symbol(s) if let Some(wild) = s.wild() => {
            let options = if wild.properties.is_empty() && wild.exclude.is_empty() {
                Vec::new()
            } else {
                let source = crate::registry::service::<PatternSource>(PATTERN_SOURCE)
                    .ok_or_else(|| unsupported(e))?;
                source(c, e).ok_or_else(|| unsupported(e))?
            };
            if s.name() == "..." {
                return if options.is_empty() {
                    Ok("...".into())
                } else {
                    Err(unsupported(e))
                };
            }
            let (prefix, name) = s
                .name()
                .strip_prefix('*')
                .map_or(("", s.name()), |name| ("*", name));
            let mut text = format!("{prefix}PatternVariable({name:?}");
            for option in options {
                match option {
                    PatternSourceOption::MatchName(name) => {
                        text.push_str(&format!(", matches={name}"))
                    }
                    PatternSourceOption::MatchFunction(head) => {
                        let spelling = if let Some(d) = FunctionDeclaration::of(&head) {
                            functions::declared_function(c, head.name(), d)?
                        } else {
                            undefined_function_source(&head).ok_or_else(|| unsupported(e))?
                        };
                        text.push_str(&format!(", matches={spelling}"));
                    }
                    PatternSourceOption::MatchHead(template) => text.push_str(&format!(
                        ", matches=Expression({}).head",
                        code(c, &template)?
                    )),
                    PatternSourceOption::Default(value) => {
                        text.push_str(&format!(", default={}", code(c, &value)?))
                    }
                }
            }
            text.push(')');
            Ok(text)
        }
        Node::Symbol(s) if same(cx.symbol_with(s.name(), s.given()), e) => {
            let mut text = format!("{DIALECT}Symbol({}", py_str_repr(s.name()));
            for (fact, value) in s.given() {
                text.push_str(&format!(", {}={}", fact.name(), boolean(*value)));
            }
            Ok(text + "))")
        }
        Node::Symbol(_) => Err(unsupported(e)),
        Node::Add(_) | Node::Mul(_) => assoc(c, e),
        Node::Pow([base, exponent]) if !e.needs_host() && same(cx.pow(base, exponent), e) => {
            Ok(format!(
                "(Expression({}) ** ({}))",
                code(c, base)?,
                code(c, exponent)?
            ))
        }
        Node::Pow([base, exponent]) if !e.needs_host() && cx.raw_pow(base, exponent) == *e => {
            Ok(format!(
                "Expression(hold({}) ** hold({}))",
                code(c, base)?,
                code(c, exponent)?
            ))
        }
        Node::Pow(_) => generic(c, e),
        Node::Compound(k @ (Compound::Equality | Compound::Unequality), args)
            if let [a, b] = args.as_ref() =>
        {
            if !e.needs_host() && same(cx.relational(*k, a, b), e) {
                let method = if *k == Compound::Equality {
                    "equal_to"
                } else {
                    "not_equal_to"
                };
                Ok(format!(
                    "Expression({}).{method}({})",
                    code(c, a)?,
                    code(c, b)?
                ))
            } else {
                generic(c, e)
            }
        }
        Node::Compound(k, _)
            if k.is_singleton_set()
                && matches!(
                    k.name(),
                    "Integers"
                        | "Rationals"
                        | "Reals"
                        | "Complexes"
                        | "ExtendedReals"
                        | "Algebraics"
                        | "EmptySet"
                        | "UniversalSet"
                        | "RiemannSphere"
                        | "Irrationals"
                        | "Transcendentals"
                ) =>
        {
            Ok(k.name().into())
        }
        Node::Compound(Compound::Contains, args)
            if !e.needs_host()
                && let [value, set] = args.as_ref() =>
        {
            let op = find("native._set_apply").ok_or_else(|| unsupported(e))?;
            let args = vec![
                Value::Expr(set.clone()),
                Value::str("contains"),
                Value::Expr(value.clone()),
            ];
            if !run_op(c, op, args, vec![]).is_ok_and(|r| r.as_expr() == Some(e)) {
                return Err(unsupported(e));
            }
            Ok(format!("{}.contains({})", code(c, set)?, code(c, value)?))
        }
        Node::Compound(Compound::Interval, _) => {
            let iv = cx.iv(e).ok_or_else(|| unsupported(e))?;
            let infinite = |x: &Expr, s: Special| matches!(x.node(), Node::Special(k) if *k == s);
            if iv.start.is_zero() && infinite(&iv.end, Special::Infinity) && iv.ro {
                return Ok((if iv.lo {
                    "PositiveReals"
                } else {
                    "NonNegativeReals"
                })
                .into());
            }
            if iv.end.is_zero() && infinite(&iv.start, Special::NegativeInfinity) && iv.lo {
                return Ok((if iv.ro {
                    "NegativeReals"
                } else {
                    "NonPositiveReals"
                })
                .into());
            }
            let mut text = format!("Interval({}, {}", code(c, &iv.start)?, code(c, &iv.end)?);
            if iv.lo {
                text.push_str(", left_open=True");
            }
            if iv.ro {
                text.push_str(", right_open=True");
            }
            text.push(')');
            Ok(text)
        }
        Node::Compound(Compound::FiniteSet, args) => {
            Ok(format!("FiniteSet({})", arguments(c, args)?))
        }
        Node::Compound(Compound::CRootOf, args) if let [polynomial, _] = args.as_ref() => {
            let index = cx.rootof_native_index(e).map_err(|_| unsupported(e))?;
            // The root's variable is bound: it is stored as a plain symbol
            // and spelled as the native one, which rebuilds the same root.
            let pairs = cx
                .free_symbols(polynomial)
                .into_iter()
                .filter_map(|s| match s.node() {
                    Node::Symbol(y)
                        if y.declared_domain().is_none()
                            && y.given().is_empty()
                            && y.subclass().is_none() =>
                    {
                        Some(native_symbol(cx, y.name()).map(|n| (s.clone(), n)))
                    }
                    _ => None,
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(format!(
                "PolynomialRoot({}, index={index})",
                code(c, &cx.xreplace_pairs_pub(polynomial, &pairs))?
            ))
        }
        Node::Func(Func::Piecewise, branches) if !e.needs_host() => piecewise(c, e, branches),
        Node::Func(f, args) if !e.needs_host() => function(c, e, *f, args),
        // A named defined function (haversine) is spelled by its native
        // operation, when that operation rebuilds it exactly.
        Node::Apply(h, args) if !e.needs_host() && h.defined_function().is_some() => {
            let op = find(&format!("native.{}", h.name())).ok_or_else(|| unsupported(e))?;
            let values = args.iter().cloned().map(Value::Expr).collect();
            if !run_op(c, op, values, vec![]).is_ok_and(|r| r.as_expr() == Some(e)) {
                return Err(unsupported(e));
            }
            Ok(format!("{}({})", h.name(), arguments(c, args)?))
        }
        Node::Compound(k, args)
            if !e.needs_host()
                && let Some(operator) = ordering(*k)
                && let [a, b] = args.as_ref()
                && same(cx.relational(*k, a, b), e) =>
        {
            Ok(format!(
                "(Expression({}) {operator} ({}))",
                code(c, a)?,
                code(c, b)?
            ))
        }
        Node::Compound(k @ (Compound::And | Compound::Or), args)
            if !e.needs_host()
                && args.len() >= 2
                && same(cx.and_or(*k == Compound::And, args.to_vec()), e) =>
        {
            let pieces = args
                .iter()
                .map(|a| Ok(format!("Expression({})", code(c, a)?)))
                .collect::<Result<Vec<_>>>()?;
            let operator = if *k == Compound::And { " & " } else { " | " };
            Ok(format!("({})", pieces.join(operator)))
        }
        Node::Compound(Compound::Derivative, args) if !e.needs_host() => derivative(c, e, args),
        Node::Compound(Compound::Subs, args) if !e.needs_host() => match derivative_at(c, args)? {
            Some(text) => Ok(text),
            None => generic(c, e),
        },
        Node::Apply(h, args)
            if !e.needs_host()
                && let Some(declaration) = FunctionDeclaration::of(h)
                && same(cx.apply(h, args), e) =>
        {
            Ok(format!(
                "{}({})",
                functions::declared_function(c, h.name(), declaration)?,
                arguments(c, args)?
            ))
        }
        // A compatibility head must not look up the native declaration of
        // the same name: the two views have independent name spaces.
        Node::Apply(h, args)
            if !e.needs_host()
                && let Some(head) = undefined_function_source(h) =>
        {
            Ok(format!("to_native({head}({}))", arguments(c, args)?))
        }
        // A float's precision is not recoverable from its digits alone.
        Node::Number(_) => Err(unsupported(e)),
        _ => generic(c, e),
    }
}

/// The Python operator of an ordering relation.
fn ordering(k: Compound) -> Option<&'static str> {
    Some(match k {
        Compound::StrictLessThan => "<",
        Compound::LessThan => "<=",
        Compound::StrictGreaterThan => ">",
        Compound::GreaterThan => ">=",
        _ => return None,
    })
}

/// The `(variable, count)` pairs of a `Derivative` node's arguments.
fn variable_counts(args: &[Expr]) -> Option<Vec<(Expr, Expr)>> {
    args.get(1..)?
        .iter()
        .map(|t| match t.args() {
            [v, n] => Some((v.clone(), n.clone())),
            _ => None,
        })
        .collect()
}

/// `variables` and `order=` of `e.derivative(...)` for `(variable, count)`
/// pairs: `x`, `x, order=2`, or `x, y, order=(2, 1)`.
fn derivative_arguments(c: &Ctx<'_>, counts: &[(Expr, Expr)]) -> Result<String> {
    let mut variables = Vec::new();
    let mut orders = Vec::new();
    for (v, n) in counts {
        variables.push(code(c, v)?);
        orders.push(code(c, n)?);
    }
    let mut text = variables.join(", ");
    if counts.iter().any(|(_, n)| !n.is_one()) {
        if let [order] = orders.as_slice() {
            text.push_str(&format!(", order={order}"));
        } else {
            text.push_str(&format!(", order=({})", orders.join(", ")));
        }
    }
    Ok(text)
}

/// `Expression(f).derivative(x, order=n)`, when differentiating rebuilds
/// the node (an unevaluated placeholder of something differentiable does
/// not, and is spelled by the generic path).
fn derivative(c: &Ctx<'_>, e: &Expr, args: &[Expr]) -> Result<String> {
    let (Some(body), Some(counts)) = (args.first(), variable_counts(args)) else {
        return generic(c, e);
    };
    if counts.is_empty() || !same(c.core.derivative(body, &counts, true), e) {
        return generic(c, e);
    }
    Ok(format!(
        "Expression({}).derivative({})",
        code(c, body)?,
        derivative_arguments(c, &counts)?
    ))
}

/// `Subs(Derivative(f, x), x, p)` is `Expression(f).derivative(x, at=p)`.
fn derivative_at(c: &Ctx<'_>, args: &[Expr]) -> Result<Option<String>> {
    let [d, old, new] = args else {
        return Ok(None);
    };
    let (Node::Compound(Compound::Derivative, dargs), [x], [point]) =
        (d.node(), old.args(), new.args())
    else {
        return Ok(None);
    };
    let (Some(body), Some(counts)) = (dargs.first(), variable_counts(dargs)) else {
        return Ok(None);
    };
    if counts.len() != 1 || counts[0].0 != *x || !same(c.core.derivative(body, &counts, true), d) {
        return Ok(None);
    }
    Ok(Some(format!(
        "Expression({}).derivative({}, at={})",
        code(c, body)?,
        derivative_arguments(c, &counts)?,
        code(c, point)?
    )))
}

/// Native math syntax checked to read back to `e`: the held structural
/// spelling, then the dialect's text held (`gamma(x)`, `sign(x)`), then the
/// same text parsed and evaluated (`gamma(2/3)`, whose held `2/3` is a
/// quotient, not a rational), then the dialect's own call.
fn generic(c: &Ctx<'_>, e: &Expr) -> Result<String> {
    if let Ok(text) = held(c, e, held_text(e)) {
        return Ok(text);
    }
    let text = bela_printing::to_str_checked(e).map_err(|_| unsupported(e))?;
    if let Ok(spelled) = held(c, e, Some(text.clone())) {
        return Ok(spelled);
    }
    let released = bela_parsing::sympy::parse_held_with_scripts(c.core, &text, native_symbol, declare_scripted_symbol)
        .ok()
        .and_then(|syntax| c.core.doit(&syntax).ok());
    if released.is_some_and(|r| r == *e) {
        return Ok(format!("Expression.parse({})", py_str_repr(&text)));
    }
    match e.node() {
        // A function of symbols native math text cannot name.
        Node::Func(f, args) if !e.needs_host() && same(c.core.func(*f, args), e) => Ok(format!(
            "{DIALECT}{}({}))",
            bela_core::order::class_name(e),
            arguments(c, args)?
        )),
        _ => Err(unsupported(e)),
    }
}

fn same(result: Result<Expr>, e: &Expr) -> bool {
    result.is_ok_and(|result| result == *e)
}

fn arguments(c: &Ctx<'_>, args: &[Expr]) -> Result<String> {
    Ok(args
        .iter()
        .map(|a| code(c, a))
        .collect::<Result<Vec<_>>>()?
        .join(", "))
}

fn assoc(c: &Ctx<'_>, e: &Expr) -> Result<String> {
    if e.needs_host() {
        return Err(unsupported(e));
    }
    let is_add = matches!(e.node(), Node::Add(_));
    let cx = c.core;
    let args = bela_core::order::sympy_args(e);
    let [first, rest @ ..] = args.as_slice() else {
        return Err(unsupported(e));
    };
    let folded = rest.iter().try_fold(first.clone(), |a, b| {
        if is_add {
            cx.add([a, b.clone()])
        } else {
            cx.mul([a, b.clone()])
        }
    });
    if !same(folded, e) {
        let written = rest.iter().try_fold(first.clone(), |a, b| {
            if is_add {
                cx.add_unevaluated(vec![a, b.clone()])
            } else {
                cx.mul_unevaluated(vec![a, b.clone()])
            }
        });
        if same(written, e) {
            let pieces = args
                .iter()
                .map(|a| Ok(format!("hold({})", code(c, a)?)))
                .collect::<Result<Vec<_>>>()?;
            return Ok(format!(
                "Expression({})",
                pieces.join(if is_add { " + " } else { " * " })
            ));
        }
        return generic(c, e);
    }
    if !is_add
        && let [coefficient, factor] = e.args()
        && let Some(Number::Rational(r)) = coefficient.as_number()
    {
        let factor = format!("Expression({})", code(c, factor)?);
        let n = r.numer();
        let d = r.denom();
        return Ok(match n.to_i64() {
            Some(1) => format!("({factor}/{d})"),
            Some(-1) => format!("(-{factor}/{d})"),
            _ => format!("({n}*{factor}/{d})"),
        });
    }
    let mut text = format!("(Expression({})", code(c, first)?);
    for a in rest {
        text.push_str(if is_add { " + (" } else { " * (" });
        text.push_str(&code(c, a)?);
        text.push(')');
    }
    text.push(')');
    Ok(text)
}

fn piecewise(c: &Ctx<'_>, e: &Expr, branches: &[Expr]) -> Result<String> {
    if !same(c.core.func(Func::Piecewise, branches), e) {
        return generic(c, e);
    }
    let mut entries = Vec::new();
    for (i, branch) in branches.iter().enumerate() {
        let [value, guard] = branch.args() else {
            return Err(unsupported(e));
        };
        if i + 1 == branches.len() && matches!(guard.node(), Node::Special(Special::True)) {
            entries.push(format!("otherwise={}", code(c, value)?));
        } else {
            entries.push(format!("({}, {})", code(c, value)?, code(c, guard)?));
        }
    }
    Ok(format!("Piecewise({})", entries.join(", ")))
}

fn boolean(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}

fn special(s: Special) -> Option<&'static str> {
    match s {
        Special::True => Some("true"),
        Special::False => Some("false"),
        _ => bela_core::native_names::CONSTANTS
            .iter()
            .find_map(|&(constant, name)| (constant == s).then_some(name)),
    }
}

fn literal(text: &str) -> String {
    format!(
        "Expression(Expression.parse({}, hold=True))",
        py_str_repr(text)
    )
}

/// Whether `e` is the native symbol of its name (see
/// [`native_symbol`]), which reads back from its name.
fn is_plain_native_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(s) if matches!(s.declared_domain().map(Expr::node), Some(Node::Compound(Compound::Complexes, _))))
}

fn held(c: &Ctx<'_>, e: &Expr, text: Option<String>) -> Result<String> {
    // A checked spelling matters: held parsing can preserve *order*, not
    // reconstruct, e.g., a dialect-only symbol with assumption flags.
    match text {
        Some(text)
            if bela_parsing::sympy::parse_held_with_scripts(c.core, &text, native_symbol, declare_scripted_symbol)
                .is_ok_and(|r| r == *e) =>
        {
            Ok(literal(&text))
        }
        _ => dialect_held(c, e),
    }
}

/// The node as its dialect class called with `evaluate=False`, for one that
/// holds symbols native math text cannot name.
fn dialect_held(c: &Ctx<'_>, e: &Expr) -> Result<String> {
    let arguments = match e.node() {
        Node::Compound(k, args)
            if matches!(k, Compound::And | Compound::Or | Compound::Not) || k.is_relational() =>
        {
            arguments(c, args)?
        }
        Node::Func(Func::Piecewise, branches) => branches
            .iter()
            .map(|branch| Ok(format!("({})", arguments(c, branch.args())?)))
            .collect::<Result<Vec<_>>>()?
            .join(", "),
        Node::Func(f, args) if args.len() == 1 && unary(*f).is_some() => arguments(c, args)?,
        _ => return Err(unsupported(e)),
    };
    Ok(format!(
        "{DIALECT}{}({arguments}, evaluate=False))",
        bela_core::order::class_name(e)
    ))
}

fn held_text(e: &Expr) -> Option<String> {
    bela_core::recursion::nested(|| held_text_inner(e))
        .ok()
        .flatten()
}

fn held_text_inner(e: &Expr) -> Option<String> {
    let infix = |op: &str, args: &[Expr]| {
        let a = args.iter().map(held_text).collect::<Option<Vec<_>>>()?;
        Some(format!("({})", a.join(op)))
    };
    match e.node() {
        Node::Number(Number::Integer(i)) => Some(i.to_string()),
        Node::Special(s) => special(*s).map(str::to_owned),
        Node::Symbol(s) if let Some(name) = s.scripted_name() => Some(name.source(None)),
        Node::Symbol(s)
            if s.subclass().is_none()
                && (s.declared_domain().is_none() && s.given().is_empty()
                    || s.declared_domain().is_some_and(|d| {
                        matches!(d.node(), Node::Compound(Compound::Complexes, _))
                    }))
                && !s.is_wild()
                && !s.is_wild_function()
                && s.dummy_index().is_none() =>
        {
            Some(s.name().into())
        }
        Node::Add(_) => infix(" + ", &bela_core::order::sympy_args(e)),
        Node::Mul(_) => infix(" * ", &bela_core::order::sympy_args(e)),
        Node::Pow(args) => infix(" ** ", args),
        Node::Compound(k, args) if k.is_relational() => infix(
            match k {
                Compound::Equality => " == ",
                Compound::Unequality => " != ",
                Compound::StrictLessThan => " < ",
                Compound::LessThan => " <= ",
                Compound::StrictGreaterThan => " > ",
                _ => " >= ",
            },
            args,
        ),
        Node::Compound(Compound::And, args) => infix(" & ", args),
        Node::Compound(Compound::Or, args) => infix(" | ", args),
        Node::Compound(Compound::Not, args) if let [a] = args.as_ref() => {
            Some(format!("~({})", held_text(a)?))
        }
        Node::Func(Func::Piecewise, branches) => {
            let mut fields = Vec::new();
            for branch in branches {
                let [a, b] = branch.args() else {
                    return None;
                };
                fields.push(format!("({}, {})", held_text(a)?, held_text(b)?));
            }
            Some(format!("Piecewise({})", fields.join(", ")))
        }
        Node::Func(f, args) if let [x] = args.as_ref() => {
            Some(format!("{}({})", unary(*f)?, held_text(x)?))
        }
        _ => None,
    }
}
