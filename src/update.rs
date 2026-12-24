//! Updates come from rust-bausteine. Here is what this program tells it, and how it replaces its whole folder.

use rust_bausteine::update::{Program, Special, TEXTS};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

const EXE: &str = "subspace-toolkit.exe";
/// Working folder next to the program, so every move stays on the same drive.
const WORK: &str = ".update";

pub const PROGRAM: Program = Program {
    name: "Subspace Toolkit",
    about: "",
    repo: "https://github.com/DcBexter/subspace-toolkit",
    version: env!("CARGO_PKG_VERSION"),
    // Only for the window about the program, which this one does not have.
    licence: "",
    licences: "",
    // Not an unpacked release, so a development build: there is no file for it.
    exe: "",
    tar_gz: "",
    deb: "",
    rpm: "",
    in_archive: "",
    packaged: "",
    companions: &[],
    start_args: &[],
    terminal: false,
    special: || {
        folder().ok().map(|_| Special {
            file: "SubspaceToolkit-{version}-windows-x64.zip",
            // Before that the toolkit could not update itself.
            oldest: "0.1.3",
            install,
        })
    },
    translate,
};

/// The language chosen in the program, for the texts of the library.
pub static GERMAN: AtomicBool = AtomicBool::new(false);

fn german() -> bool {
    GERMAN.load(Ordering::Relaxed)
}

fn translate(english: &'static str) -> &'static str {
    let text = TEXTS.iter().find(|text| german() && text.0 == english);
    text.map_or(english, |text| text.1)
}

/// Removes the previous version.
pub fn clean_up() {
    std::thread::spawn(|| folder().map(|folder| remove_work(&folder)));
}

fn folder() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let folder = exe.parent().ok_or("program has no folder")?;
    // A development build must never replace the build folder.
    if !folder.join("payload").is_dir() {
        return Err("not an unpacked release".into());
    }
    Ok(folder.to_owned())
}

fn install(data: Vec<u8>) -> Result<(), String> {
    let folder = folder()?;
    let work = folder.join(WORK);
    remove_work(&folder);
    let (new, old) = (work.join("new"), work.join("old"));
    let unpacked = (|| {
        fs::create_dir_all(&new)?;
        let archive = work.join("package.zip");
        fs::write(&archive, &data)?;
        // Windows brings a tar.exe that reads ZIP. The full path avoids other programs of that name.
        let system = std::env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let status = Command::new(Path::new(&system).join("System32/tar.exe"))
            .arg("-xf")
            .arg(&archive)
            .arg("-C")
            .arg(&new)
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if !status.success() || !new.join(EXE).is_file() || !new.join("payload").is_dir() {
            return Err(io::Error::other("package is incomplete"));
        }
        Ok(())
    })();
    let result = unpacked
        .and_then(|()| swap(&folder, &new, &old))
        .and_then(|moved| {
            Command::new(folder.join(EXE))
                .current_dir(&folder)
                .spawn()
                .map(drop)
                .inspect_err(|_| roll_back(&folder, &new, &old, &moved))
        });
    result.map_err(|e| {
        remove_work(&folder);
        if german() {
            format!(
                "Es wurde nichts verändert. Bitte das Spiel schließen und erneut versuchen. ({e})"
            )
        } else {
            format!("Nothing was changed. Please close the game and try again. ({e})")
        }
    })
}

/// Moves every entry of the package into the folder and the previous one to `old`.
/// Either everything is replaced or nothing. Own translations in `locales` stay.
fn swap(folder: &Path, new: &Path, old: &Path) -> io::Result<Vec<std::ffi::OsString>> {
    fs::create_dir_all(old)?;
    let locales = folder.join("locales");
    if locales.is_dir() {
        for file in fs::read_dir(&locales)?.flatten() {
            let target = new.join("locales").join(file.file_name());
            if !target.exists() && file.path().is_file() {
                fs::create_dir_all(new.join("locales"))?;
                fs::copy(file.path(), target)?;
            }
        }
    }
    let mut moved = Vec::new();
    for entry in fs::read_dir(new)?.collect::<io::Result<Vec<_>>>()? {
        let name = entry.file_name();
        let target = folder.join(&name);
        let step = (|| {
            if target.exists() {
                // Works for the running program, fails while the game still uses a file.
                fs::rename(&target, old.join(&name))?;
            }
            fs::rename(entry.path(), &target).inspect_err(|_| {
                let _ = fs::rename(old.join(&name), &target);
            })
        })();
        if let Err(error) = step {
            roll_back(folder, new, old, &moved);
            return Err(error);
        }
        moved.push(name);
    }
    Ok(moved)
}

fn roll_back(folder: &Path, new: &Path, old: &Path, moved: &[std::ffi::OsString]) {
    for name in moved.iter().rev() {
        let _ = fs::rename(folder.join(name), new.join(name));
        let _ = fs::rename(old.join(name), folder.join(name));
    }
}

/// Right after an update the previous program may still be closing.
fn remove_work(folder: &Path) {
    let work = folder.join(WORK);
    for _ in 0..20 {
        if !work.exists() || fs::remove_dir_all(&work).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let folder =
            std::env::temp_dir().join(format!("subspace-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let (new, old) = (folder.join(".update/new"), folder.join(".update/old"));
        for (root, text) in [(&folder, "old"), (&new, "new")] {
            for file in [EXE, "live/host.dll", "payload/mod.dll", "locales/en.json"] {
                let path = root.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            }
        }
        fs::write(folder.join("locales/fr.json"), "own").unwrap();
        (folder, new, old)
    }

    #[test]
    fn update_replaces_everything_but_own_translations() {
        let (folder, new, old) = fixture("ok");
        let moved = swap(&folder, &new, &old).unwrap();
        for file in [EXE, "live/host.dll", "payload/mod.dll", "locales/en.json"] {
            assert_eq!(fs::read(folder.join(file)).unwrap(), b"new", "{file}");
        }
        assert_eq!(fs::read(folder.join("locales/fr.json")).unwrap(), b"own");
        roll_back(&folder, &new, &old, &moved);
        assert_eq!(fs::read(folder.join(EXE)).unwrap(), b"old");
        assert_eq!(fs::read(folder.join("locales/fr.json")).unwrap(), b"own");
        remove_work(&folder);
        assert!(!folder.join(WORK).exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn file_in_use_leaves_the_old_version_complete() {
        let (folder, new, old) = fixture("busy");
        // Like a DLL loaded by the game: its folder cannot be moved.
        let busy = fs::File::open(folder.join("payload/mod.dll")).unwrap();
        assert!(swap(&folder, &new, &old).is_err());
        drop(busy);
        for file in [EXE, "live/host.dll", "payload/mod.dll", "locales/en.json"] {
            assert_eq!(fs::read(folder.join(file)).unwrap(), b"old", "{file}");
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
