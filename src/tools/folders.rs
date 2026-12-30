//! Finding a folder or a file by its name on every drive of this PC, and opening it.
//! Nothing is kept in memory: the few folders people name are near the top, and those are read in an instant.

use std::{
    fs::DirEntry,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;
#[cfg(windows)]
use windows::{
    core::GUID,
    Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos,
            SHGetKnownFolderPath, KF_FLAG_DEFAULT,
        },
    },
};

use super::{apps, launch, refused};
use crate::{pick, text::words};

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
            "windows"
                | "windowsapps"
                | "program files"
                | "program files (x86)"
                | "programdata"
                | "appdata"
                | "config.msi"
                | "node_modules"
                | "site-packages"
                | "__pycache__"
                | "venv"
                | "target"
                | "build"
        )
}

#[cfg(windows)]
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

/// The endings of the files called `kind`; none for "", which is a folder.
fn endings(kind: &str) -> Vec<&str> {
    const PAPERS: &[&str] = &["pdf", "docx", "doc", "odt", "rtf", "txt", "md", "xlsx", "xls", "csv", "ods", "pptx", "ppt", "odp", "epub"];
    const MEDIA: &[&str] =
        &["jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "mp4", "mkv", "avi", "mov", "webm", "mp3", "wav", "m4a", "flac"];
    match kind {
        "" => vec![],
        "file" => [PAPERS, MEDIA, &["zip", "rar", "7z", "psd", "xcf", "blend", "html"]].concat(),
        "word" | "doc" | "docx" => PAPERS[1..5].into(),
        "excel" | "xls" | "xlsx" => PAPERS[7..11].into(),
        "powerpoint" | "ppt" | "pptx" => PAPERS[11..14].into(),
        "foto" | "gambar" | "photo" | "picture" | "image" => MEDIA[..7].into(),
        "video" => MEDIA[7..12].into(),
        ending => vec![ending],
    }
}

/// What is looked for, and the best so far: its rank, then the owner's own before others, then the newest file or the
/// shortest path to a folder.
struct Search<'a> {
    name: &'a str,
    /// Of the files looked for; none for a folder.
    endings: &'a [&'a str],
    inside: &'a str,
    until: Instant,
    home: PathBuf,
}

type Match = (usize, bool, u64, PathBuf);

