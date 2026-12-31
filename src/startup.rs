//! Registration for the current Windows user. The menu reads Windows' state
//! directly so moving the executable or deleting its entry is reflected immediately.
use std::{env, ffi::OsString, io, path::Path};
use winreg::{
    HKCU, RegKey,
    enums::{KEY_QUERY_VALUE, KEY_SET_VALUE},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "AIUsageBar";
/// Entry name used before the app was renamed.
const OLD_NAME: &str = "UsageRail";

fn command(exe: &Path) -> OsString {
    let mut cmd = OsString::from("\"");
    cmd.push(exe);
    cmd.push("\" --startup");
    cmd
}

pub fn enabled() -> io::Result<bool> {
    let current = command(&env::current_exe()?);
    let entry = HKCU
        .open_subkey_with_flags(RUN, KEY_QUERY_VALUE)
        .and_then(|key| key.get_value::<OsString, _>(NAME));
    match entry {
        Ok(value) => Ok(value == current),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn set(enable: bool) -> io::Result<()> {
    if enable {
        let cmd = command(&env::current_exe()?);
        let (key, _) = HKCU.create_subkey_with_flags(RUN, KEY_SET_VALUE)?;
        key.set_value(NAME, &cmd)?;
    } else if enabled()? {
        HKCU.open_subkey_with_flags(RUN, KEY_SET_VALUE)?
            .delete_value(NAME)?;
    }
    remove_old()?;
    if enabled()? != enable {
        return Err(io::Error::other(
            "AI Usage Bar startup setting was not saved",
        ));
    }
    Ok(())
}

fn remove_old() -> io::Result<()> {
    match HKCU
        .open_subkey_with_flags(RUN, KEY_SET_VALUE)
        .and_then(|key| key.delete_value(OLD_NAME))
    {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Carries automatic startup over from the entry used before the rename.
pub fn migrate() -> io::Result<()> {
    let key = HKCU.open_subkey_with_flags(RUN, KEY_QUERY_VALUE | KEY_SET_VALUE)?;
    rename_entry(&key, &command(&env::current_exe()?))
}

fn rename_entry(key: &RegKey, cmd: &OsString) -> io::Result<()> {
    match key.get_value::<OsString, _>(OLD_NAME) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    // Write the new entry first: a failure must not lose the startup setting.
    if key.get_raw_value(NAME).is_err() {
        key.set_value(NAME, cmd)?;
    }
    key.delete_value(OLD_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_paths_with_spaces_and_unicode() {
        let path = Path::new(r"C:\사용자 앱\AIUsageBar.exe");
        assert_eq!(command(path), r#""C:\사용자 앱\AIUsageBar.exe" --startup"#);
    }

    #[test]
    fn old_entry_moves_to_the_new_name() {
        // A scratch key, so the test never touches the real startup entries.
        let path = format!(r"Software\AIUsageBar.Test.{}", std::process::id());
        let (key, _) = HKCU.create_subkey(&path).unwrap();
        let new = OsString::from("new");
        let get = |name| key.get_value::<OsString, _>(name).ok();

        rename_entry(&key, &new).unwrap();
        let untouched = get(NAME);
        key.set_value(OLD_NAME, &OsString::from("old")).unwrap();
        rename_entry(&key, &new).unwrap();
        let moved = (get(NAME), get(OLD_NAME));
        key.set_value(OLD_NAME, &OsString::from("old")).unwrap();
        rename_entry(&key, &OsString::from("other")).unwrap();
        let kept = (get(NAME), get(OLD_NAME));
        HKCU.delete_subkey_all(&path).unwrap();

        assert_eq!(untouched, None);
        assert_eq!(moved, (Some(new.clone()), None));
        assert_eq!(kept, (Some(new), None));
    }
}
