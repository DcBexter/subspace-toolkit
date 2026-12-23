//! Finds newer GitHub releases and replaces the unpacked toolkit folder with them.

use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

const RELEASES: &str =
    "https://api.github.com/repos/DcBexter/subspace-toolkit/releases?per_page=100";
const EXE: &str = "subspace-toolkit.exe";
/// Working folder next to the program, so every move stays on the same drive.
const WORK: &str = ".update";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// Version and notes of every release above the running one, newest first.
    pub changes: Vec<(String, String)>,
    url: String,
    sha256: String,
}

#[derive(Default)]
pub struct Updater {
    checking: Option<Receiver<Option<Release>>>,
    installing: Option<Receiver<Result<(), String>>>,
    pub available: Option<Release>,
    pub error: Option<String>,
}

impl Updater {
    /// Removes the previous version and looks for a newer one. Being offline is not worth a message.
    pub fn start(ctx: &egui::Context) -> Self {
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let Ok(folder) = folder() {
                remove_work(&folder);
            }
            let _ = sender.send(download(RELEASES, 1).ok().and_then(|data| newer(&data)));
            ctx.request_repaint();
        });
        Self {
            checking: Some(receiver),
            ..Self::default()
        }
    }

    pub fn installing(&self) -> bool {
        self.installing.is_some()
    }

    pub fn install(&mut self, ctx: &egui::Context) {
        let Some(release) = self.available.clone() else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        self.error = None;
        self.installing = Some(receiver);
        std::thread::spawn(move || {
            let _ = sender.send(install(&release));
            ctx.request_repaint();
        });
    }

    /// Returns true once the new version is running and this one should close.
    pub fn poll(&mut self) -> bool {
        if let Some(found) = self.checking.as_ref().and_then(|r| r.try_recv().ok()) {
            self.checking = None;
            self.available = found;
        }
        let Some(result) = self.installing.as_ref().and_then(|r| match r.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("worker stopped".into())),
            Err(mpsc::TryRecvError::Empty) => None,
        }) else {
            return false;
        };
        self.installing = None;
        self.error = result.err();
        self.error.is_none()
    }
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

fn download(url: &str, minutes: u64) -> Result<Vec<u8>, String> {
    use ureq::tls::{RootCerts, TlsConfig};
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(minutes * 60)))
        .user_agent(concat!("SubspaceToolkit/", env!("CARGO_PKG_VERSION")))
        // Windows certificates, otherwise it fails behind virus scanners that inspect HTTPS.
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    response
        .body_mut()
        .with_config()
        .limit(500 << 20)
        .read_to_vec()
        .map_err(|e| e.to_string())
}

fn parse(version: &str) -> Option<[u32; 3]> {
    let parts: Option<Vec<u32>> = version.split('.').map(|part| part.parse().ok()).collect();
    parts?.try_into().ok()
}

fn newer(json: &[u8]) -> Option<Release> {
    let releases: Vec<serde_json::Value> = serde_json::from_slice(json).ok()?;
    let current = parse(env!("CARGO_PKG_VERSION"))?;
    let mut newer: Vec<_> = releases
        .iter()
        .filter(|release| release["draft"] != true && release["prerelease"] != true)
        .filter_map(|release| {
            let version = release["tag_name"].as_str()?.strip_prefix('v')?;
            Some((parse(version)?, version, release))
        })
        .filter(|(number, ..)| *number > current)
        .collect();
    newer.sort_by_key(|(number, ..)| std::cmp::Reverse(*number));
    let (_, version, release) = *newer.first()?;
    let name = format!("SubspaceToolkit-{version}-windows-x64.zip");
    let asset = release["assets"]
        .as_array()?
        .iter()
        .find(|asset| asset["name"] == *name)?;
    Some(Release {
        version: version.into(),
        changes: newer
            .iter()
            .map(|(_, version, release)| {
                let notes = release["body"].as_str().unwrap_or_default();
                (version.to_string(), notes.to_owned())
            })
            .collect(),
        url: asset["browser_download_url"].as_str()?.into(),
        // GitHub calculates it on upload.
        sha256: asset["digest"].as_str()?.strip_prefix("sha256:")?.into(),
    })
}

fn install(release: &Release) -> Result<(), String> {
    let folder = folder()?;
    let data = download(&release.url, 30)?;
    let actual: String = Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if !actual.eq_ignore_ascii_case(&release.sha256) {
        return Err("checksum mismatch".into());
    }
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
        e.to_string()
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

    fn release(tag: &str, digest: &str) -> serde_json::Value {
        let version = tag.trim_start_matches('v');
        serde_json::json!({"tag_name": tag, "body": format!("- {tag}"), "assets": [
            {"name": "SHA256SUMS.txt", "browser_download_url": "https://x/s", "digest": digest},
            {"name": format!("SubspaceToolkit-{version}-windows-x64.zip"),
             "browser_download_url": "https://x/z", "digest": digest},
        ]})
    }

    fn found(releases: &[serde_json::Value]) -> Option<Release> {
        newer(&serde_json::to_vec(releases).unwrap())
    }

    #[test]
    fn only_newer_versions_with_checksum_are_offered() {
        let update = found(&[release("v99.10.0", "sha256:ab")]).unwrap();
        assert_eq!(update.version, "99.10.0");
        assert_eq!((&*update.url, &*update.sha256), ("https://x/z", "ab"));
        assert!(parse("1.10.0") > parse("1.9.9"));
        let current = concat!("v", env!("CARGO_PKG_VERSION"));
        for tag in [current, "v0.0.1", "v99.0", "v99.0.0-beta", "99.0.0"] {
            assert_eq!(found(&[release(tag, "sha256:ab")]), None, "{tag}");
        }
        assert_eq!(found(&[release("v99.0.0", "md5:ab")]), None);
        assert_eq!(newer(b"<html>"), None);
    }

    #[test]
    fn changes_cover_the_versions_above_the_running_one() {
        let current = concat!("v", env!("CARGO_PKG_VERSION"));
        let mut all = [
            "v0.0.1", current, "v99.0.0", "v99.10.0", "v99.2.0", "v99.11.0",
        ]
        .map(|tag| release(tag, "sha256:ab"));
        all[5]["draft"] = true.into();
        let update = found(&all).unwrap();
        let expected = ["99.10.0", "99.2.0", "99.0.0"].map(|v| (v.to_owned(), format!("- v{v}")));
        assert_eq!(update.version, "99.10.0");
        assert_eq!(update.changes, expected);
    }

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
