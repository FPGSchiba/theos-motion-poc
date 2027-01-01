//! Rounding numbers for a reader. Every value on the page is written by [`text`].

/// More digits than any two different numbers need to look different.
const MOST_DIGITS: usize = 1074;

/// `value` with `decimals` digits after the point.
///
/// It gets more digits when it would look like one of `limits` without being that limit, since a
/// reader could not tell then why it passed or failed. A limit that is written beside its value
/// is written with the value as its own limit, and gets as many digits.
pub(super) fn text(value: f64, decimals: usize, limits: &[f64]) -> String {
    let looks_like_a_limit = |digits: usize| {
        limits
            .iter()
            .any(|limit| !same(*limit, value) && rounded(*limit, digits) == rounded(value, digits))
    };
    let digits = (decimals..MOST_DIGITS)
        .find(|digits| !looks_like_a_limit(*digits))
        .unwrap_or(MOST_DIGITS);
    rounded(value, digits)
}

/// Adding 0 makes `-0` a `0`.
fn same(one: f64, other: f64) -> bool {
    (one + 0.0).total_cmp(&(other + 0.0)).is_eq()
}

fn rounded(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    match text.strip_prefix('-') {
        Some(zero) if zero.chars().all(|c| matches!(c, '0' | '.')) => zero.to_owned(),
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::text;

    // AC: MP-11.2
    #[test]
    fn a_number_is_rounded() {
        assert_eq!(text(67.84, 0, &[20.0]), "68");
        assert_eq!(text(1.93, 1, &[]), "1.9");
        assert_eq!(text(0.3, 2, &[0.1]), "0.30");
    }

    // AC: MP-11.2
    #[test]
    fn a_number_never_looks_like_a_limit_that_it_is_not() {
        assert_eq!(text(19.96, 0, &[20.0]), "19.96");
        assert_eq!(text(0.0999, 2, &[0.1]), "0.0999");
        assert_eq!(text(12.04, 1, &[1.0, 3.0, 12.0, 20.0]), "12.04");
        assert_eq!(text(2.99, 1, &[1.0, 3.0, 12.0, 20.0]), "2.99");
        // Neither number looks like the other.
        assert_eq!(text(30.43, 1, &[30.4475]), "30.43");
        assert_eq!(text(30.4475, 1, &[30.43]), "30.45");
    }

    // AC: MP-11.2
    #[test]
    fn a_number_that_is_its_limit_looks_like_it() {
        assert_eq!(text(20.0, 0, &[20.0]), "20");
        assert_eq!(text(0.1, 2, &[0.1]), "0.10");
        assert_eq!(text(-0.0, 0, &[0.0]), "0");
    }

    // AC: MP-11.2
    #[test]
    fn a_zero_has_no_sign() {
        assert_eq!(text(-0.0, 0, &[]), "0");
        assert_eq!(text(-0.004, 2, &[]), "0.00");
        assert_eq!(text(-0.004, 2, &[0.0]), "-0.004");
        assert_eq!(text(-1.0, 0, &[]), "-1");
    }
}
