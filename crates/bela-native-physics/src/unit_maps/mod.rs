//! Physics unit registry-map identities, fields and existing shared globals.
use bela_core::Error;
use bela_native_base::Result;
use bela_native_base::shared_map::{State, new};

#[derive(Clone, Copy)]
pub enum UnitMap {
    Dimension,
    Scale,
    Equivalence,
}
pub fn unit_global(kind: UnitMap) -> State {
    use std::sync::OnceLock;
    static MAPS: OnceLock<[State; 3]> = OnceLock::new();
    MAPS.get_or_init(|| [new(), new(), new()])[match kind {
        UnitMap::Dimension => 0,
        UnitMap::Scale => 1,
        UnitMap::Equivalence => 2,
    }]
    .clone()
}

impl UnitMap {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dimension => "dimension",
            Self::Scale => "scale",
            Self::Equivalence => "equivalence",
        }
    }
    pub fn field(self) -> &'static str {
        match self {
            Self::Dimension => "_quantity_dimension_global",
            Self::Scale => "_quantity_scale_factors_global",
            Self::Equivalence => "_quantity_dimensional_equivalence_map_global",
        }
    }
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "dimension" => Ok(Self::Dimension),
            "scale" => Ok(Self::Scale),
            "equivalence" => Ok(Self::Equivalence),
            _ => Err(Error::InvalidArgument("unknown unit registry map".into()).into()),
        }
    }
}
