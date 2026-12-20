//! Names of labels declared in an `unsafe` block.
//!
//! A label belongs to the block that declares it, so two functions may reuse a
//! name (#1656). Its internal name carries the block's IR id; no source
//! identifier starts with `.`, so it cannot meet a symbol or a compiler label.

/// The module-unique name of label `written` declared in unsafe block `block`.
#[must_use]
pub fn scoped(written: &str, block: u32) -> String {
    format!(".L{block}.{written}")
}

/// Whether `name` came from [`scoped`].
#[must_use]
pub fn is_scoped(name: &str) -> bool {
    name.starts_with(".L")
}

/// The label as written in the source; other names are returned unchanged.
#[must_use]
pub fn written(name: &str) -> &str {
    name.strip_prefix(".L")
        .and_then(|rest| rest.split_once('.'))
        .map_or(name, |(_, written)| written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_names_round_trip_and_differ_per_block() {
        let a = scoped("fur_out", 7);
        let b = scoped("fur_out", 12);
        assert_ne!(a, b);
        assert!(is_scoped(&a));
        assert_eq!(written(&a), "fur_out");
        assert!(!is_scoped("match_arm_3"));
        assert_eq!(written("match_arm_3"), "match_arm_3");
    }
}
