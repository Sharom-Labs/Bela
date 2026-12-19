//! Native image construction and exact pullback of membership conditions.
use crate::prelude::*;
use bela_core::assume::{Fact, ask};
use bela_core::set_node::{is_true, set_kind};
use bela_core::{Compound, Context, Error, Expr, Func, Node, Result};

use crate::native::{flat_factors, membership, require_set};

pub fn factors(c: &Context, set: &Expr) -> Result<Vec<Expr>> {
    require_set(c, set)?;
    flat_factors(std::slice::from_ref(set))
}

/// Fresh, assumption-free placeholders: the callback cannot pick a sign
/// branch from the first member of the base set or from its sort.
pub fn placeholders(c: &Context, count: usize) -> Result<Vec<Expr>> {
    (0..count)
        .map(|i| c.dummy(Some(&format!("n{i}")), &[], None))
        .collect()
}

pub fn image(c: &Context, bases: Vec<Expr>, variables: &[Expr], body: &Expr) -> Result<Expr> {
    if bases.len() != variables.len() || bases.is_empty() {
        return Err(Error::Type(
            "an image needs one argument per Cartesian factor".into(),
        ));
    }
    for base in &bases {
        require_set(c, base)?;
    }
    if body.needs_host() {
        return Err(Error::Type(
            "the image map must return a native expression".into(),
        ));
    }
    if bases
        .iter()
        .any(|set| set_kind(set) == Some(Compound::EmptySet))
    {
        return Ok(c.set_singleton(Compound::EmptySet));
    }
    if let ([base], [variable]) = (bases.as_slice(), variables)
        && let Some(canonical) = lattice::affine_image(c, base, variable, body)?
    {
        return Ok(canonical);
    }
    // Both parity classes occur in each of these sets, so the image of
    // (-1)**n is exactly two points; iteration can terminate after both.
    if let ([base], [variable], Node::Pow([minus_one, exponent])) =
        (bases.as_slice(), variables, body.node())
        && lattice::integer_base(base).is_some()
        && *minus_one == c.integer(-1)
        && exponent == variable
    {
        return c.finite_set(vec![c.integer(-1), c.one()], true);
    }
    let (variables, body) = lattice::canonical_variables(c, variables, body)?;
    let lambda = c.lambda_new(&c.tuple(&variables)?, &body)?;
    let nominal = c.imageset_new(&lambda, bases.clone())?;
    let small_finite = bases.iter().try_fold(1usize, |acc, base| {
        if set_kind(base) != Some(Compound::FiniteSet) {
            return None;
        }
        acc.checked_mul(base.args().len()).filter(|n| *n <= 1024)
    });
    if small_finite.is_some() && set_kind(&nominal) == Some(Compound::ImageSet) {
        let mut points = Vec::new();
        for point in crate::fancysets::imageset::cartesian(
            &bases.iter().map(|s| s.args().to_vec()).collect::<Vec<_>>(),
        ) {
            points.push(c.lambda_call(&lambda, &point)?);
        }
        return c.finite_set(points, true);
    }
    Ok(nominal)
}

pub fn image_from_lambda(c: &Context, set: &Expr, lambda: &Expr) -> Result<Expr> {
    let bases = factors(c, set)?;
    let (signature, body) = c.lambda_parts(lambda)?;
    if signature.args().len() != bases.len()
        || !signature
            .args()
            .iter()
            .all(|e| matches!(e.node(), Node::Symbol(_)))
    {
        return Err(Error::Type(
            "an image needs one argument per Cartesian factor".into(),
        ));
    }
    image(c, bases, signature.args(), &body)
}

pub fn affine_transform(c: &Context, set: &Expr, number: &Expr, scale: bool) -> Result<Expr> {
    require_set(c, set)?;
    c.check(number)?;
    if ask(number, Fact::Complex) != Some(true) || ask(number, Fact::Finite) != Some(true) {
        return Err(Error::Type(
            "set scaling or shifting requires a finite scalar".into(),
        ));
    }
    // Compose with an existing image instead of nesting a second binder.
    let (bases, variables, body) = if set_kind(set) == Some(Compound::ImageSet) {
        let (signature, body) = c.lambda_parts(&set.args()[0])?;
        (set.args()[1..].to_vec(), signature.args().to_vec(), body)
    } else {
        let mut vars = placeholders(c, 1)?;
        let var = vars.pop().expect("one placeholder");
        (vec![set.clone()], vec![var.clone()], var)
    };
    let body = if scale {
        c.mul([number.clone(), body])?
    } else {
        c.add([body, number.clone()])?
    };
    image(c, bases, &variables, &body)
}

