//! Finding a folder by its name on every drive of this PC, and showing it in Explorer.
//! Nothing is kept in memory: the few folders people name are near the top, and those are read in an instant.

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;
use windows::{
    core::GUID,
    Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos, SHGetKnownFolderPath,
            KF_FLAG_DEFAULT,
        },
    },
};

use super::{apps, launch, refused};
use crate::lang;

/// Reading every folder of a PC takes 9 s, and most of a minute the first time after a start. Nobody waits that long.
const PATIENCE: Duration = Duration::from_secs(6);
/// The worst rank that is the folder meant, rather than one that sounds alike.
const CERTAIN: usize = 3;

/// The programs' own folders are full of others: found like any, but looked into last.
fn is_machinery(name: &str) -> bool {
    let name = name.to_lowercase();
    name.starts_with(['.', '$'])
        || matches!(
            name.as_str(),
            "windows" | "windowsapps" | "program files" | "program files (x86)" | "programdata" | "appdata" | "config.msi" | "node_modules"
                | "site-packages" | "__pycache__" | "venv" | "target" | "build"
        )
}

/// The owner's own folder, wherever OneDrive keeps it, in either language.
fn own(name: &str) -> Option<PathBuf> {
    let id: &GUID = match name.trim_start_matches("my ").trim_end_matches(" saya") {
        "download" | "downloads" | "unduhan" => &FOLDERID_Downloads,
        "document" | "documents" | "dokumen" => &FOLDERID_Documents,
        "picture" | "pictures" | "photos" | "gambar" | "foto" => &FOLDERID_Pictures,
        "music" | "musik" => &FOLDERID_Music,
        "video" | "videos" => &FOLDERID_Videos,
        "desktop" => &FOLDERID_Desktop,
        _ => return None,
    };
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let copy = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as *const _));
        copy.map(PathBuf::from)
    }
}

fn drives() -> Vec<PathBuf> {
    let disks = sysinfo::Disks::new_with_refreshed_list().ok();
    disks.iter().flat_map(|all| all.iter()).filter(|d| !d.is_removable()).map(|d| d.mount_point().to_path_buf()).collect()
}

/// What is looked for, and the best so far: its rank, then the owner's own before others, then the shortest path.
struct Search<'a> {
    name: &'a str,
    inside: &'a str,
    until: Instant,
    home: PathBuf,
}

type Match = (usize, bool, usize, PathBuf);

impl Search<'_> {
    fn judge(&self, name: &str, path: &Path, worst: usize) -> Option<Match> {
        let rank = apps::rank(self.name, name).filter(|rank| *rank <= worst)?;
        let within = |folder: &Path| folder.file_name().and_then(|n| apps::rank(self.inside, &n.to_string_lossy())).is_some_and(|r| r <= CERTAIN);
        (self.inside.is_empty() || path.ancestors().skip(1).any(within)).then(|| (rank, !path.starts_with(&self.home), path.as_os_str().len(), path.into()))
    }

    /// Up to `levels` below `level`, one by one, until one holds the name itself. What is left for later goes into `later`.
    fn walk(&self, mut level: Vec<PathBuf>, levels: usize, worst: usize, mut later: Option<&mut Vec<PathBuf>>) -> Option<Match> {
        let mut best: Option<Match> = None;
        let threads = thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 8);
        for _ in 0..levels {
            if level.is_empty() || best.as_ref().is_some_and(|b| b.0 <= 1) || Instant::now() >= self.until {
                break;
            }
            let (at, all) = (AtomicUsize::new(0), Mutex::new((Vec::new(), Vec::new(), best.take())));
            let look = || {
                let (mut next, mut machinery, mut found): (Vec<PathBuf>, Vec<PathBuf>, Option<Match>) = Default::default();
                while let Some(folder) = level.get(at.fetch_add(1, Ordering::Relaxed)).filter(|_| Instant::now() < self.until) {
                    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                        // A link to a folder elsewhere is not a folder, or the walk could go round for ever.
                        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                            continue;
                        }
                        let (name, path) = (entry.file_name().to_string_lossy().into_owned(), entry.path());
                        found = [found, self.judge(&name, &path, worst)].into_iter().flatten().min();
                        if later.is_some() && is_machinery(&name) { &mut machinery } else { &mut next }.push(path);
                    }
                }
                let mut all = all.lock().unwrap();
                all.0.append(&mut next);
                all.1.append(&mut machinery);
                all.2 = [all.2.take(), found].into_iter().flatten().min();
            };
            thread::scope(|s| (0..threads.min(level.len())).for_each(|_| drop(s.spawn(look))));
            let (next, machinery, found) = all.into_inner().unwrap();
            (level, best) = (next, found);
            if let Some(later) = later.as_deref_mut() {
                later.extend(machinery);
            }
        }
        best
    }
}

/// The folder meant by `name`, and whether that is certain, up to `levels` down.
/// `deep`: also anywhere inside what belongs to Windows and the programs.
fn find(name: &str, inside: &str, roots: Vec<PathBuf>, levels: usize, deep: bool) -> Option<(PathBuf, bool)> {
    let home = std::env::var_os("USERPROFILE").unwrap_or_default().into();
    let search = Search { name, inside, until: Instant::now() + PATIENCE, home };
    let mut later = Vec::new();
    let mut found = search.walk(roots, levels, usize::MAX, Some(&mut later));
    if found.as_ref().is_none_or(|f| f.0 > 1) {
        // "System32" itself, straight below C:\Windows, before something that only contains the word.
        let top = later.iter().filter(|p| p.components().count() <= 3).cloned().collect();
        found = search.walk(top, 1, 1, None).or(found);
    }
    let found = found.or_else(|| if deep { search.walk(later, usize::MAX, CERTAIN, None) } else { None });
    found.map(|(rank, _, _, path)| (path, rank <= CERTAIN))
}

