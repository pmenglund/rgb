//! Shared by the starter generator and the standalone project's host tool.
pub fn validate(key: &str, slug: &str) -> Result<(), &'static str> {
    if slug.len() > 64
        || !slug.starts_with(|c: char| c.is_ascii_lowercase())
        || !slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err("use 1..64 lowercase letters, digits, - or _, starting with a letter");
    }
    if key == "name"
        && matches!(
            slug.replace('-', "_").as_str(),
            "rgb_game" | "rgb_hal" | "rgb_target" | "gb_rt" | "gb_bank"
        )
    {
        return Err("choose a name that does not conflict with a starter dependency");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn restrict_project_names_and_filenames() {
        for invalid in [
            "",
            ".",
            "a/b",
            "bad name",
            "123",
            "x.gb",
            "Y",
            &"a".repeat(65),
        ] {
            assert!(validate("output", invalid).is_err());
        }
        for reserved in [
            "rgb-game", "rgb_game", "rgb-hal", "rgb_hal", "gb-rt", "gb_rt",
        ] {
            assert!(validate("name", reserved).is_err());
            assert!(validate("output", reserved).is_ok());
        }
        assert!(validate("name", "demo-01_alt").is_ok());
    }
}