/// `a*x+b` with a certified nonzero finite coefficient. No inverse is
/// manufactured for a possibly constant image.
pub fn unary_affine(c: &Context, set: &Expr) -> Option<(Expr, Expr, Expr)> {
    if set_kind(set) != Some(Compound::ImageSet) {
        return None;
    }
    let [lambda, base] = set.args() else {
        return None;
    };
    let (signature, body) = c.lambda_parts(lambda).ok()?;
    let [x] = signature.args() else { return None };
    if !matches!(x.node(), Node::Symbol(_)) {
        return None;
    }
    let [a, b] = <[Expr; 2]>::try_from(c.linear_coeffs(&body, std::slice::from_ref(x))?).ok()?;
    (ask(&a, Fact::Zero) == Some(false)
        && ask(&a, Fact::Finite) == Some(true)
        && ask(&b, Fact::Finite) == Some(true))
    .then(|| (base.clone(), a, b))
}

fn contains_node(c: &Context, s: &Expr, x: &Expr) -> Result<Expr> {
    c.logic_unevaluated(Compound::Contains, vec![x.clone(), s.clone()])
}

/// An equivalence, not a sufficient condition or a domain approximation.
pub fn to_condition(c: &Context, s: &Expr, x: &Expr) -> Result<Expr> {
    require_set(c, s)?;
    c.check(x)?;
    pullback(c, s, x, 0).or_else(|_| contains_node(c, s, x))
}

fn pullback(c: &Context, s: &Expr, x: &Expr, depth: usize) -> Result<Expr> {
    if depth > 32 {
        return contains_node(c, s, x);
    }
    if let Some((base, a, b)) = unary_affine(c, s)
        && ask(x, Fact::Finite) != Some(false)
    {
        return pullback(c, &base, &c.div(&c.sub(x, &b)?, &a)?, depth + 1);
    }
    match set_kind(s) {
        Some(Compound::Union | Compound::Intersection) => {
            let is_and = set_kind(s) == Some(Compound::Intersection);
            let items = s
                .args()
                .iter()
                .map(|child| {
                    pullback(c, child, x, depth + 1).or_else(|_| contains_node(c, child, x))
                })
                .collect::<Result<_>>()?;
            c.and_or(is_and, items)
        }
        Some(Compound::Complement) => {
            let [a, b] = s.args() else {
                return contains_node(c, s, x);
            };
            c.and_or(
                true,
                vec![
                    pullback(c, a, x, depth + 1)?,
                    c.not(&pullback(c, b, x, depth + 1)?)?,
                ],
            )
        }
        Some(Compound::Interval) => {
            let known = membership(c, s, x)?;
            if matches!(known.node(), Node::Special(_)) {
                return Ok(known);
            }
            let iv = c.iv(s).expect("interval");
            let real = c.set_singleton(Compound::Reals);
            let on_reals = membership(c, &real, x)?;
            // Use a real operand for the bounds so that substituting a
            // nonreal complex value makes the domain guard false rather
            // than trying to order that value.
            let term = if is_true(&on_reals) {
                x.clone()
            } else {
                c.func(Func::Re, std::slice::from_ref(x))?
            };
            let mut conditions = vec![on_reals];
            if !bela_core::set_node::is_neg_oo(&iv.start) {
                conditions.push(c.relational(
                    if iv.lo {
                        Compound::StrictLessThan
                    } else {
                        Compound::LessThan
                    },
                    &iv.start,
                    &term,
                )?);
            }
            if !bela_core::set_node::is_oo(&iv.end) {
                conditions.push(c.relational(
                    if iv.ro {
                        Compound::StrictLessThan
                    } else {
                        Compound::LessThan
                    },
                    &term,
                    &iv.end,
                )?);
            }
            c.and_or(true, conditions)
        }
        Some(Compound::ImageSet) => contains_node(c, s, x),
        Some(Compound::Range | Compound::Naturals | Compound::Naturals0) => {
            match integer_progression(c, s, x)? {
                Some(condition) => Ok(condition),
                None => membership(c, s, x),
            }
        }
        _ => membership(c, s, x),
    }
}

