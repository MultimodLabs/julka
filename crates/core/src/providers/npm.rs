use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpmPackage {
    pub name: &'static str,
    pub version: &'static str,
}

impl fmt::Display for NpmPackage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.name, self.version)
    }
}

impl NpmPackage {
    fn folder(&self) -> String {
        self.name.replace('/', "__")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallError {
    Io(String),
    Failed(String),
    Unusable(String),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(reason) => write!(f, "The package folder is not usable: {reason}"),
            Self::Failed(output) => write!(f, "npm could not install the package: {output}"),
            Self::Unusable(spec) => write!(f, "{spec} was installed without a usable entry point"),
        }
    }
}

impl From<io::Error> for InstallError {
    fn from(error: io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

pub trait PackageInstaller {
    fn install(&self, package: &NpmPackage, prefix: &Path) -> Result<(), InstallError>;
}

pub struct Npm {
    program: PathBuf,
}

impl Npm {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }
}

impl PackageInstaller for Npm {
    fn install(&self, package: &NpmPackage, prefix: &Path) -> Result<(), InstallError> {
        let output = Command::new(&self.program)
            .args([
                "install",
                "--prefix",
                ".",
                "--save-exact",
                "--no-audit",
                "--no-fund",
            ])
            .arg(package.to_string())
            .current_dir(prefix)
            .output()?;
        if output.status.success() {
            return Ok(());
        }
        Err(InstallError::Failed(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ))
    }
}

pub struct PackageStore<'a, I> {
    root: PathBuf,
    installer: &'a I,
}

impl<'a, I: PackageInstaller> PackageStore<'a, I> {
    pub fn new(root: impl Into<PathBuf>, installer: &'a I) -> Self {
        Self {
            root: root.into(),
            installer,
        }
    }

    pub fn ensure(&self, package: &NpmPackage) -> Result<PathBuf, InstallError> {
        let folder = self.root.join(package.folder());
        let installed = folder.join(package.version);
        if let Some(entry) = usable(&installed, package) {
            return Ok(entry);
        }
        fs::create_dir_all(&folder)?;
        let staging = tempfile::Builder::new()
            .prefix(".staging-")
            .tempdir_in(&folder)?;
        let entry = self
            .stage(package, staging.path())
            .and_then(|entry| promote(staging.path(), &installed, entry, package));
        drop(staging);
        if entry.is_err() {
            remove_empty(&folder);
        }
        entry
    }

    fn stage(&self, package: &NpmPackage, staging: &Path) -> Result<PathBuf, InstallError> {
        self.installer.install(package, staging)?;
        entry_point(staging, package).ok_or_else(|| InstallError::Unusable(package.to_string()))
    }
}

fn promote(
    staging: &Path,
    installed: &Path,
    entry: PathBuf,
    package: &NpmPackage,
) -> Result<PathBuf, InstallError> {
    if let Some(theirs) = usable(installed, package) {
        return Ok(theirs);
    }
    if installed.exists() {
        fs::remove_dir_all(installed)?;
    }
    fs::rename(staging, installed)?;
    Ok(installed.join(entry))
}

fn remove_empty(dir: &Path) {
    let _ = fs::remove_dir(dir);
}

fn usable(installed: &Path, package: &NpmPackage) -> Option<PathBuf> {
    entry_point(installed, package).map(|entry| installed.join(entry))
}

fn entry_point(prefix: &Path, package: &NpmPackage) -> Option<PathBuf> {
    let folder = Path::new("node_modules").join(package.name);
    let manifest: Value =
        serde_json::from_slice(&fs::read(prefix.join(&folder).join("package.json")).ok()?).ok()?;
    if manifest["version"] != package.version {
        return None;
    }
    let bin = match &manifest["bin"] {
        Value::String(path) => path.as_str(),
        Value::Object(bins) => own_bin(bins, package)?.as_str()?,
        _ => return None,
    };
    Some(folder.join(bin)).filter(|entry| prefix.join(entry).is_file())
}

