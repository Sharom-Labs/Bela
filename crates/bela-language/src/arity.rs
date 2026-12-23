//! Upper bounds for handlers that consume only a fixed prefix of a call.
//! Keep this in sync when implementing additional documented forms.
use super::{Flow, Value};

pub(super) fn check(name: &str, a: &[Value]) -> Result<(), Flow> {
    let max = match name {
        "Break" | "Continue" | "End" => 0,
        "Accumulate" | "AtomQ" | "Attributes" | "Begin" | "Context" | "Definition" | "Det"
        | "Inverse" | "Together" | "DownValues" | "Eigenvalues" | "Eigenvectors" | "EvenQ"
        | "FactorInteger" | "First" | "FullForm" | "Head" | "Identity" | "IdentityMatrix"
        | "InputForm" | "IntegerQ" | "Length" | "ListQ" | "MatrixRank" | "Negative"
        | "NonNegative" | "NonPositive" | "Not" | "NullSpace" | "NumberQ" | "NumericQ" | "OddQ"
        | "OwnValues" | "Positive" | "Prime" | "PrimeQ" | "Rest" | "Return" | "RowReduce"
        | "StringLength" | "Total" | "Transpose" | "TrueQ" | "UpValues" => 1,
        "Apart"
        | "Append"
        | "Block"
        | "Module"
        | "Ceiling"
        | "CharacteristicPolynomial"
        | "ClearAttributes"
        | "DiagonalMatrix"
        | "Floor"
        | "LinearSolve"
        | "MatchQ"
        | "N"
        | "ReplaceAll"
        | "ReplaceRepeated"
        | "Round"
        | "Select"
        | "SetAttributes"
        | "Sort"
        | "SortBy"
        | "StringReplace"
        | "Tally"
        | "Thread"
        | "ToString" => 2,
        "Default" | "FixedPoint" | "FixedPointList" | "Flatten" | "Fold" | "IntegerDigits"
        | "Mod" | "Nest" | "NestList" | "Partition" | "Quotient" | "Range" | "TagSet"
        | "TagSetDelayed" | "ToExpression" => 3,
        "If" | "Inner" => 4,
        _ => usize::MAX,
    };
    if a.len() > max || (name == "Switch" && a.len() % 2 == 0) {
        return Err(format!("{name}: unsupported arguments (got {})", a.len()).into());
    }
    if matches!(name, "ToString" | "ToExpression")
        && a.get(1)
            .is_some_and(|v| !matches!(v.name(), Some("InputForm" | "FullForm")))
    {
        return Err(format!("{name}: unsupported form").into());
    }
    if matches!(name, "Flatten" | "Thread")
        && a.get(if name == "Thread" { 1 } else { 2 })
            .is_some_and(|v| v.name().is_none())
    {
        return Err(format!("{name}: unsupported non-symbol head").into());
    }
    if matches!(name, "Union" | "Outer") && a.iter().any(|v| v.is("Rule") || v.is("RuleDelayed")) {
        return Err(format!("{name}: unsupported option").into());
    }
    Ok(())
}
