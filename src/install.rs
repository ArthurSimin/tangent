//! Finds, checks and remembers a Geometry Dash installation.
//! The game folder is only ever read, never written to.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

const APP_ID: &str = "322170";

#[derive(Clone, Debug, PartialEq)]
pub struct Install {
    pub path: PathBuf,
    /// Where the game keeps its pictures and music.
    pub resources: PathBuf,
    pub steam_build: Option<String>,
    pub has_geode: bool,
}

impl Install {
    /// Checks a folder the user picked. Picking `Resources` itself also works.
    pub fn open(picked: &Path) -> Result<Self, String> {
        if !picked.is_dir() {
            return Err("That folder doesn't exist, or its drive isn't connected.".into());
        }
        let root = if picked.file_name().is_some_and(|n| n == "Resources") {
            picked.parent().unwrap_or(picked)
        } else {
            picked
        };

        // On macOS the game lives inside an .app bundle.
        let bundle = [root.join("Contents"), root.join("Geometry Dash.app/Contents")]
            .into_iter()
            .find(|c| c.join("MacOS/Geometry Dash").is_file());
        let resources = match &bundle {
            Some(contents) => contents.join("Resources"),
            None if root.join("GeometryDash.exe").is_file() => root.join("Resources"),
            None => {
                return Err("Geometry Dash isn't in that folder. \
                            Pick the one that contains GeometryDash.exe."
                    .into());
            }
        };
        for file in ["GJ_GameSheet.plist", "StereoMadness.mp3"] {
            if !resources.join(file).is_file() {
                return Err(format!(
                    "This installation is incomplete: Resources/{file} is missing. \
                     Verify the game files in Steam, then try again."
                ));
            }
        }

        let path = root.canonicalize().map_err(|e| e.to_string())?;
        Ok(Self {
            steam_build: steam_build(&path),
            has_geode: path.join("geode").is_dir(),
            resources,
            path,
        })
    }
}

/// Reads the build number from the Steam manifest two levels above the game.
fn steam_build(game: &Path) -> Option<String> {
    let steamapps = game.parent()?.parent()?;
    let text = fs::read_to_string(steamapps.join(format!("appmanifest_{APP_ID}.acf"))).ok()?;
    vdf_values(&text, "buildid").next()
}

/// Yields the values of every `"key" "value"` line in Valve's text format.
fn vdf_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |line| {
        let mut parts = line.trim().splitn(5, '"');
        let (_, name, _, value) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        (name == key).then(|| value.replace("\\\\", "\\"))
    })
}

fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = dirs::home_dir() {
        roots.extend(
            [
                ".local/share/Steam",
                ".steam/steam",
                ".var/app/com.valvesoftware.Steam/.local/share/Steam",
                "Library/Application Support/Steam",
            ]
            .map(|p| home.join(p)),
        );
    }
    if let Some(programs) = env::var_os("ProgramFiles(x86)") {
        roots.push(PathBuf::from(programs).join("Steam"));
    }
    roots
}

/// Lists valid installations across all Steam libraries. Libraries on
/// unplugged drives and stale entries are skipped.
pub fn detect() -> Vec<Install> {
    detect_in(&steam_roots())
}

fn detect_in(roots: &[PathBuf]) -> Vec<Install> {
    let mut found: Vec<Install> = Vec::new();
    for root in roots {
        let mut libraries = vec![root.clone()];
        if let Ok(text) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            libraries.extend(vdf_values(&text, "path").map(PathBuf::from));
        }
        for library in libraries {
            if let Ok(install) = Install::open(&library.join("steamapps/common/Geometry Dash"))
                && !found.iter().any(|f| f.path == install.path)
            {
                found.push(install);
            }
        }
    }
    found
}

/// Where the chosen folder is remembered.
pub fn config_file() -> Option<PathBuf> {
    let dir = env::var_os("TANGENT_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| Some(dirs::config_dir()?.join("tangent")))?;
    Some(dir.join("install-path.txt"))
}

pub fn load(file: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(file).ok()?;
    let path = text.trim_end_matches(['\r', '\n']);
    (!path.is_empty()).then(|| PathBuf::from(path))
}

pub fn save(file: &Path, path: &Path) -> io::Result<()> {
    let text = path
        .to_str()
        .ok_or_else(|| io::Error::other("the folder name isn't valid Unicode"))?;
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(file, text)
}

/// Starts the game next to the launcher, or in a neighbouring Cargo profile
/// folder when running from source.
pub fn start_game(install: &Path) -> Result<(), String> {
    let name = format!("tangent-game{}", env::consts::EXE_SUFFIX);
    let here = env::current_exe().map_err(|e| e.to_string())?;
    let dir = here.parent().unwrap_or(Path::new("."));
    let game = ["", "../release", "../debug"]
        .map(|p| dir.join(p).join(&name))
        .into_iter()
        .find(|p| p.is_file())
        .ok_or("tangent-game isn't built yet. Run: cargo build --release -p tangent-game")?;
    let mut child = std::process::Command::new(game)
        .arg(install)
        .spawn()
        .map_err(|e| format!("Couldn't start the game: {e}"))?;
    // Collect the process when it ends, so it doesn't linger.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_game(library: &Path) -> PathBuf {
        let game = library.join("steamapps/common/Geometry Dash");
        fs::create_dir_all(game.join("Resources")).unwrap();
        for f in [
            "GeometryDash.exe",
            "Resources/GJ_GameSheet.plist",
            "Resources/StereoMadness.mp3",
        ] {
            fs::write(game.join(f), "x").unwrap();
        }
        game.canonicalize().unwrap()
    }

    #[test]
    fn accepts_game_or_resources_folder() {
        let dir = tempfile::tempdir().unwrap();
        let game = fake_game(dir.path());
        assert_eq!(Install::open(&game).unwrap().path, game);
        assert_eq!(Install::open(&game.join("Resources")).unwrap().path, game);
    }

    #[test]
    fn rejects_wrong_missing_and_incomplete_folders() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Install::open(dir.path()).unwrap_err().contains("GeometryDash.exe"));
        assert!(Install::open(&dir.path().join("gone")).unwrap_err().contains("exist"));
        let game = fake_game(dir.path());
        fs::remove_file(game.join("Resources/StereoMadness.mp3")).unwrap();
        assert!(Install::open(&game).unwrap_err().contains("incomplete"));
    }

    #[test]
    fn detects_across_libraries_skipping_stale_and_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let (root, other) = (dir.path().join("steam"), dir.path().join("My Games"));
        fs::create_dir_all(root.join("steamapps")).unwrap();
        let game = fake_game(&other);
        fs::write(
            other.join("steamapps/appmanifest_322170.acf"),
            "\t\"buildid\"\t\t\"123\"\n\t\"TargetBuildID\"\t\t\"9\"\n",
        )
        .unwrap();
        fs::write(
            root.join("steamapps/libraryfolders.vdf"),
            format!(
                "\"path\"\t\t\"/not/mounted\"\n\"path\"\t\t\"{0}\"\n\"path\"\t\t\"{0}\"\n",
                other.to_str().unwrap().replace('\\', "\\\\")
            ),
        )
        .unwrap();
        let found = detect_in(&[root]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, game);
        assert_eq!(found[0].steam_build.as_deref(), Some("123"));
    }

    #[test]
    fn remembers_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("new/install-path.txt");
        assert_eq!(load(&file), None);
        save(&file, Path::new("/games/Geometry Dash")).unwrap();
        assert_eq!(load(&file), Some("/games/Geometry Dash".into()));
    }
}