/// An arithmetic progression with exact step and bounds as a lattice
/// membership plus plain bounds: `(Interval(0, 10) & Integers)` (that is,
/// `Range(0, 11)`) gives `Integers.contains(x) & (x >= 0) & (x <= 10)`.
fn integer_progression(c: &Context, s: &Expr, x: &Expr) -> Result<Option<Expr>> {
    use num_traits::Signed;
    use bela_core::set_node::{is_neg_oo, is_oo};
    let known = membership(c, s, x)?;
    if matches!(known.node(), Node::Special(_)) {
        return Ok(Some(known));
    }
    let step = match set_kind(s) {
        Some(Compound::Range) => match s.args() {
            [_, _, step] => step.clone(),
            _ => return Ok(None),
        },
        _ => c.one(),
    };
    let (Ok(lo), Ok(hi)) = (c.set_inf(s), c.set_sup(s)) else {
        return Ok(None);
    };
    let finite = |e: &Expr| lattice::exact(e).is_some();
    let (Some(step_q), true, true) = (
        lattice::exact(&step),
        finite(&lo) || is_neg_oo(&lo),
        finite(&hi) || is_oo(&hi),
    ) else {
        return Ok(None);
    };
    let reference = if finite(&lo) {
        lo.clone()
    } else if finite(&hi) {
        hi.clone()
    } else {
        return Ok(None);
    };
    let integers = c.set_singleton(Compound::Integers);
    let unit = step_q.abs() == num_rational::BigRational::from_integer(1.into());
    let offset = if unit && lattice::exact(&reference).is_some_and(|q| q.is_integer()) {
        x.clone()
    } else {
        c.div(&c.sub(x, &reference)?, &step)?
    };
    let real = c.set_singleton(Compound::Reals);
    // Integer membership makes x real, so the bounds may order re(x).
    let term = if is_true(&membership(c, &real, x)?) {
        x.clone()
    } else {
        c.func(Func::Re, std::slice::from_ref(x))?
    };
    let mut conditions = vec![membership(c, &integers, &offset)?];
    if finite(&lo) {
        conditions.push(c.relational(Compound::GreaterThan, &term, &lo)?);
    }
    if finite(&hi) {
        conditions.push(c.relational(Compound::LessThan, &term, &hi)?);
    }
    c.and_or(true, conditions).map(Some)
}

// Python operator precedence of the native set spellings.
const UNION: u8 = 1;
const SYMMETRIC: u8 = 2;
const INTERSECTION: u8 = 3;
const DIFFERENCE: u8 = 4;
const PRODUCT: u8 = 5;
const ATOM: u8 = 6;

/// Native Python spelling of a set (`str` and `repr` of a native set),
/// separate from the compatibility printer: the operators `|`, `^`, `&`,
/// `-`, `*`, `Interval(a, b, left_open=True)`, `A.power_set()`, named half
/// lines and `2*Integers + 1` images.
pub fn display(set: &Expr) -> String {
    shown(set).0
}

fn wrap((text, level): (String, u8), at_least: u8) -> String {
    if level < at_least {
        format!("({text})")
    } else {
        text
    }
}

fn endpoint(e: &Expr) -> String {
    if bela_core::set_node::is_oo(e) {
        "infinity".into()
    } else if bela_core::set_node::is_neg_oo(e) {
        "-infinity".into()
    } else if let Some(bela_core::Number::Rational(r)) = e.as_number() {
        format!("Rational({}, {})", r.numer(), r.denom())
    } else {
        e.to_string()
    }
}

fn joined(set: &Expr, operator: &str, level: u8) -> (String, u8) {
    let parts = set
        .args()
        .iter()
        .map(|a| wrap(shown(a), level + 1))
        .collect::<Vec<_>>();
    (parts.join(operator), level)
}

