//! Native unit atoms and dimension checks. Dialect quantities have a
//! different head; they never set the native unit bit.

use num_rational::BigRational;

use super::{Dimension, DimensionSystem};
use crate::ext::{ExtFamily, ExtHead, families, flags};
use crate::{Compound, Context, Error, Expr, Node, Number, Result};

mod kinds;
pub(crate) use kinds::{function_arguments, product_kind};
pub use kinds::{quantity_kind, require_compatible_kinds};

const UNIT: ExtHead = ExtHead::new(
    families::NATIVE_UNITS,
    0,
    flags::ATOM
        | flags::EXPR
        | flags::NO_FREE_SYMBOLS
        | flags::NOT_A_NUMBER
        | flags::FIXED_COMMUTATIVITY
        | flags::MUL_PRINT_LAST,
);

const KIND: ExtHead = ExtHead::new(
    families::NATIVE_UNITS,
    1,
    flags::ATOM | flags::BASIC | flags::NO_FREE_SYMBOLS,
);

const OFFSET: ExtHead = ExtHead::new(
    families::NATIVE_UNITS,
    2,
    flags::ATOM | flags::BASIC | flags::NO_FREE_SYMBOLS,
);
const OFFSET_VIEW: ExtHead = ExtHead::new(families::NATIVE_UNITS, 3, flags::EXPR);
const TEMPERATURE_DIFFERENCE: ExtHead = ExtHead::new(families::NATIVE_UNITS, 4, flags::EXPR);

const UNIT_KIND_FIELD: usize = 1 + DimensionSystem::Si.basis().len();
const SYSTEM: ExtHead = ExtHead::new(families::NATIVE_UNITS, 5, flags::ATOM | flags::BASIC);
const LOG_UNIT: ExtHead = ExtHead::new(families::NATIVE_UNITS, 6, flags::ATOM | flags::BASIC);

pub(crate) struct UnitFamily;

impl ExtFamily for UnitFamily {
    fn name(&self, head: ExtHead) -> &'static str {
        match head {
            KIND => "QuantityKind",
            OFFSET => "OffsetUnit",
            OFFSET_VIEW => "OffsetTemperature",
            TEMPERATURE_DIFFERENCE => "TemperatureDifference",
            SYSTEM => "UnitSystem",
            LOG_UNIT => "LogarithmicUnit",
            _ => "NativeUnit",
        }
    }

    fn facts(&self, head: ExtHead) -> Option<&'static [(crate::assume::Fact, bool)]> {
        use crate::assume::Fact;
        (head == UNIT).then_some(&[
            (Fact::Positive, true),
            (Fact::Real, true),
            (Fact::Commutative, true),
        ])
    }

    fn rebuild(&self, cx: &Context, head: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        cx.check_all(&args)?;
        match (head, args.as_slice()) {
            (UNIT, _) => {
                unit_dimension(&args)?;
                match args.get(UNIT_KIND_FIELD..) {
                    Some([k]) if matches!(k.node(), Node::Str(_)) => (),
                    Some([k, scale]) if matches!(k.node(), Node::Str(_)) => {
                        require_dimensionless(std::slice::from_ref(scale))?;
                        if scale.has_units() {
                            return Err(Error::Type("unit scale must be a plain number".into()));
                        }
                    }
                    Some([]) => (),
                    _ => return Err(Error::Type("invalid linear unit metadata".into())),
                }
            }
            (KIND | OFFSET | SYSTEM | LOG_UNIT, _) => {
                unit_dimension(&args)?;
            }
            (OFFSET_VIEW, [target, coherent, magnitude]) => {
                if offset_name(target).is_none() {
                    return Err(Error::Type("expected an offset unit".into()));
                }
                unit_dimension(target.args())?.require_same(&dimension(coherent)?)?;
                require_dimensionless(std::slice::from_ref(magnitude))?;
            }
            (TEMPERATURE_DIFFERENCE, [value]) => {
                dimension(value)?;
            }
            _ => return Err(Error::Type("invalid native unit expression".into())),
        }
        Ok(cx.intern(Node::Compound(Compound::Ext(head), args.into())))
    }
}

