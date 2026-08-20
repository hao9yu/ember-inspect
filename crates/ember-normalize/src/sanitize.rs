pub fn sanitize_text(value: &str) -> Option<String> {
    let collapsed = value
        .replace('\0', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if collapsed.is_empty() {
        return None;
    }
    let lower = collapsed.to_ascii_lowercase();
    if is_placeholder(&lower) {
        return None;
    }
    if collapsed.chars().all(|c| c == '0') {
        return None;
    }
    Some(collapsed)
}

fn is_placeholder(lower: &str) -> bool {
    matches!(
        lower,
        "to be filled by o.e.m."
            | "to be filled by oem"
            | "filled by oem"
            | "default string"
            | "defaultstring"
            | "none"
            | "n/a"
            | "na"
            | "unknown"
            | "system product name"
            | "system manufacturer"
            | "system version"
            | "system serial number"
            | "system sku"
            | "sku"
            | "sku number"
            | "base board"
            | "baseboard"
            | "o.e.m."
            | "oem"
            | "not specified"
            | "not available"
            | "empty"
            | "undefined"
            | "null"
            | "x.x"
            | "123456789"
            | "0123456789"
            | "00000000"
            | "0000000"
    )
}

#[cfg(test)]
mod tests {
    use super::sanitize_text;

    #[test]
    fn rejects_oem_placeholder() {
        assert_eq!(sanitize_text("To Be Filled By O.E.M."), None);
        assert_eq!(
            sanitize_text("  Intel(R) Core(TM) i7  "),
            Some("Intel(R) Core(TM) i7".into())
        );
    }
}