impl Search<'_> {
    fn judge(&self, name: &str, entry: &DirEntry, worst: usize) -> Option<Match> {
        // "CV" is short, but a word of its own in "CV Ilham.pdf".
        let is_word = |w: &str| !self.endings.is_empty() && w.eq_ignore_ascii_case(self.name);
        let rank = apps::rank(self.name, name).or_else(|| words(name).into_iter().any(is_word).then_some(CERTAIN));
        let (rank, path) = (rank.filter(|rank| *rank <= worst)?, entry.path());
        let within =
            |folder: &Path| folder.file_name().and_then(|n| apps::rank(self.inside, &n.to_string_lossy())).is_some_and(|r| r <= CERTAIN);
        let age = || entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(0, |age| age.as_secs());
        let last = if self.endings.is_empty() { path.as_os_str().len() as u64 } else { age() };
        (self.inside.is_empty() || path.ancestors().skip(1).any(within)).then(|| (rank, !path.starts_with(&self.home), last, path))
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
                        let (is_folder, name) = (entry.file_type().is_ok_and(|t| t.is_dir()), entry.file_name());
                        let name = name.to_string_lossy();
                        let wanted = match name.rsplit_once('.').filter(|_| !is_folder) {
                            Some((stem, ending)) => self.endings.iter().any(|e| e.eq_ignore_ascii_case(ending)).then_some(stem),
                            None => (is_folder && self.endings.is_empty()).then_some(&*name),
                        };
                        let fits = wanted.and_then(|name| self.judge(name, &entry, worst));
                        found = [found, fits].into_iter().flatten().min();
                        if is_folder {
                            if later.is_some() && is_machinery(&name) { &mut machinery } else { &mut next }.push(entry.path());
                        }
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

/// The folder meant by `name`, or the file with one of these `endings`, and whether that is certain, up to `levels` down.
/// `deep`: also anywhere inside what belongs to Windows and the programs.
fn find(name: &str, endings: &[&str], inside: &str, roots: Vec<PathBuf>, levels: usize, deep: bool) -> Option<(PathBuf, bool)> {
    let home = std::env::var_os("USERPROFILE").unwrap_or_default().into();
    let search = Search { name, endings, inside, until: Instant::now() + PATIENCE, home };
    let mut later = Vec::new();
    let mut found = search.walk(roots, levels, usize::MAX, Some(&mut later));
    if endings.is_empty() && found.as_ref().is_none_or(|f| f.0 > 1) {
        // "System32" itself, straight below C:\Windows, before something that only contains the word.
        let top = later.iter().filter(|p| p.components().count() <= 3).cloned().collect();
        found = search.walk(top, 1, 1, None).or(found);
    }
    let found = found.or_else(|| if deep { search.walk(later, usize::MAX, CERTAIN, None) } else { None });
    found.map(|(rank, _, _, path)| (path, rank <= CERTAIN))
}

/// A folder with exactly this name, for a request that did not say it was one.
pub fn named(name: &str) -> Option<PathBuf> {
    let (path, _) = find(name, &[], "", drives(), 4, false)?;
    let found = path.file_name()?.to_string_lossy().into_owned();
    apps::rank(name, &found).is_some_and(|rank| rank <= 1).then_some(path)
}

/// Shown in Explorer. The "\" at the end keeps Windows from running a program of the same name beside it.
pub fn address(folder: &Path) -> String {
    format!(r"{}\", folder.display().to_string().trim_end_matches('\\'))
}

/// The folder, or the file of this `kind`, called `name` in `drive` or below the folder `inside`, each of them "" when it was not said.
pub fn open(args: &Value, confirm: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    let arg = |key: &str| args[key].as_str().unwrap_or_default().trim();
    let (name, inside, drive) = (arg("name"), arg("inside"), arg("drive").to_uppercase());
    let endings = &endings(arg("kind"))[..];
    let (thing, is_file) = if endings.is_empty() { ("folder", false) } else { ("file", true) };
    let root = PathBuf::from(format!(r"{drive}:\"));
    if !drive.is_empty() && !root.is_dir() {
        return Err(pick!("There is no drive {drive} on this PC, sir.", "Drive {drive} tidak ada di komputer ini, Tuan."));
    }
    if name.is_empty() {
        return launch::open(&address(&root)).map(|_| format!("Opened drive {drive}."));
    }
    let roots = || if drive.is_empty() { drives() } else { vec![root.clone()] };
    let anywhere = drive.is_empty() && inside.is_empty();
    // Most files that are asked for are the owner's own, and those folders are read much sooner than whole drives.
    let owned = || match std::env::var_os("USERPROFILE").filter(|_| is_file && anywhere) {
        Some(home) => find(name, endings, "", vec![home.into()], usize::MAX, false).filter(|(_, sure)| *sure),
        None => own(&name.to_lowercase()).filter(|_| anywhere).map(|path| (path, true)),
    };
    // Straight below the folder it is said to be in, which is much quicker than everywhere.
    let below = || {
        let parent = own(&inside.to_lowercase()).or_else(|| find(inside, &[], "", roots(), usize::MAX, false).map(|(path, _)| path))?;
        find(name, endings, "", vec![parent], usize::MAX, !is_file)
    };
    let below = || Some(inside).filter(|i| !i.is_empty()).and_then(|_| below());
    // "Foto di Bali" may be one name.
    let whole = || find(&format!("{name} di {inside}"), endings, "", roots(), usize::MAX, false).filter(|_| !inside.is_empty());
    let Some((path, sure)) = owned().or_else(below).or_else(|| find(name, endings, inside, roots(), usize::MAX, !is_file)).or_else(whole)
    else {
        return Err(pick!(
            "I did not find a {thing} called {name}, sir. Try naming its drive or the folder it is in.",
            "Saya tidak menemukan {thing} {name}, Tuan. Coba sebutkan drive atau folder induknya."
        ));
    };
    let found = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
    let target = if is_file { path.display().to_string() } else { address(&path) };
    let ask = !sure || is_file && launch::needs_confirmation(&target);
    if ask && !confirm(&pick!("Should I open the {thing} {found}?", "Boleh saya buka {thing} {found}?")) {
        return Err(refused());
    }
    launch::open(&target).map(|_| format!("Opened the {thing} {found}."))
}

#[cfg(not(windows))]
fn own(name: &str) -> Option<PathBuf> {
    let folder = match name.trim_start_matches("my ").trim_end_matches(" saya") {
        "download" | "downloads" | "unduhan" => "Downloads",
        "document" | "documents" | "dokumen" => "Documents",
        "picture" | "pictures" | "photos" | "gambar" | "foto" => "Pictures",
        "music" | "musik" => "Music",
        "video" | "videos" => {
            if cfg!(target_os = "macos") {
                "Movies"
            } else {
                "Videos"
            }
        }
        "desktop" => "Desktop",
        _ => return None,
    };
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(folder))
}

#[cfg(windows)]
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
            find(name, &[], inside, vec![root.clone()], usize::MAX, true)
                .map(|(p, sure)| (address(p.strip_prefix(&root).unwrap()).replace('\\', "/"), sure))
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

    #[test]
    fn files_are_found_by_name_kind_and_age() {
        let root = std::env::temp_dir().join(format!("power-files-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Kuliah/Skripsi Bab 2")).unwrap();
        std::fs::create_dir_all(root.join("node_modules")).unwrap();
        for (age, path) in [
            "Kuliah/Skripsi_Bab 2.docx",
            "Kuliah/skripsi bab 2 revisi.pdf",
            "Laporan lama.xlsx",
            "Kuliah/Laporan baru.XLSX",
            "CV Budi.pdf",
            "laporan.exe",
            "node_modules/readme.md",
        ]
        .iter()
        .rev()
        .enumerate()
        {
            let file = std::fs::File::create(root.join(path)).unwrap();
            file.set_modified(std::time::SystemTime::now() - Duration::from_secs(100 * (7 - age as u64))).unwrap();
        }
        let look = |name: &str, kind: &str| {
            find(name, &endings(kind), "", vec![root.clone()], usize::MAX, false)
                .map(|(p, sure)| (p.file_name().unwrap().to_string_lossy().into_owned(), sure))
        };
        for (name, kind, file, sure) in [
            ("skripsi bab 2", "file", "Skripsi_Bab 2.docx", true),
            ("skripsi bab 2", "pdf", "skripsi bab 2 revisi.pdf", true),
            ("laporan", "file", "Laporan lama.xlsx", true),
            ("laporan baru", "excel", "Laporan baru.XLSX", true),
            ("cv", "file", "CV Budi.pdf", true),
            ("sekripsi bab 2", "word", "Skripsi_Bab 2.docx", false),
        ] {
            assert_eq!(look(name, kind), Some((file.into(), sure)), "{kind} {name}");
        }
        assert_eq!((look("readme", "file"), look("laporan", "pdf")), (None, None));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// `cargo test how_long -- --ignored --nocapture`, on the drives of this PC.
    #[test]
    #[ignore = "reads every drive"]
    fn how_long_a_search_takes() {
        for name in std::env::var("FOLDERS").unwrap_or("Projects,no such folder at all".into()).split(',') {
            let begun = Instant::now();
            let near = find(name, &[], "", drives(), 4, false);
            let shallow = begun.elapsed();
            let found = near.or_else(|| find(name, &[], "", drives(), usize::MAX, true));
            println!("{name}: {found:?}, top {} ms, in all {} ms", shallow.as_millis(), begun.elapsed().as_millis());
        }
    }
}