impl Context {
    /// Intern a linear unit with its SI dimension. The namespace owner is
    /// responsible for assigning each name its exact conversion scale.
    pub fn native_si_unit(&self, name: &str, dimension: &Dimension) -> Expr {
        self.si_metadata(UNIT, name, dimension)
    }

    /// Intern a unit with a known physical kind and, where applicable, its
    /// scalar scale (radians for angles, one for pure ratios).
    pub fn native_si_typed_unit(
        &self,
        name: &str,
        dimension: &Dimension,
        kind: &str,
        scalar_scale: Option<Expr>,
    ) -> Result<Expr> {
        let mut args = self.si_metadata_args(name, dimension);
        args.push(self.str_atom(kind));
        args.extend(scalar_scale);
        UnitFamily.rebuild(self, UNIT, args)
    }

    pub fn native_si_kind(&self, name: &str, dimension: &Dimension) -> Expr {
        self.si_metadata(KIND, name, dimension)
    }

    pub fn native_si_system(&self) -> Expr {
        self.native_si_named_system("si")
    }

    /// Intern a catalogue selector that shares the SI dimension basis.
    pub fn native_si_named_system(&self, name: &str) -> Expr {
        self.si_metadata(SYSTEM, name, &Dimension::DIMENSIONLESS)
    }

    pub fn native_si_log_unit(&self, name: &str) -> Expr {
        self.si_metadata(LOG_UNIT, name, &Dimension::DIMENSIONLESS)
    }

    pub fn native_si_offset_unit(&self, name: &str, dimension: &Dimension) -> Expr {
        self.si_metadata(OFFSET, name, dimension)
    }

    pub fn native_offset_view(
        &self,
        target: &Expr,
        coherent: Expr,
        magnitude: Expr,
    ) -> Result<Expr> {
        UnitFamily.rebuild(self, OFFSET_VIEW, vec![target.clone(), coherent, magnitude])
    }

    pub(crate) fn mark_temperature_difference(&self, value: Expr) -> Result<Expr> {
        UnitFamily.rebuild(self, TEMPERATURE_DIFFERENCE, vec![value])
    }

    fn si_metadata(&self, head: ExtHead, name: &str, dimension: &Dimension) -> Expr {
        self.intern(Node::Compound(
            Compound::Ext(head),
            self.si_metadata_args(name, dimension).into(),
        ))
    }

    fn si_metadata_args(&self, name: &str, dimension: &Dimension) -> Vec<Expr> {
        let mut args = vec![self.str_atom(name)];
        let powers = dimension.powers().map_or_else(
            || vec![self.integer(0); DimensionSystem::Si.basis().len()],
            |(system, powers)| {
                assert_eq!(system, DimensionSystem::Si);
                powers
                    .iter()
                    .map(|p| self.number(Number::from_big_rational(p.clone())))
                    .collect()
            },
        );
        args.extend(powers);
        args
    }
}

fn unit_dimension(args: &[Expr]) -> Result<Dimension> {
    let Some((name, tail)) = args.split_first() else {
        return Err(Error::InvalidArgument("missing unit name".into()));
    };
    if !matches!(name.node(), Node::Str(_)) {
        return Err(Error::InvalidArgument("invalid unit name".into()));
    }
    Dimension::new(
        DimensionSystem::Si,
        tail.iter()
            .take(DimensionSystem::Si.basis().len())
            .map(exponent)
            .collect::<Result<_>>()?,
    )
}

/// Return the unit, coherent value, and display magnitude, respectively.
pub fn offset_view(e: &Expr) -> Option<(&Expr, &Expr, &Expr)> {
    match e.node() {
        Node::Compound(Compound::Ext(OFFSET_VIEW), a)
            if let [unit, coherent, magnitude] = a.as_ref() =>
        {
            Some((unit, coherent, magnitude))
        }
        _ => None,
    }
}

