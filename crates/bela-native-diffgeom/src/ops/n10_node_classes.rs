//! Canonical native nodes remain callable after a host publishes its class.
use crate::registry::{NodeClassAlias, RuntimeExtensions};
use bela_diffgeom::Role;

static ALIASES: RuntimeExtensions = RuntimeExtensions {
    node_class_aliases: &[
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::Manifold), class: &super::diffgeom21_model::MANIFOLD },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::Patch), class: &super::diffgeom21_model::PATCH },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::CoordSystem), class: &super::diffgeom21_model::COORDSYSTEM },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::CoordinateSymbol), class: &super::diffgeom21_model::COORDINATESYMBOL },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::Point), class: &super::diffgeom21_model::POINT },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::BaseScalarField), class: &super::diffgeom21_model::BASESCALARFIELD },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::BaseVectorField), class: &super::diffgeom21_model::BASEVECTORFIELD },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::Differential), class: &super::diffgeom21_model::DIFFERENTIAL },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::TensorProduct), class: &super::diffgeom21_model::TENSORPRODUCT },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::WedgeProduct), class: &super::diffgeom21_model::WEDGEPRODUCT },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::Commutator), class: &super::diffgeom21_model::COMMUTATOR },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::LieDerivative), class: &super::diffgeom21_model::LIE_DERIVATIVE },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::BaseCovarDerivativeOp), class: &super::diffgeom21_model::BASE_COVAR },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::CovarDerivativeOp), class: &super::diffgeom21_model::COVAR },
        NodeClassAlias { canonical: || super::diffgeom21_model::canonical(Role::Dict), class: &super::diffgeom21_model::DICT },
    ],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { ALIASES }
