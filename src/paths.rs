//! Where the dashboard keeps its files.
//!
//! Settings, generated images, data and logs live in one *data folder*.
//! Bundled read-only files (fonts, layouts) are looked up in the data folder
//! first and then next to the executable, so a release zip works as is.
//!
//! The data folder is, in order:
//! 1. `WALLPAPER_DASHBOARD_HOME`, when set;
//! 2. the current folder, when it holds `dashboard.ini` (existing setups and
//!    the scheduled tasks, which start there);
//! 3. the executable's folder, when it holds `dashboard.ini` (a portable copy);
//! 4. `%LOCALAPPDATA%\WallpaperDashboard`, when it holds `dashboard.ini`
//!    (setups made before step 5 existed);
//! 5. the executable's folder, when it is an unpacked release (it has the
//!    bundled layout), so `init` in a fresh zip folder keeps everything there;
//! 6. `%LOCALAPPDATA%\WallpaperDashboard`, the per-user default.
//!
//! Paths given on the command line are taken as typed (relative to the
//! current folder), as with any other program.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const HOME_VARIABLE: &str = "WALLPAPER_DASHBOARD_HOME";
pub const MARKER_FILE: &str = "dashboard.ini";
/// Shipped next to the executable in a release zip, but not in `target\release`.
pub const RELEASE_FILE: &str = "layouts/calendar-dashboard.xml";
const PER_USER_FOLDER: &str = "WallpaperDashboard";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    pub dir: PathBuf,
    /// Why this folder was chosen, for messages.
    pub reason: &'static str,
}

/// What the choice depends on, gathered once so the rule can be tested.
pub struct Surroundings {
    pub variable: Option<PathBuf>,
    pub current_dir: Option<PathBuf>,
    pub exe_dir: Option<PathBuf>,
    pub local_app_data: Option<PathBuf>,
}

pub fn choose_home(
    around: &Surroundings,
    has_marker: impl Fn(&Path) -> bool,
    is_release: impl Fn(&Path) -> bool,
) -> Home {
    if let Some(dir) = around
        .variable
        .as_ref()
        .filter(|dir| !dir.as_os_str().is_empty())
    {
        // A relative value is taken from the current folder once, so the
        // scheduled task gets an absolute working folder.
        let dir = match around.current_dir.as_ref() {
            Some(current) if dir.is_relative() => current.join(dir),
            _ => dir.clone(),
        };
        return Home {
            dir,
            reason: "set by WALLPAPER_DASHBOARD_HOME",
        };
    }
    if let Some(dir) = around.current_dir.as_ref().filter(|dir| has_marker(dir)) {
        return Home {
            dir: dir.clone(),
            reason: "the current folder has dashboard.ini",
        };
    }
    if let Some(dir) = around.exe_dir.as_ref().filter(|dir| has_marker(dir)) {
        return Home {
            dir: dir.clone(),
            reason: "the program's folder has dashboard.ini",
        };
    }
    let per_user = around
        .local_app_data
        .as_ref()
        .map(|dir| dir.join(PER_USER_FOLDER));
    if let Some(dir) = per_user.as_ref().filter(|dir| has_marker(dir)) {
        return Home {
            dir: dir.clone(),
            reason: "the per-user folder has dashboard.ini",
        };
    }
    if let Some(dir) = around.exe_dir.as_ref().filter(|dir| is_release(dir)) {
        return Home {
            dir: dir.clone(),
            reason: "the program's folder is an unpacked release",
        };
    }
    match per_user {
        Some(dir) => Home {
            dir,
            reason: "per-user default",
        },
        None => Home {
            dir: around
                .current_dir
                .clone()
                .unwrap_or_else(|| PathBuf::from(".")),
            reason: "LOCALAPPDATA is not set; using the current folder",
        },
    }
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
}

pub fn home() -> &'static Home {
    static HOME: OnceLock<Home> = OnceLock::new();
    HOME.get_or_init(|| {
        let around = Surroundings {
            variable: std::env::var_os(HOME_VARIABLE).map(PathBuf::from),
            current_dir: std::env::current_dir().ok(),
            exe_dir: exe_dir(),
            local_app_data: std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        };
        choose_home(
            &around,
            |dir| dir.join(MARKER_FILE).is_file(),
            |dir| join(dir, RELEASE_FILE).is_file(),
        )
    })
}

/// A settings, output, data or log path inside the data folder.
pub fn data(relative: &str) -> PathBuf {
    join(&home().dir, relative)
}

/// Joins a `/`-separated relative path one part at a time, so Windows
/// paths print with `\` throughout.
fn join(base: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .filter(|part| !part.is_empty())
        .fold(base.to_path_buf(), |path, part| path.join(part))
}

/// A bundled file: the data folder's copy if it has one, otherwise the one
/// next to the program. When neither exists, the data folder path (so the
/// error names where it was expected).
pub fn resource(relative: &str) -> PathBuf {
    let in_home = data(relative);
    if in_home.exists() {
        return in_home;
    }
    match exe_dir().map(|dir| join(&dir, relative)) {
        Some(beside_exe) if beside_exe.exists() => beside_exe,
        _ => in_home,
    }
}

#[cfg(test)]
mod tests {
    use super::{choose_home, Surroundings};
    use std::path::{Path, PathBuf};

    fn around(variable: Option<&str>) -> Surroundings {
        Surroundings {
            variable: variable.map(PathBuf::from),
            current_dir: Some(PathBuf::from("C:/work")),
            exe_dir: Some(PathBuf::from("C:/app")),
            local_app_data: Some(PathBuf::from("C:/Users/u/AppData/Local")),
        }
    }

    #[test]
    fn the_variable_wins_over_everything() {
        let home = choose_home(&around(Some("D:/dash")), |_| true, |_| true);
        assert_eq!(home.dir, Path::new("D:/dash"));
    }

    #[test]
    fn a_relative_variable_is_made_absolute_from_the_current_folder() {
        let home = choose_home(&around(Some("dash")), |_| false, |_| true);
        assert_eq!(home.dir, Path::new("C:/work").join("dash"));
    }

    #[test]
    fn a_folder_with_dashboard_ini_is_used_current_first() {
        assert_eq!(
            choose_home(&around(None), |_| true, |_| true).dir,
            Path::new("C:/work")
        );
        assert_eq!(
            choose_home(&around(None), |dir| dir == Path::new("C:/app"), |_| true).dir,
            Path::new("C:/app")
        );
    }

    #[test]
    fn otherwise_the_per_user_folder_and_an_empty_variable_is_ignored() {
        let home = choose_home(&around(Some("")), |_| false, |_| false);
        assert_eq!(
            home.dir,
            Path::new("C:/Users/u/AppData/Local").join("WallpaperDashboard")
        );
        assert_eq!(home.reason, "per-user default");
    }

    #[test]
    fn an_unpacked_release_is_used_unless_the_per_user_folder_is_set_up() {
        let per_user = Path::new("C:/Users/u/AppData/Local").join("WallpaperDashboard");
        let fresh = choose_home(&around(None), |_| false, |dir| dir == Path::new("C:/app"));
        assert_eq!(fresh.dir, Path::new("C:/app"));
        assert_eq!(fresh.reason, "the program's folder is an unpacked release");
        let existing = choose_home(&around(None), |dir| dir == per_user, |_| true);
        assert_eq!(existing.dir, per_user);
        let development = choose_home(&around(None), |_| false, |_| false);
        assert_eq!(development.dir, per_user);
    }
}
