//! Registration for the current Windows user. The menu reads Windows' state
//! directly so moving the executable or deleting its entry is reflected immediately.
use std::{env, ffi::OsString, io, path::Path};
use winreg::{
    HKCU,
    enums::{KEY_QUERY_VALUE, KEY_SET_VALUE},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "UsageRail";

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
    if enabled()? != enable {
        return Err(io::Error::other("UsageRail startup setting was not saved"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_paths_with_spaces_and_unicode() {
        let path = Path::new(r"C:\사용자 앱\UsageRail.exe");
        assert_eq!(command(path), r#""C:\사용자 앱\UsageRail.exe" --startup"#);
    }
}
