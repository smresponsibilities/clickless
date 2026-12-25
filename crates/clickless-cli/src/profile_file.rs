//! A missing profile means first run; an unreadable profile must never mean first run.
use std::{fs, io, path::Path};

pub(crate) fn read_optional(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // A dangling link has an entry but no readable target. A missing child
            // beneath a dangling directory link has no entry either: walk up to
            // distinguish it from a genuinely uncreated settings directory.
            for entry in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
                match fs::symlink_metadata(entry) {
                    Ok(_) if entry == path => return Err(error),
                    Ok(_) => {
                        if fs::metadata(entry)?.is_dir() {
                            return Ok(None);
                        }
                        return Err(error);
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                }
            }
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_files_and_distinguishes_unused_profile_from_broken_entry() {
        let root =
            std::env::temp_dir().join(format!("clickless-profile-entry-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let cfg = root.join("profile.toml");
        assert_eq!(
            read_optional(&root.join("new").join("new").join("cfg")).unwrap(),
            None
        );
        fs::write(&cfg, b"enabled = false").unwrap();
        assert_eq!(
            read_optional(&cfg).unwrap().as_deref(),
            Some("enabled = false")
        );
        assert!(read_optional(&root).is_err());
        assert!(read_optional(&cfg.join("child")).is_err());
        #[cfg(unix)]
        {
            let valid = root.join("valid-link");
            std::os::unix::fs::symlink(&cfg, &valid).unwrap();
            assert_eq!(
                read_optional(&valid).unwrap().as_deref(),
                Some("enabled = false")
            );
            let link = root.join("link");
            std::os::unix::fs::symlink(root.join("absent"), &link).unwrap();
            assert!(read_optional(&link).is_err());
            assert!(read_optional(&link.join("child.toml")).is_err());
            assert!(fs::symlink_metadata(link).unwrap().is_symlink());
        }
        fs::remove_dir_all(root).unwrap();
    }
}
