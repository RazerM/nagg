use std::borrow::Cow;

/// Rewrites a string on a single line with the quotes that need the fewest
/// escapes, preferring `"`. `string` includes its prefix and quotes.
pub(crate) fn normalize_string(string: &str) -> Cow<'_, str> {
    let quotes_start = string.find(['"', '\'']).unwrap_or_default();
    let (prefix, quoted) = string.split_at(quotes_start);
    let is_raw = prefix == "r";

    let is_triple =
        quoted.len() >= 6 && (quoted.starts_with("'''") || quoted.starts_with("\"\"\""));
    if is_triple && quoted.starts_with('"') {
        return Cow::Borrowed(string);
    }
    let delimiter_length = if is_triple { 3 } else { 1 };
    let current = quoted.as_bytes()[0] as char;
    let content = &quoted[delimiter_length..quoted.len() - delimiter_length];

    let double_quotes = content.matches('"').count();
    let single_quotes = content.matches('\'').count();
    let target = if double_quotes <= single_quotes {
        '"'
    } else {
        '\''
    };
    if target == current && !is_triple {
        return Cow::Borrowed(string);
    }

    // Quotes can't be escaped in a raw string without adding a backslash.
    if is_raw {
        return if content.contains(target) || content.contains("\\\"") || content.contains("\\'") {
            Cow::Borrowed(string)
        } else {
            Cow::Owned(format!("{prefix}{target}{content}{target}"))
        };
    }

    let mut normalized = String::with_capacity(string.len() + 2);
    normalized.push_str(prefix);
    normalized.push(target);
    let mut characters = content.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            match characters.next() {
                Some(escaped @ ('"' | '\'')) if escaped != target => normalized.push(escaped),
                Some(escaped) => normalized.extend(['\\', escaped]),
                None => normalized.push('\\'),
            }
        } else {
            if character == target {
                normalized.push('\\');
            }
            normalized.push(character);
        }
    }
    normalized.push(target);
    Cow::Owned(normalized)
}

/// Normalises `$Path/To/Node`, `$"Path"` and `%Unique`.
pub(crate) fn normalize_node_path(path: &str) -> Cow<'_, str> {
    if let Some(quotes_start) = path.find(['"', '\'']) {
        let (prefix, string) = path.split_at(quotes_start);
        return match (
            normalize_string(string),
            prefix.contains(char::is_whitespace),
        ) {
            (Cow::Borrowed(_), false) => Cow::Borrowed(path),
            (string, _) => {
                let mut normalized: String = prefix.split_whitespace().collect();
                normalized.push_str(&string);
                Cow::Owned(normalized)
            }
        };
    }
    if path.contains(|character: char| character.is_whitespace() || character == '\\') {
        Cow::Owned(
            path.chars()
                .filter(|character| !character.is_whitespace() && *character != '\\')
                .collect(),
        )
    } else {
        Cow::Borrowed(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_prefer_double_quotes_unless_that_needs_more_escapes() {
        for (string, expected) in [
            ("'a'", "\"a\""),
            ("\"a\"", "\"a\""),
            ("'it\\'s'", "\"it's\""),
            ("\"say \\\"hi\\\"\"", "'say \"hi\"'"),
            ("'\"\\''", "\"\\\"'\""),
            ("'\\\\'", "\"\\\\\""),
            ("'\\n\\\\\\''", "\"\\n\\\\'\""),
            ("'''a'''", "\"a\""),
            ("\"\"\"a\"\"\"", "\"\"\"a\"\"\""),
            ("''", "\"\""),
            ("&'a'", "&\"a\""),
            ("r'a'", "r\"a\""),
            ("r'\\d'", "r\"\\d\""),
            ("r'a\\'b'", "r'a\\'b'"),
            ("r'''\"'''", "r'\"'"),
        ] {
            assert_eq!(normalize_string(string), expected, "{string}");
        }
    }

    #[test]
    fn node_paths_have_no_whitespace() {
        for (path, expected) in [
            ("$A/B", "$A/B"),
            ("$ A / B", "$A/B"),
            ("$'A B'", "$\"A B\""),
            ("%'A'", "%\"A\""),
            ("$\"A\"", "$\"A\""),
        ] {
            assert_eq!(normalize_node_path(path), expected, "{path}");
        }
    }
}