/// Use the coherent value for all operations except display.
pub fn coherent(e: &Expr) -> &Expr {
    offset_view(e).map_or(e, |(_, value, _)| value)
}

pub fn temperature_difference_value(e: &Expr) -> Option<&Expr> {
    match e.node() {
        Node::Compound(Compound::Ext(TEMPERATURE_DIFFERENCE), a) => a.first(),
        _ => None,
    }
}

pub fn offset_name(e: &Expr) -> Option<&str> {
    match e.node() {
        Node::Compound(Compound::Ext(OFFSET), a) if let Node::Str(name) = a.first()?.node() => {
            Some(name)
        }
        _ => None,
    }
}

/// Whether a recognizable temperature is absolute (`Some(true)`) or a
/// difference (`Some(false)`). General products carry no inferred kind.
pub fn temperature_class(e: &Expr) -> Option<bool> {
    if !e.has_units() {
        return None;
    }
    let e = coherent(e);
    crate::recursion::nested_or(
        || None,
        || match e.node() {
            Node::Compound(Compound::Ext(TEMPERATURE_DIFFERENCE), _) => Some(false),
            Node::Compound(Compound::Ext(UNIT), args) => match args.get(UNIT_KIND_FIELD)?.node() {
                Node::Str(name) if name.as_ref() == "temperature.difference" => Some(false),
                Node::Str(name) if name.as_ref() == "temperature" => Some(true),
                _ => None,
            },
            Node::Symbol(s) => match kind(s.quantity_kind()?)?.0 {
                "temperature" => Some(true),
                "temperature.difference" => Some(false),
                _ => None,
            },
            Node::Mul(args) => {
                let mut dimensioned = args.iter().filter(|a| a.has_units());
                let class = temperature_class(dimensioned.next()?)?;
                dimensioned.next().is_none().then_some(class)
            }
            Node::Add(args) => {
                let mut absolute = false;
                for arg in args.iter().filter(|a| a.has_units()) {
                    absolute |= temperature_class(arg)?;
                }
                Some(absolute)
            }
            _ => None,
        },
    )
}

pub fn is_si_system(e: &Expr) -> bool {
    si_catalogue_name(e) == Some("si")
}

/// Read the module name of an SI-dimensioned catalogue selector.
pub fn si_catalogue_name(e: &Expr) -> Option<&str> {
    match e.node() {
        Node::Compound(Compound::Ext(SYSTEM), args)
            if let Node::Str(name) = args.first()?.node() =>
        {
            Some(name)
        }
        _ => None,
    }
}

/// Read the canonical namespace spelling of a native linear unit.
pub fn unit_name(e: &Expr) -> Option<&str> {
    match e.node() {
        Node::Compound(Compound::Ext(UNIT | LOG_UNIT), args) => match args.first()?.node() {
            Node::Str(name) => Some(name),
            _ => None,
        },
        _ => None,
    }
}

pub fn unit_label(e: &Expr) -> Option<&str> {
    match unit_name(e).or_else(|| offset_name(e))? {
        "celsius" => Some("°C"),
        "us_customary.fahrenheit" => Some("°F"),
        "us_customary.rankine" => Some("°R"),
        "delta_K" => Some("ΔK"),
        name => Some(name),
    }
}

/// Read a kind's name and dimension without interpreting it as a quantity.
pub fn kind(e: &Expr) -> Option<(&str, Dimension)> {
    let Node::Compound(Compound::Ext(KIND), args) = e.node() else {
        return None;
    };
    let Node::Str(name) = args.first()?.node() else {
        return None;
    };
    Some((name, unit_dimension(args).ok()?))
}

fn exponent(e: &Expr) -> Result<BigRational> {
    match e.as_number() {
        Some(n @ (Number::Integer(_) | Number::Rational(_))) => n.to_big_rational(),
        _ => None,
    }
    .ok_or_else(|| {
        Error::InvalidArgument("a dimensioned power needs an exact rational exponent".into())
    })
}

