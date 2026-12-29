//! Bounded read-only settings owned by the current Windows user.
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, GetDriveTypeW,
};

pub(super) fn path(filename: &str) -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let mut components = base.components();
    let Component::Prefix(prefix) = components.next()? else {
        return None;
    };
    let Prefix::Disk(drive) = prefix.kind() else {
        return None;
    };
    if !matches!(components.next(), Some(Component::RootDir))
        || !components.all(|part| matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let drive = format!("{}:\\", char::from(drive));
    let drive: Vec<_> = std::ffi::OsStr::new(&drive)
        .encode_wide()
        .chain([0])
        .collect();
    // DRIVE_FIXED. No network share, redirected store, removable disk or
    // special device endpoints are accepted by this optional reader.
    if unsafe { GetDriveTypeW(drive.as_ptr()) } != 3 {
        return None;
    }
    Some(base.join("clickless").join(filename))
}

/// Distinguish absent from unavailable. Walk existing prefixes from the
/// drive root, before treating a missing descendant as a genuine absence.
pub(super) fn read(path: &Path, limit: usize) -> Result<Option<Vec<u8>>, ()> {
    let parents: Vec<_> = path.ancestors().skip(1).collect();
    for parent in parents.into_iter().rev().filter(|part| part.has_root()) {
        match fs::symlink_metadata(parent) {
            Ok(meta)
                if meta.is_dir() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 => {}
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            _ => return Err(()),
        }
    }
    let handle = match OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    {
        Ok(handle) => handle,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
    };
    let meta = handle.metadata().map_err(|_| ())?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() > limit as u64
    {
        return Err(());
    }
    let mut content = Vec::new();
    handle
        .take(limit as u64 + 1)
        .read_to_end(&mut content)
        .map_err(|_| ())?;
    if content.len() > limit {
        return Err(());
    }
    Ok(Some(content))
}