fn shown(set: &Expr) -> (String, u8) {
    if let Some(name) =
        crate::native_numbers::half_line_name(set).or_else(|| lattice::integer_set_name(set))
    {
        return (name.into(), ATOM);
    }
    match set_kind(set) {
        Some(Compound::ImageSet) => shown_image(set),
        Some(Compound::Interval) if let Some(iv) = set.context().iv(set) => {
            let mut text = format!("Interval({}, {}", endpoint(&iv.start), endpoint(&iv.end));
            if iv.lo {
                text.push_str(", left_open=True");
            }
            if iv.ro {
                text.push_str(", right_open=True");
            }
            text.push(')');
            (text, ATOM)
        }
        Some(Compound::Union) if set.args().len() >= 2 => joined(set, " | ", UNION),
        Some(Compound::SymmetricDifference) if set.args().len() == 2 => {
            joined(set, " ^ ", SYMMETRIC)
        }
        Some(Compound::Intersection) if set.args().len() >= 2 => joined(set, " & ", INTERSECTION),
        Some(Compound::Complement) if let [a, b] = set.args() => (
            format!(
                "{} - {}",
                wrap(shown(a), DIFFERENCE),
                wrap(shown(b), DIFFERENCE + 1)
            ),
            DIFFERENCE,
        ),
        Some(Compound::ProductSet) if set.args().len() >= 2 => joined(set, " * ", PRODUCT),
        Some(Compound::PowerSet) if let [a] = set.args() => {
            (format!("{}.power_set()", wrap(shown(a), ATOM)), ATOM)
        }
        Some(Compound::FiniteSet) if !set.args().is_empty() => (
            format!(
                "FiniteSet({})",
                set.args()
                    .iter()
                    .map(endpoint)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            ATOM,
        ),
        _ => (set.to_string(), ATOM),
    }
}

/// An image set: `2*Integers + 1`, else `Integers.image(lambda n: ...)`.
fn shown_image(set: &Expr) -> (String, u8) {
    let c = set.context();
    let Some((lambda, bases)) = set.args().split_first() else {
        return (set.to_string(), ATOM);
    };
    if let Some((base, a, b)) = unary_affine(&c, set) {
        let base = display_base(&base);
        let (scale, level) = if a.is_one() {
            (base, ATOM)
        } else {
            (format!("{}*{base}", group_scalar(&a)), PRODUCT)
        };
        return if b.is_zero() {
            (scale, level)
        } else {
            (format!("{scale} + {}", group_scalar(&b)), DIFFERENCE)
        };
    }
    let Ok((signature, body)) = c.lambda_parts(lambda) else {
        return (set.to_string(), ATOM);
    };
    let vars = signature
        .args()
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let bases = bases
        .iter()
        .map(display_base)
        .collect::<Vec<_>>()
        .join(" * ");
    let base = if set.args().len() == 2 {
        bases
    } else {
        format!("({bases})")
    };
    (format!("{base}.image(lambda {vars}: {body})"), ATOM)
}

fn group_scalar(element: &Expr) -> String {
    if matches!(element.node(), Node::Add(_)) {
        format!("({element})")
    } else {
        element.to_string()
    }
}

fn display_base(set: &Expr) -> String {
    if let Some(name) =
        crate::native_numbers::half_line_name(set).or_else(|| lattice::integer_set_name(set))
    {
        return name.into();
    }
    match set_kind(set) {
        Some(Compound::FiniteSet) => format!(
            "FiniteSet({})",
            set.args()
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(Compound::ImageSet) => format!("({})", display(set)),
        Some(
            Compound::Interval
            | Compound::Union
            | Compound::Intersection
            | Compound::Complement
            | Compound::SymmetricDifference
            | Compound::PowerSet,
        ) => wrap(shown(set), ATOM),
        Some(Compound::ProductSet) => format!(
            "({})",
            set.args()
                .iter()
                .map(display_base)
                .collect::<Vec<_>>()
                .join(" * ")
        ),
        _ => set.to_string(),
    }
}

pub(crate) mod lattice;
mod stream;
pub use lattice::subset as lattice_subset;
pub use stream::image_iter;
