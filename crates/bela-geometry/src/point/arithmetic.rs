use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PointArithmeticContext {
    /// `p + other`.
    fn point_add(&self, p: &Expr, other: &GArg) -> Result<Expr>;
    /// `p - other`: `p + [-x for x in other]`.
    fn point_sub(&self, p: &Expr, other: &GArg) -> Result<Expr>;
    /// `p * factor`.
    fn point_mul(&self, p: &Expr, factor: &Expr) -> Result<Expr>;
    /// `p / divisor`.
    fn point_div(&self, p: &Expr, divisor: &Expr) -> Result<Expr>;
    /// `-p`.
    fn point_neg(&self, p: &Expr) -> Result<Expr>;
}

impl PointArithmeticContext for crate::Context {
    fn point_add(&self, p: &Expr, other: &GArg) -> Result<Expr> {
        let fail = || {
            geometry_error(format!(
                "Don't know how to add {} and a Point object",
                super::super::point::arg_str(other)
            ))
        };
        let o = match self.gpoint_new(std::slice::from_ref(other), &PointKw::noeval()) {
            Err(Error::Type(_) | Error::RelationalTruth(_)) => return Err(fail()),
            r => r?,
        };
        let (s, o) = self.normalize2(p, &o)?;
        let sum = coords(&s)
            .iter()
            .zip(coords(&o))
            .map(|(a, b)| self.gsimp(&self.add([a.clone(), b.clone()])?))
            .collect::<Result<Vec<_>>>()?;
        self.pt_raw(sum)
    }
    fn point_sub(&self, p: &Expr, other: &GArg) -> Result<Expr> {
        let Some(items) = seq_items(other) else {
            return Err(type_error(format!(
                "'{}' object is not iterable",
                other.type_name()
            )));
        };
        let neg = items
            .iter()
            .map(|a| Ok(GArg::Expr(self.neg(&self.sympify_arg(a)?)?)))
            .collect::<Result<Vec<_>>>()?;
        self.point_add(p, &GArg::Seq(neg))
    }
    fn point_mul(&self, p: &Expr, factor: &Expr) -> Result<Expr> {
        self.check(p)?;
        self.check(factor)?;
        if crate::containers::is_dict(factor) {
            return self.point_dict_product(p);
        }
        if matches!(factor.node(), Node::Compound(Compound::Tuple, _)) {
            return self.point_tuple_product(p);
        }
        let boolean = matches!(factor.node(), Node::Special(Special::True | Special::False));
        let v = coords(p)
            .iter()
            .map(|x| {
                // Coordinate slots run left-to-right. NaN's own slot absorbs
                // Boolean atoms; other Expr coordinates reject them before
                // simplification, rather than leaking an internal attribute.
                if boolean {
                    return if matches!(x.node(), Node::Special(Special::NaN)) {
                        Ok(x.clone())
                    } else {
                        Err(type_error("BooleanAtom not allowed in this context."))
                    };
                }
                let value = self.gsimp(&self.mul([x.clone(), factor.clone()])?)?;
                // simplify(Float(0)) is symbolic Zero in Point.__mul__, even
                // when the multiplication's identity fast path retained Float.
                Ok(if value.as_number().is_some_and(crate::Number::is_zero) {
                    self.zero()
                } else {
                    value
                })
            })
            .collect::<Result<Vec<_>>>()?;
        self.pt_raw(v)
    }
    fn point_div(&self, p: &Expr, divisor: &Expr) -> Result<Expr> {
        let v = coords(p)
            .iter()
            .map(|x| self.gsimp(&self.div(x, divisor)?))
            .collect::<Result<Vec<_>>>()?;
        self.pt_raw(v)
    }
    fn point_neg(&self, p: &Expr) -> Result<Expr> {
        let v = coords(p)
            .iter()
            .map(|x| self.neg(x))
            .collect::<Result<Vec<_>>>()?;
        self.pt_raw(v)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PointArithmeticContextInternal {
    /// `p - q` of two points.
    fn psub(&self, p: &Expr, q: &Expr) -> Result<Expr>;
    /// `p + q` of two points.
    fn padd(&self, p: &Expr, q: &Expr) -> Result<Expr>;
    fn parse_point_factor(&self, source: &str) -> Result<bela_parsing::sympy::ParsedValue>;
    fn point_factor_contents(&self, factor: &GArg) -> Result<()>;
    /// Multiplication with a typed operand, before scalar sympification.
    fn point_mul_arg(&self, p: &Expr, factor: &GArg) -> Result<Expr>;
    fn point_dict_product(&self, p: &Expr) -> Result<Expr>;
    fn point_tuple_product(&self, p: &Expr) -> Result<Expr>;
}

impl PointArithmeticContextInternal for crate::Context {
    fn psub(&self, p: &Expr, q: &Expr) -> Result<Expr> {
        self.point_sub(p, &GArg::Expr(q.clone()))
    }
    fn padd(&self, p: &Expr, q: &Expr) -> Result<Expr> {
        self.point_add(p, &GArg::Expr(q.clone()))
    }
    fn parse_point_factor(&self, source: &str) -> Result<bela_parsing::sympy::ParsedValue> {
        bela_parsing::sympy::sympify_value(self, source)
    }
    fn point_factor_contents(&self, factor: &GArg) -> Result<()> {
        fn hashable(value: &GArg) -> Result<()> {
            match value {
                GArg::List(_) => Err(type_error(
                    "cannot use 'sympy.core.containers.Tuple' as a set element (unhashable type: 'list')",
                )),
                GArg::Seq(items) => items.iter().try_for_each(hashable),
                GArg::Mapping(items) => items.iter().try_for_each(|(key, value)| {
                    hashable(key)?;
                    hashable(value)
                }),
                _ => Ok(()),
            }
        }
        match factor {
            GArg::Str(source) => self.parse_point_factor(source).map(|_| ()),
            GArg::Seq(items) => items
                .iter()
                .try_for_each(|item| self.point_factor_contents(item)),
            GArg::List(items) => items
                .iter()
                .try_for_each(|item| self.point_factor_contents(item))
                .map_err(|error| match error {
                    Error::Type(_) => Error::SympifyType("list"),
                    error => error,
                }),
            GArg::Mapping(items) => {
                // Dict sympifies all entries before validating hashability.
                for (key, value) in items {
                    self.point_factor_contents(key)?;
                    self.point_factor_contents(value)?;
                }
                hashable(factor)
            }
            _ => Ok(()),
        }
    }
    fn point_mul_arg(&self, p: &Expr, factor: &GArg) -> Result<Expr> {
        fn check_factor(c: &Context, factor: &GArg) -> Result<()> {
            match factor {
                GArg::Expr(e) => c.check(e),
                GArg::Seq(items) | GArg::List(items) => {
                    items.iter().try_for_each(|item| check_factor(c, item))
                }
                GArg::Mapping(items) => items.iter().try_for_each(|(key, value)| {
                    check_factor(c, key)?;
                    check_factor(c, value)
                }),
                GArg::Matrix(matrix) => c.check_all(&matrix.data),
                _ => Ok(()),
            }
        }
        self.check(p)?;
        check_factor(self, factor)?;
        if matches!(factor, GArg::Seq(_) | GArg::List(_) | GArg::Mapping(_)) {
            self.point_factor_contents(factor)?;
        }
        let first = &coords(p)[0];
        match factor {
            GArg::Str(source) => {
                use bela_parsing::sympy::ParsedValue;
                let parsed = self.parse_point_factor(source)?;
                match parsed {
                    ParsedValue::Expr(value) => self.point_mul(p, &value),
                    // String evaluation yields builtin bools, whereas direct
                    // bool operands sympify to Boolean atoms before multiplying.
                    ParsedValue::Bool(value) => {
                        for coordinate in coords(p) {
                            if !matches!(coordinate.node(), Node::Special(Special::NaN))
                                && !matches!(
                                    coordinate.as_number(),
                                    Some(crate::Number::Integer(_))
                                )
                            {
                                return Err(type_error(format!(
                                    "unsupported operand type(s) for *: '{}' and 'bool'",
                                    crate::order::class_name(coordinate)
                                )));
                            }
                        }
                        self.point_mul(p, &self.integer(i64::from(value)))
                    }
                    ParsedValue::None => self.point_mul_arg(p, &GArg::None),
                }
            }
            GArg::None => Err(type_error(format!(
                "unsupported operand type(s) for *: '{}' and 'NoneType'",
                crate::order::class_name(first)
            ))),
            GArg::Mapping(_) => self.point_dict_product(p),
            GArg::Seq(_) => self.point_tuple_product(p),
            GArg::List(_) => {
                // Source sympification keeps a list, not Tuple. Integer slots
                // repeat it, then simplify fails on list.replace. Do not
                // allocate an arbitrarily large repeated list just to fail.
                if let Some(crate::Number::Integer(n)) = first.as_number() {
                    if n.to_i64().and_then(|n| isize::try_from(n).ok()).is_none() {
                        return Err(Error::Overflow(
                            "cannot fit 'Integer' into an index-sized integer".into(),
                        ));
                    }
                    Err(Error::Attribute(
                        "'list' object has no attribute 'replace'".into(),
                    ))
                } else {
                    Err(type_error(format!(
                        "can't multiply sequence by non-int of type '{}'",
                        crate::order::class_name(first)
                    )))
                }
            }
            _ => self.point_mul(p, &self.sympify_arg(factor)?),
        }
    }
    fn point_dict_product(&self, p: &Expr) -> Result<Expr> {
        for coordinate in coords(p) {
            if !matches!(coordinate.node(), Node::Special(Special::NaN)) {
                return Err(type_error(format!(
                    "unsupported operand type(s) for *: '{}' and 'Dict'",
                    crate::order::class_name(coordinate)
                )));
            }
        }
        Ok(p.clone())
    }
    fn point_tuple_product(&self, p: &Expr) -> Result<Expr> {
        let mut tuple_coordinate = false;
        for coordinate in coords(p) {
            if matches!(coordinate.node(), Node::Special(Special::NaN)) {
                continue;
            }
            if let Some(crate::Number::Integer(n)) = coordinate.as_number() {
                if n.to_i64().and_then(|n| isize::try_from(n).ok()).is_none() {
                    return Err(Error::Overflow(
                        "cannot fit 'int' into an index-sized integer".into(),
                    ));
                }
                tuple_coordinate = true;
            } else {
                return Err(type_error(format!(
                    "Can't multiply sequence by non-integer of type '{}'",
                    bela_polytools::poly_api::sympy_type_repr(coordinate)
                )));
            }
        }
        // Validate constructor coordinates only after every product slot ran.
        if tuple_coordinate {
            Err(type_error("Coordinates must be valid SymPy expressions."))
        } else {
            Ok(p.clone())
        }
    }
}