/// Compute the dimension of scalar arithmetic. Unknown unit-bearing heads
/// fail closed instead of silently pretending to be dimensionless.
pub fn dimension(e: &Expr) -> Result<Dimension> {
    Dimensions::default().of(e)
}

#[derive(Default)]
struct Dimensions(crate::hash::ExprMap<Dimension>);

impl Dimensions {
    fn of(&mut self, e: &Expr) -> Result<Dimension> {
        if !e.has_units() {
            return Ok(Dimension::DIMENSIONLESS);
        }
        if let Some(dimension) = self.0.get(e) {
            return Ok(dimension.clone());
        }
        let dimension = crate::recursion::nested(|| self.compute(e))??;
        self.0.insert(e.clone(), dimension.clone());
        Ok(dimension)
    }

    fn compute(&mut self, e: &Expr) -> Result<Dimension> {
        match e.node() {
            Node::Compound(Compound::Ext(UNIT), args) => unit_dimension(args),
            Node::Compound(Compound::Ext(OFFSET_VIEW), args) => self.of(&args[1]),
            Node::Compound(Compound::Ext(TEMPERATURE_DIFFERENCE), args) => self.of(&args[0]),
            Node::Compound(Compound::Ext(LOG_UNIT), _) => Err(Error::InvalidArgument(
                "a logarithmic unit is not a linear multiplier".into(),
            )),
            Node::Compound(Compound::Ext(OFFSET), _) => Err(Error::InvalidArgument(
                "an offset unit is not a multiplier; use .at(...) or .difference(...)".into(),
            )),
            Node::Symbol(s) => s
                .quantity_kind()
                .and_then(kind)
                .map(|(_, dimension)| dimension)
                .ok_or_else(|| Error::InvalidArgument("not a quantity symbol".into())),
            Node::Add(args) => self.sum(args),
            Node::Mul(args) => self.product(args),
            Node::Pow([base, power]) => self.power(base, power),
            Node::Func(_, args) => {
                self.require_dimensionless(args)?;
                Ok(Dimension::DIMENSIONLESS)
            }
            _ => Err(Error::InvalidArgument(
                "dimension of this expression is not supported".into(),
            )),
        }
    }

    fn sum(&mut self, args: &[Expr]) -> Result<Dimension> {
        let mut terms = args.iter().filter(|e| e.has_units() || !e.is_zero());
        let Some(first) = terms.next() else {
            return Ok(Dimension::DIMENSIONLESS);
        };
        let d = self.of(first)?;
        for term in terms {
            d.require_same(&self.of(term)?)?;
        }
        kinds::check_sum(args)?;
        Ok(d)
    }

    fn product(&mut self, args: &[Expr]) -> Result<Dimension> {
        args.iter()
            .try_fold(Dimension::DIMENSIONLESS, |d, e| d.multiply(&self.of(e)?))
    }

    fn power(&mut self, base: &Expr, power: &Expr) -> Result<Dimension> {
        self.require_dimensionless(std::slice::from_ref(power))?;
        kinds::require_same_kind(quantity_kind(power), Some("scalar"))?;
        let d = self.of(base)?;
        if d == Dimension::DIMENSIONLESS {
            Ok(d)
        } else {
            Ok(d.power(&exponent(power)?))
        }
    }

    fn require_dimensionless(&mut self, args: &[Expr]) -> Result<()> {
        for e in args {
            Dimension::DIMENSIONLESS.require_same(&self.of(e)?)?;
        }
        Ok(())
    }
}

pub(crate) fn sum_dimension(args: &[Expr]) -> Result<Dimension> {
    Dimensions::default().sum(args)
}

pub(crate) fn product_dimension(args: &[Expr]) -> Result<Dimension> {
    Dimensions::default().product(args)
}

pub(crate) fn power_dimension(base: &Expr, power: &Expr) -> Result<Dimension> {
    Dimensions::default().power(base, power)
}

pub(crate) fn require_dimensionless(args: &[Expr]) -> Result<()> {
    Dimensions::default().require_dimensionless(args)
}

#[cfg(test)]
mod tests;
