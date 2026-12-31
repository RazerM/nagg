use std::borrow::Cow;

/// Lowercases base prefixes and exponent markers, leaving hex digits unchanged.
pub(crate) fn normalize_number(number: &str) -> Cow<'_, str> {
    if !number.contains(|character: char| character.is_ascii_uppercase()) {
        Cow::Borrowed(number)
    } else if number.contains(['x', 'X']) {
        Cow::Owned(number.replace('X', "x"))
    } else {
        Cow::Owned(number.to_ascii_lowercase())
    }
}
