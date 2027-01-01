//! Read-only CLI entry point. It does not extend the native input dispatch surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Listing {
    Human,
    Json,
}

pub(crate) fn parse(args: &[String]) -> Result<Listing, &'static str> {
    match args {
        [cmd] if cmd == "list" => Ok(Listing::Human),
        [cmd, flag] if cmd == "list" && flag == "--json" => Ok(Listing::Json),
        [cmd, ..] if matches!(cmd.as_str(), "click" | "scroll" | "ocr-list") => {
            Err("Semantic input and OCR are unavailable from clicklessctl. No action was taken.")
        }
        _ => Err("Usage: clicklessctl semantic list [--json] (foreground only; no input)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn strict_foreground_list_arguments() {
        assert_eq!(parse(&args(&["list"])), Ok(Listing::Human));
        assert_eq!(parse(&args(&["list", "--json"])), Ok(Listing::Json));
        for bad in [
            &[][..],
            &["list", "--monitor"],
            &["list", "--json", "--json"],
            &["click", "--query", "OK", "--dry-run"],
            &["scroll", "1", "down"],
            &["ocr-list", "--json"],
        ] {
            assert!(parse(&args(bad)).is_err(), "{bad:?}");
        }
    }
}
