use super::*;

/// Each message as `python3.x -c` prints it.
#[test]
fn messages_follow_the_interpreter() {
    assert_eq!(
        zero_division_message_for(12, "float modulo by zero"),
        "float modulo"
    );
    assert_eq!(
        zero_division_message_for(13, "float modulo by zero"),
        "float modulo by zero"
    );
    assert_eq!(
        zero_division_message_for(13, ZERO_POWER_314),
        ZERO_POWER_313
    );
    for message in OPERATION_ZERO_DIVISION {
        assert_eq!(zero_division_message_for(14, message), "division by zero");
        assert_eq!(zero_division_message_for(15, message), "division by zero");
    }
    assert_eq!(
        zero_division_message_for(14, ZERO_POWER_313),
        ZERO_POWER_314
    );
    assert_eq!(
        zero_division_message_for(12, "division by zero"),
        "division by zero"
    );

    let unpack = "too many values to unpack (expected 2, got 3)";
    assert_eq!(
        value_message_for(12, unpack),
        "too many values to unpack (expected 2)"
    );
    assert_eq!(value_message_for(14, unpack), unpack);
    assert_eq!(
        value_message_for(13, "expected a nonnegative input, got -1.0"),
        "math domain error"
    );
    assert_eq!(
        value_message_for(13, "None is not in list"),
        "None is not in list"
    );
    assert_eq!(
        value_message_for(14, "None is not in list"),
        "list.index(x): x not in list"
    );
    assert_eq!(
        value_message_for(12, "expected a number, got x"),
        "expected a number, got x"
    );

    let few = "not enough arguments for format string (got 0)";
    let many = "not all arguments converted during string formatting (required 1, got 2)";
    assert_eq!(type_message_for(15, few), few);
    assert_eq!(type_message_for(15, many), many);
    assert_eq!(
        type_message_for(14, few),
        "not enough arguments for format string"
    );
    assert_eq!(
        type_message_for(12, many),
        "not all arguments converted during string formatting"
    );
    assert_eq!(type_message_for(13, "f() takes 2"), "f() takes 2");
}
