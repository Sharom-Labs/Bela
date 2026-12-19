//! Evidence and completeness levels. A leaf crate: the engine's result
//! traces and the operation schema both name these levels, and neither
//! should rebuild when the other changes.

/// Coverage of a solution claim, orthogonal to the evidence level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Completeness {
    #[default]
    Unknown,
    SoundOnly,
    CompleteCertified,
}

impl Completeness {
    pub const ALL: [Self; 3] = [Self::Unknown, Self::SoundOnly, Self::CompleteCertified];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::SoundOnly => "sound-only",
            Self::CompleteCertified => "complete-certified",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    Proved,
    Checked,
    Inconclusive,
    Unsupported,
    Failed,
}
impl Evidence {
    pub const fn level(self) -> &'static str {
        match self {
            Self::Proved => "proved",
            Self::Checked => "checked",
            Self::Inconclusive => "inconclusive",
            Self::Unsupported => "unsupported",
            Self::Failed => "failed",
        }
    }
}

impl Evidence {
    pub const ALL: [Self; 5] = [
        Self::Proved,
        Self::Checked,
        Self::Inconclusive,
        Self::Unsupported,
        Self::Failed,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Proved => "proved",
            Self::Checked => "checked",
            Self::Inconclusive => "inconclusive",
            Self::Unsupported => "unsupported",
            Self::Failed => "failed",
        }
    }

    pub fn meets(self, minimum: Self) -> bool {
        self != Self::Failed && (self as u8) <= (minimum as u8)
    }
}

impl std::str::FromStr for Evidence {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|e| e.as_str() == s)
            .ok_or("unknown evidence level")
    }
}
