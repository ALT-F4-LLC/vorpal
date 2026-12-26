pub(crate) fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
pub(crate) fn has_unexpanded_template_token(script: &str) -> bool {
    script.match_indices('@').any(|(start, _)| {
        let suffix = &script[start + 1..];
        let length = suffix
            .chars()
            .take_while(|character| character.is_ascii_uppercase() || *character == '_')
            .count();
        length > 0 && suffix.as_bytes().get(length) == Some(&b'@')
    })
}