fn own_bin<'a>(bins: &'a Map<String, Value>, package: &NpmPackage) -> Option<&'a Value> {
    let unscoped = package.name.rsplit('/').next()?;
    bins.get(unscoped)
        .or_else(|| bins.values().next().filter(|_| bins.len() == 1))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::*;

    const ADAPTER: NpmPackage = NpmPackage {
        name: "@scope/adapter",
        version: "1.2.3",
    };

    fn publish(prefix: &Path, version: &str, bin: serde_json::Value) {
        let package = prefix.join("node_modules/@scope/adapter");
        fs::create_dir_all(package.join("dist")).unwrap();
        fs::write(package.join("dist/index.js"), "").unwrap();
        let manifest =
            serde_json::json!({"name": "@scope/adapter", "version": version, "bin": bin});
        fs::write(package.join("package.json"), manifest.to_string()).unwrap();
    }

    #[derive(Default)]
    struct FakeNpm {
        installs: RefCell<Vec<PathBuf>>,
        publishes: Option<&'static str>,
        fails: bool,
        meanwhile_installed: Option<PathBuf>,
    }

    impl PackageInstaller for FakeNpm {
        fn install(&self, package: &NpmPackage, prefix: &Path) -> Result<(), InstallError> {
            self.installs.borrow_mut().push(prefix.to_path_buf());
            if let Some(installed) = &self.meanwhile_installed {
                publish(
                    installed,
                    package.version,
                    serde_json::json!("dist/index.js"),
                );
                fs::write(installed.join("theirs"), "").unwrap();
            }
            if self.fails {
                return Err(InstallError::Failed(format!(
                    "{} unreachable",
                    package.name
                )));
            }
            if let Some(version) = self.publishes {
                publish(
                    prefix,
                    version,
                    serde_json::json!({"adapter": "dist/index.js"}),
                );
            }
            Ok(())
        }
    }

    fn installing(version: &'static str) -> FakeNpm {
        FakeNpm {
            publishes: Some(version),
            ..FakeNpm::default()
        }
    }

    fn installed_dir(root: &Path) -> PathBuf {
        root.join("@scope__adapter").join("1.2.3")
    }

    #[test]
    fn an_installed_package_is_used_without_installing_it_again() {
        let root = tempfile::tempdir().unwrap();
        publish(
            &installed_dir(root.path()),
            "1.2.3",
            serde_json::json!({"adapter": "dist/index.js"}),
        );
        let npm = FakeNpm::default();

        let entry = PackageStore::new(root.path(), &npm)
            .ensure(&ADAPTER)
            .unwrap();

        assert_eq!(
            entry,
            installed_dir(root.path()).join("node_modules/@scope/adapter/dist/index.js")
        );
        assert!(npm.installs.borrow().is_empty());
    }

    #[test]
    fn a_missing_package_is_installed_once_then_used() {
        let root = tempfile::tempdir().unwrap();
        let npm = installing("1.2.3");
        let store = PackageStore::new(root.path(), &npm);

        let first = store.ensure(&ADAPTER).unwrap();
        let second = store.ensure(&ADAPTER).unwrap();

        assert_eq!(first, second);
        assert!(first.is_file());
        assert_eq!(npm.installs.borrow().len(), 1);
    }

    #[test]
    fn a_package_left_at_another_version_is_installed_again() {
        let root = tempfile::tempdir().unwrap();
        publish(
            &installed_dir(root.path()),
            "1.0.0",
            serde_json::json!({"adapter": "dist/index.js"}),
        );
        let npm = installing("1.2.3");

        let entry = PackageStore::new(root.path(), &npm)
            .ensure(&ADAPTER)
            .unwrap();

        assert!(entry.is_file());
        assert_eq!(npm.installs.borrow().len(), 1);
    }

    #[test]
    fn a_package_whose_bin_is_a_single_path_is_used() {
        let root = tempfile::tempdir().unwrap();
        publish(
            &installed_dir(root.path()),
            "1.2.3",
            serde_json::json!("dist/index.js"),
        );

        let entry = PackageStore::new(root.path(), &FakeNpm::default())
            .ensure(&ADAPTER)
            .unwrap();

        assert!(entry.ends_with("dist/index.js"));
    }

    #[test]
    fn a_package_with_several_bins_runs_the_one_named_after_it() {
        let root = tempfile::tempdir().unwrap();
        publish(
            &installed_dir(root.path()),
            "1.2.3",
            serde_json::json!({"a-helper": "dist/helper.js", "adapter": "dist/index.js"}),
        );

        let entry = PackageStore::new(root.path(), &FakeNpm::default())
            .ensure(&ADAPTER)
            .unwrap();

        assert!(entry.ends_with("dist/index.js"));
    }

    #[test]
    fn a_single_bin_is_used_whatever_its_name() {
        let root = tempfile::tempdir().unwrap();
        publish(
            &installed_dir(root.path()),
            "1.2.3",
            serde_json::json!({"other-name": "dist/index.js"}),
        );

        let entry = PackageStore::new(root.path(), &FakeNpm::default())
            .ensure(&ADAPTER)
            .unwrap();

        assert!(entry.ends_with("dist/index.js"));
    }

    #[test]
    fn a_package_installed_meanwhile_by_another_julka_is_kept() {
        let root = tempfile::tempdir().unwrap();
        let npm = FakeNpm {
            meanwhile_installed: Some(installed_dir(root.path())),
            ..installing("1.2.3")
        };

        let entry = PackageStore::new(root.path(), &npm)
            .ensure(&ADAPTER)
            .unwrap();

        assert!(entry.is_file());
        assert!(installed_dir(root.path()).join("theirs").exists());
    }

    #[test]
    fn a_failed_install_is_reported_and_leaves_nothing_behind() {
        let root = tempfile::tempdir().unwrap();
        let npm = FakeNpm {
            fails: true,
            ..FakeNpm::default()
        };

        let error = PackageStore::new(root.path(), &npm)
            .ensure(&ADAPTER)
            .unwrap_err();

        assert_eq!(
            error,
            InstallError::Failed("@scope/adapter unreachable".into())
        );
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn an_install_that_brings_another_version_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let npm = installing("9.9.9");

        let error = PackageStore::new(root.path(), &npm)
            .ensure(&ADAPTER)
            .unwrap_err();

        assert_eq!(error, InstallError::Unusable("@scope/adapter@1.2.3".into()));
        assert!(!installed_dir(root.path()).exists());
    }

    #[test]
    fn an_install_that_brings_nothing_is_refused() {
        let root = tempfile::tempdir().unwrap();

        let error = PackageStore::new(root.path(), &FakeNpm::default())
            .ensure(&ADAPTER)
            .unwrap_err();

        assert_eq!(error, InstallError::Unusable("@scope/adapter@1.2.3".into()));
    }

    #[test]
    fn a_package_without_an_entry_point_is_not_used() {
        let root = tempfile::tempdir().unwrap();
        publish(
            &installed_dir(root.path()),
            "1.2.3",
            serde_json::json!(null),
        );

        let error = PackageStore::new(root.path(), &FakeNpm::default())
            .ensure(&ADAPTER)
            .unwrap_err();

        assert_eq!(error, InstallError::Unusable("@scope/adapter@1.2.3".into()));
    }

    #[test]
    fn each_install_error_explains_itself() {
        assert_eq!(
            [
                InstallError::Io("denied".into()),
                InstallError::Failed("ENOTFOUND".into()),
                InstallError::Unusable("a@1".into()),
            ]
            .map(|error| error.to_string()),
            [
                "The package folder is not usable: denied",
                "npm could not install the package: ENOTFOUND",
                "a@1 was installed without a usable entry point",
            ]
        );
    }

    #[test]
    fn an_unreadable_root_is_reported() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("not-a-dir");
        fs::write(&file, "").unwrap();

        let error = PackageStore::new(&file, &installing("1.2.3"))
            .ensure(&ADAPTER)
            .unwrap_err();

        assert!(matches!(error, InstallError::Io(_)));
    }

    #[cfg(unix)]
    #[test]
    fn npm_installs_the_exact_version_into_the_prefix() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let npm = dir.path().join("npm");
        fs::write(&npm, "#!/bin/sh\necho \"$@\" > \"$PWD/args\"\n").unwrap();
        fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
        let prefix = dir.path().join("prefix");
        fs::create_dir(&prefix).unwrap();

        Npm::new(&npm).install(&ADAPTER, &prefix).unwrap();

        assert_eq!(
            fs::read_to_string(prefix.join("args")).unwrap().trim(),
            "install --prefix . --save-exact --no-audit --no-fund @scope/adapter@1.2.3"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_failing_npm_reports_what_it_said() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let npm = dir.path().join("npm");
        fs::write(&npm, "#!/bin/sh\necho 'ENOTFOUND registry' >&2\nexit 1\n").unwrap();
        fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();

        let error = Npm::new(&npm).install(&ADAPTER, dir.path()).unwrap_err();

        assert_eq!(error, InstallError::Failed("ENOTFOUND registry".into()));
    }

    #[test]
    fn a_missing_npm_is_reported() {
        let dir = tempfile::tempdir().unwrap();

        let error = Npm::new(dir.path().join("no-npm"))
            .install(&ADAPTER, dir.path())
            .unwrap_err();

        assert!(matches!(error, InstallError::Io(_)));
    }
}
