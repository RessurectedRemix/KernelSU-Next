//! Choose a single owner for module filesystem changes.

use anyhow::{Result, bail};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Auto,
    NoMount,
    Off,
}

impl Mode {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim() {
            "auto" => Ok(Self::Auto),
            "nomount" => Ok(Self::NoMount),
            "off" => Ok(Self::Off),
            _ => bail!("NoMount mode must be auto, nomount, or off"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    NoMount,
    Metamodule,
    None,
}

pub fn choose_owner(mode: Mode, external: bool, ready: bool, safe: bool) -> Result<Owner> {
    if safe {
        return Ok(Owner::None);
    }
    if external {
        if mode == Mode::NoMount {
            bail!(
                "an enabled metamodule owns filesystem injection; disable it and reboot before selecting NoMount"
            );
        }
        return Ok(Owner::Metamodule);
    }
    match (mode, ready) {
        (Mode::Off, _) | (Mode::Auto, false) => Ok(Owner::None),
        (Mode::Auto | Mode::NoMount, true) => Ok(Owner::NoMount),
        (Mode::NoMount, false) => bail!("NoMount requested but the kernel driver is not ready"),
    }
}

#[cfg(target_os = "android")]
fn read_mode() -> Result<Mode> {
    use anyhow::Context;
    match std::fs::read_to_string(crate::defs::NOMOUNT_MODE) {
        Ok(value) => Mode::parse(&value),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Mode::Auto),
        Err(e) => Err(e).context("read NoMount mode"),
    }
}

#[cfg(target_os = "android")]
pub fn set_mode(value: &str) -> Result<()> {
    use anyhow::Context;
    use std::io::Write;
    Mode::parse(value)?;
    let path = std::path::Path::new(crate::defs::NOMOUNT_MODE);
    let parent = path.parent().context("NoMount mode has no parent")?;
    std::fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    writeln!(temp, "{}", value.trim())?;
    temp.as_file().sync_all()?;
    temp.persist(path).context("persist NoMount mode")?;
    println!("NoMount mode saved; reboot to apply the provider change");
    Ok(())
}

#[cfg(target_os = "android")]
fn external_owner() -> bool {
    crate::metamodule::get_metamodule_path().is_some_and(|path| {
        path.is_dir() && !path.join("disable").exists() && !path.join("remove").exists()
    })
}

#[cfg(target_os = "android")]
pub fn selected_owner() -> Result<Owner> {
    choose_owner(
        read_mode()?,
        external_owner(),
        crate::nomount::Driver::kernel().probe().ready(),
        crate::utils::is_safe_mode(),
    )
}

#[cfg(target_os = "android")]
pub fn ensure_mutation_allowed() -> Result<()> {
    if crate::utils::is_safe_mode() {
        bail!("NoMount changes are disabled in safe mode");
    }
    if external_owner() {
        bail!("NoMount changes refused: an enabled metamodule owns injection");
    }
    if read_mode()? == Mode::Off {
        bail!("NoMount is off; select auto or nomount and reboot first");
    }
    Ok(())
}

#[cfg(target_os = "android")]
pub fn operation_lock() -> Result<std::fs::File> {
    operation_lock_at(std::path::Path::new(crate::defs::NOMOUNT_OPERATION_LOCK))
}

#[cfg(any(target_os = "android", test))]
fn operation_lock_at(path: &std::path::Path) -> Result<std::fs::File> {
    use anyhow::Context;
    use std::os::fd::AsRawFd;
    std::fs::create_dir_all(path.parent().context("NoMount lock has no parent")?)?;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    // SAFETY: the file descriptor stays live in the returned lock guard.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(std::io::Error::last_os_error()).context("another NoMount operation is active");
    }
    Ok(file)
}

#[cfg(target_os = "android")]
pub fn read_opaque(path: &std::path::Path) -> Result<bool> {
    use anyhow::Context;
    match extattr::lgetxattr(path, "trusted.overlay.opaque") {
        Ok(value) => Ok(value == b"y"),
        Err(e) if e.0 == libc::ENODATA => Ok(false),
        Err(e) => Err(anyhow::anyhow!(e))
            .with_context(|| format!("read opaque flag of {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_ownership_matrix() {
        for mode in [Mode::Auto, Mode::NoMount, Mode::Off] {
            for external in [false, true] {
                for ready in [false, true] {
                    assert_eq!(
                        choose_owner(mode, external, ready, true).unwrap(),
                        Owner::None
                    );
                }
            }
        }
        assert_eq!(
            choose_owner(Mode::Auto, true, true, false).unwrap(),
            Owner::Metamodule
        );
        assert_eq!(
            choose_owner(Mode::Auto, false, true, false).unwrap(),
            Owner::NoMount
        );
        assert_eq!(
            choose_owner(Mode::Auto, false, false, false).unwrap(),
            Owner::None
        );
        assert_eq!(
            choose_owner(Mode::Off, false, true, false).unwrap(),
            Owner::None
        );
        assert_eq!(
            choose_owner(Mode::Off, true, true, false).unwrap(),
            Owner::Metamodule
        );
        assert!(choose_owner(Mode::NoMount, true, true, false).is_err());
        assert!(choose_owner(Mode::NoMount, false, false, false).is_err());
    }

    #[test]
    fn invalid_modes_do_not_silently_enable_injection() {
        assert!(Mode::parse("garbage").is_err());
        assert!(Mode::parse("").is_err());
        assert_eq!(Mode::parse("auto\n").unwrap(), Mode::Auto);
    }
    #[test]
    fn concurrent_operations_are_rejected_until_the_guard_drops() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("operation.lock");
        let first = operation_lock_at(&path).unwrap();
        assert!(operation_lock_at(&path).is_err());
        drop(first);
        assert!(operation_lock_at(&path).is_ok());
    }
}
