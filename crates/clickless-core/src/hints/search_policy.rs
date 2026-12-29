//! Local, explicit name-search exclusions. No title, path, regex, query, or
//! provider property participates in matching the foreground executable.
use serde::Deserialize;

pub const MAX_POLICY_BYTES: usize = 8_192;
const MAX_EXECUTABLES: usize = 32;

pub const SEARCH_BLOCKED: &str = "Semantic name search excluded for this application";
pub const POLICY_UNAVAILABLE: &str = "Semantic name search privacy policy unavailable";

#[derive(Default, PartialEq, Eq)]
pub struct SearchPolicy(Vec<String>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyFile {
    version: u8,
    exclude: Vec<String>,
}

fn executable_basename(name: &str) -> bool {
    (5..=120).contains(&name.len())
        && !name.starts_with(['.', ' '])
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" _-.".contains(&b))
        && name
            .get(name.len().saturating_sub(4)..)
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".exe"))
}

impl SearchPolicy {
    /// Missing file preserves default behavior. Empty, malformed, unknown
    /// version and oversized files are errors, never an empty exclusion list.
    pub fn parse(bytes: Option<&[u8]>) -> Result<Self, &'static str> {
        let Some(bytes) = bytes else {
            return Ok(Self::default());
        };
        if bytes.len() > MAX_POLICY_BYTES {
            return Err(POLICY_UNAVAILABLE);
        }
        let text = std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|_| POLICY_UNAVAILABLE)?;
        let PolicyFile {
            version,
            mut exclude,
        } = toml::from_str(text).map_err(|_| POLICY_UNAVAILABLE)?;
        if version != 1
            || exclude.len() > MAX_EXECUTABLES
            || !exclude.iter().all(|entry| executable_basename(entry))
        {
            return Err(POLICY_UNAVAILABLE);
        }
        for entry in &mut exclude {
            entry.make_ascii_lowercase();
        }
        exclude.sort_unstable();
        if exclude.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(POLICY_UNAVAILABLE);
        }
        Ok(Self(exclude))
    }

    pub fn needs_identity(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn permits(&self, basename: Option<&str>) -> Result<(), &'static str> {
        if !self.needs_identity() {
            return Ok(());
        }
        let basename = basename
            .filter(|name| executable_basename(name))
            .ok_or(POLICY_UNAVAILABLE)?;
        if self
            .0
            .iter()
            .any(|entry| entry.eq_ignore_ascii_case(basename))
        {
            return Err(SEARCH_BLOCKED);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(bytes: &[u8]) -> SearchPolicy {
        SearchPolicy::parse(Some(bytes)).expect("valid policy")
    }

    #[test]
    fn deny_is_case_insensitive_exact_not_title_path_or_substring() {
        let policy = parse(b"version = 1\nexclude = ['Vault UI.EXE', 'other.exe']");
        assert!(policy.needs_identity());
        assert_eq!(policy.permits(Some("vault ui.exe")), Err(SEARCH_BLOCKED));
        assert_eq!(policy.permits(Some("Vault UI-helper.exe")), Ok(()));
        assert_eq!(policy.permits(Some("Vault UI.exe.exe")), Ok(()));
        assert_eq!(
            policy.permits(Some("C:\\apps\\Vault UI.exe")),
            Err(POLICY_UNAVAILABLE)
        );
        assert_eq!(policy.permits(Some("våult.exe")), Err(POLICY_UNAVAILABLE));
        assert_eq!(policy.permits(None), Err(POLICY_UNAVAILABLE));
    }

    #[test]
    fn activation_ignore_entries_do_not_catch_nearby_executable_names() {
        let only_fixture = parse(b"version = 1\nexclude = ['FiXtUrE.EXE']");
        assert_eq!(
            only_fixture.permits(Some("fixture.exe")),
            Err(SEARCH_BLOCKED)
        );
        assert_eq!(
            only_fixture.permits(Some("FIXTURE.EXE")),
            Err(SEARCH_BLOCKED)
        );
        for basename in [
            "fixture-helper.exe",
            "copy-fixture.exe",
            "myfixture.exe",
            "fixture.exe.exe",
        ] {
            assert_eq!(only_fixture.permits(Some(basename)), Ok(()));
        }
        let only_similar =
            parse(b"version = 1\nexclude = ['fixture-helper.exe', 'copy-fixture.exe']");
        assert_eq!(only_similar.permits(Some("fixture.exe")), Ok(()));
        assert_eq!(only_similar.permits(None), Err(POLICY_UNAVAILABLE));
        for invalid in [
            b"version = 1\nexclude = ['FiXtUrE.EXE', 'fixture.exe']".as_slice(),
            b"version = 1\nexclude = ['fixture*.exe']",
            b"version = 1\nexclude = ['C:\\Apps\\fixture.exe']",
        ] {
            assert!(SearchPolicy::parse(Some(invalid)).is_err());
        }
    }

    #[test]
    fn only_missing_or_valid_explicit_empty_policy_allows_unknown_identity() {
        assert!(SearchPolicy::parse(None).unwrap().permits(None).is_ok());
        assert!(
            parse(b"\xef\xbb\xbfversion=1\nexclude=[]")
                .permits(None)
                .is_ok()
        );
        for bad in [
            b"".as_slice(),
            b"version=2\nexclude=[]",
            b"version=1",
            b"version=1\nexcludes=[]",
            b"version=1\nexclude=[]\nextra=1",
            b"version=1\nexclude=['x.exe','X.EXE']",
            b"version=1\nexclude=['*.exe']",
            b"version=1\nexclude=['a/b.exe']",
            b"version=1\nexclude=['a:b.exe']",
            b"version=1\nexclude=['a.exe ']",
            b"version=1\nexclude=['.exe']",
            b"version=1\nexclude=['x.dll']",
            b"version=1\nexclude=['\xff.exe']",
        ] {
            assert_eq!(
                SearchPolicy::parse(Some(bad)).err(),
                Some(POLICY_UNAVAILABLE)
            );
        }
        assert!(SearchPolicy::parse(Some(&[b' '; MAX_POLICY_BYTES + 1])).is_err());
        let many = (0..=MAX_EXECUTABLES)
            .map(|i| format!("'a{i}.exe'"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(
            SearchPolicy::parse(Some(format!("version=1\nexclude=[{many}]").as_bytes())).is_err()
        );
    }

    #[test]
    fn only_a_real_policy_change_invalidates_previously_captured_rules() {
        let a = parse(b"version=1\nexclude=['a.exe','b.exe']");
        let reorder = parse(b"# comment\nversion=1\nexclude=['B.EXE','A.EXE']");
        let added = parse(b"version=1\nexclude=['a.exe','b.exe','c.exe']");
        assert!(a == reorder);
        assert!(a != added);
        let absent = SearchPolicy::parse(None).unwrap();
        assert!(absent == parse(b"version=1\nexclude=[]"));
        assert!(absent != a);
    }
}