/// A folder with exactly this name, for a request that did not say it was one.
pub fn named(name: &str) -> Option<PathBuf> {
    let (path, _) = find(name, "", drives(), 4, false)?;
    let found = path.file_name()?.to_string_lossy().into_owned();
    apps::rank(name, &found).is_some_and(|rank| rank <= 1).then_some(path)
}

/// Shown in Explorer. The "\" at the end keeps Windows from running a program of the same name beside it.
pub fn address(folder: &Path) -> String {
    format!(r"{}\", folder.display().to_string().trim_end_matches('\\'))
}

/// `name` in `drive` or below the folder `inside`, each of them "" when it was not said.
pub fn open(args: &Value, confirm: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    let arg = |key: &str| args[key].as_str().unwrap_or_default().trim();
    let (name, inside, drive) = (arg("name"), arg("inside"), arg("drive").to_uppercase());
    let root = PathBuf::from(format!(r"{drive}:\"));
    if !drive.is_empty() && !root.is_dir() {
        return Err(if lang::indonesian() {
            format!("Drive {drive} tidak ada di komputer ini, Tuan.")
        } else {
            format!("There is no drive {drive} on this PC, sir.")
        });
    }
    if name.is_empty() {
        return launch::open(&address(&root)).map(|_| format!("Opened drive {drive}."));
    }
    let roots = || if drive.is_empty() { drives() } else { vec![root.clone()] };
    let owned = || own(&name.to_lowercase()).filter(|_| drive.is_empty() && inside.is_empty()).map(|path| (path, true));
    // Straight below the folder it is said to be in, which is much quicker than everywhere.
    let below = || {
        let parent = own(&inside.to_lowercase()).or_else(|| find(inside, "", roots(), usize::MAX, false).map(|(path, _)| path))?;
        find(name, "", vec![parent], usize::MAX, true)
    };
    let below = || Some(inside).filter(|i| !i.is_empty()).and_then(|_| below());
    // "Foto di Bali" may be one name.
    let whole = || find(&format!("{name} di {inside}"), "", roots(), usize::MAX, false).filter(|_| !inside.is_empty());
    let Some((path, sure)) = owned().or_else(below).or_else(|| find(name, inside, roots(), usize::MAX, true)).or_else(whole) else {
        return Err(if lang::indonesian() {
            format!("Saya tidak menemukan folder {name}, Tuan. Coba sebutkan drive atau folder induknya.")
        } else {
            format!("I did not find a folder called {name}, sir. Try naming its drive or the folder it is in.")
        });
    };
    let found = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
    if !sure && !confirm(&if lang::indonesian() { format!("Boleh saya buka folder {found}?") } else { format!("Should I open the folder {found}?") }) {
        return Err(refused());
    }
    launch::open(&address(&path)).map(|_| format!("Opened the folder {found}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_found_by_name_place_and_sound() {
        let root = std::env::temp_dir().join(format!("power-folders-{}", std::process::id()));
        for path in ["Kuliah/Semester 5/Tugas_Akhir", "Kerja/Laporan", "Kuliah/Laporan", "node_modules/deep/left-pad", "Forza Horizon 6"] {
            std::fs::create_dir_all(root.join(path)).unwrap();
        }
        let look = |name: &str, inside: &str| {
            find(name, inside, vec![root.clone()], usize::MAX, true).map(|(p, sure)| (address(p.strip_prefix(&root).unwrap()).replace('\\', "/"), sure))
        };
        for (name, inside, path, sure) in [
            ("tugas akhir", "", "Kuliah/Semester 5/Tugas_Akhir/", true),
            ("laporan", "kerja", "Kerja/Laporan/", true),
            ("laporan", "kuliah", "Kuliah/Laporan/", true),
            ("forza", "", "Forza Horizon 6/", true),
            ("node modules", "", "node_modules/", true),
            ("left pad", "", "node_modules/deep/left-pad/", true),
            ("kulia", "", "Kuliah/", true),
            ("tugas ahir", "", "Kuliah/Semester 5/Tugas_Akhir/", false),
        ] {
            assert_eq!(look(name, inside), Some((path.into(), sure)), "{name} in {inside}");
        }
        assert_eq!(look("tidak ada sama sekali", ""), None);
        assert_eq!(look("laporan", "semester"), None);
        std::fs::remove_dir_all(root).unwrap();
        assert!(own("unduhan").is_some_and(|p| p.is_dir()) && own("skripsi").is_none());
    }

    /// `cargo test how_long -- --ignored --nocapture`, on the drives of this PC.
    #[test]
    #[ignore = "reads every drive"]
    fn how_long_a_search_takes() {
        for name in std::env::var("FOLDERS").unwrap_or("Projects,no such folder at all".into()).split(',') {
            let begun = Instant::now();
            let near = find(name, "", drives(), 4, false);
            let shallow = begun.elapsed();
            let found = near.or_else(|| find(name, "", drives(), usize::MAX, true));
            println!("{name}: {found:?}, top {} ms, in all {} ms", shallow.as_millis(), begun.elapsed().as_millis());
        }
    }
}
