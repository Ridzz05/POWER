//! The PC itself: how loud it is, and how bright its screen.

use std::{
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

#[cfg(windows)]
use windows::core::Interface;
#[cfg(windows)]
use windows::Win32::{
    Media::Audio::{
        eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    },
    System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED},
};

#[cfg(windows)]
use std::ptr::null;

use crate::{lang, log, pick, screen};

#[cfg(windows)]
fn devices() -> windows::core::Result<IMMDeviceEnumerator> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

#[cfg(windows)]
fn speaker() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe { devices()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) }
}

#[cfg(windows)]
/// The volumes in Windows' mixer that belong to the app called `name`, on every speaker: it may play on another than the default.
fn sounds_of(name: &str) -> windows::core::Result<Vec<ISimpleAudioVolume>> {
    let (mut programs, mut sounds) = (Vec::new(), Vec::new());
    unsafe {
        let speakers = devices()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for speaker in 0..speakers.GetCount()? {
            let sessions = speakers.Item(speaker)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
            for session in 0..sessions.GetCount()? {
                let session: IAudioSessionControl2 = sessions.GetSession(session)?.cast()?;
                programs.push(screen::program_of(session.GetProcessId().unwrap_or(0)));
                sounds.push(session.cast()?);
            }
        }
    }
    let its = screen::runs_as(name, &programs);
    Ok(sounds.into_iter().zip(its).filter(|(_, its)| *its).map(|(sound, _)| sound).collect())
}

#[cfg(windows)]
pub fn has_sound(app: &str) -> bool {
    sounds_of(app).is_ok_and(|sounds| !sounds.is_empty())
}

#[cfg(windows)]
/// One app louder or quieter and the rest left alone: to `percent`, or by `step`. As with the speaker, that also unmutes it.
pub fn set_app_volume(app: &str, percent: Option<u32>, step: i32) -> Result<String, String> {
    each_sound(app, |sound| unsafe {
        let now = || Ok::<_, windows::core::Error>((sound.GetMasterVolume()? * 100.0).round() as i32 + step);
        let to = percent.map_or_else(now, |percent| Ok(percent as i32))?.clamp(0, 100);
        sound.SetMasterVolume(to as f32 / 100.0, null())?;
        sound.SetMute(to == 0, null())
    })
}

#[cfg(windows)]
pub fn mute_app(app: &str, mute: bool) -> Result<String, String> {
    each_sound(app, |sound| unsafe { sound.SetMute(mute, null()) })
}

#[cfg(windows)]
fn each_sound(app: &str, change: impl Fn(&ISimpleAudioVolume) -> windows::core::Result<()>) -> Result<String, String> {
    let sounds = sounds_of(app).map_err(unchanged)?;
    if sounds.is_empty() {
        return Err(pick!(
            "{app} has not played any sound yet, sir, so it has no volume to change.",
            "{app} belum mengeluarkan suara, Tuan, jadi volumenya belum bisa diatur."
        ));
    }
    sounds.iter().try_for_each(change).map_err(unchanged)?;
    Ok(format!("Changed the volume of {app}."))
}

#[cfg(windows)]
/// The volume of the default speaker, in percent as Windows shows it. A muted speaker is heard again.
pub fn set_volume(percent: u32) -> Result<String, String> {
    let set = || unsafe {
        let speaker = speaker()?;
        speaker.SetMasterVolumeLevelScalar(percent.min(100) as f32 / 100.0, null())?;
        speaker.SetMute(percent == 0, null())
    };
    set().map_err(unchanged)?;
    Ok(format!("The volume is {} %.", percent.min(100)))
}

fn loudness() -> String {
    match (volume(), lang::indonesian()) {
        (Err(why), _) => why,
        (Ok((percent, true)), true) => format!("Suaranya sedang dimatikan, Tuan. Volumenya {percent}%."),
        (Ok((percent, false)), true) => format!("Volumenya {percent}%, Tuan."),
        (Ok((percent, true)), false) => format!("The sound is muted, sir. The volume is {percent}%."),
        (Ok((percent, false)), false) => format!("The volume is {percent}%, sir."),
    }
}

#[cfg(windows)]
/// The volume in percent, and whether the speaker is muted.
fn volume() -> Result<(u32, bool), String> {
    let read = || unsafe {
        let speaker = speaker()?;
        Ok(((speaker.GetMasterVolumeLevelScalar()? * 100.0).round() as u32, speaker.GetMute()?.as_bool()))
    };
    read().map_err(|e: windows::core::Error| {
        format!("{}: {}", lang::pick("I cannot read the volume", "volumenya tidak terbaca"), e.message())
    })
}

/// So many percent louder, or quieter below zero.
pub fn step_volume(step: i32) -> Result<String, String> {
    set_volume((volume()?.0 as i32 + step).clamp(0, 100) as u32)
}

#[cfg(windows)]
pub fn set_mute(mute: bool) -> Result<String, String> {
    unsafe { speaker().and_then(|speaker| speaker.SetMute(mute, null())) }.map_err(unchanged)?;
    Ok(if mute { "Muted." } else { "The sound is on." }.into())
}

#[cfg(windows)]
fn unchanged(why: windows::core::Error) -> String {
    format!("{}: {}", lang::pick("the volume was not changed", "volumenya tidak berubah"), why.message())
}

/// The built-in screen's brightness, in percent, or a step from what it is now. Only a laptop's own screen can be set this way;
/// a separate monitor has buttons of its own.
pub fn set_brightness(percent: Option<u32>, step: i32) -> Result<String, String> {
    let level = match percent {
        Some(percent) => percent.min(100).to_string(),
        None => format!("[Math]::Min(100, [Math]::Max(5, ($now | Select-Object -First 1) + ({step})))"),
    };
    let script = format!(
        "$ErrorActionPreference = 'Stop'; \
         $now = (Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness).CurrentBrightness; \
         $to = {level}; \
         Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods | \
         Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{Timeout = [uint32]0; Brightness = [byte]$to}} | Out-Null; \
         \"now $to\""
    );
    let told = super::command::powershell(&script)?;
    match told.lines().find_map(|line| line.strip_prefix("now ")) {
        Some(now) => Ok(format!("The screen is at {now} %.")),
        None => Err(lang::pick(
            "this screen cannot be dimmed from Windows; use the buttons on the monitor",
            "Kecerahan layar ini tidak bisa diatur dari Windows, Tuan. Coba tombol di monitornya.",
        )
        .into()),
    }
}

#[cfg(windows)]
/// The lock screen, as the Windows key and L. Nothing is closed, and Power keeps listening.
pub fn lock() -> Result<String, String> {
    match unsafe { windows_sys::Win32::System::Shutdown::LockWorkStation() } {
        0 => Err(lang::pick("Windows did not lock the screen", "Windows tidak mengunci layarnya, Tuan.").into()),
        _ => Ok("Locked.".into()),
    }
}

/// Which wish to stop the music counts: a newer one, or calling it off, makes the older ones void.
static MUSIC: AtomicU32 = AtomicU32::new(0);

/// "Matikan musik 30 menit lagi", "stop the music in an hour": in how many minutes. Zero calls it off.
fn music_stop_wanted(request: &str) -> Option<f64> {
    let text = request.to_lowercase();
    // Only around a word: "1,5 jam" is one number.
    let words: Vec<&str> = text.split_whitespace().map(|w| w.trim_matches(['.', ',', '?', '!'])).filter(|w| !w.is_empty()).collect();
    let (minutes, rest) = super::answers::duration(&words)?;
    let (mut verb, mut music, mut off) = (false, false, false);
    for word in rest {
        match word {
            "matikan" | "hentikan" | "jeda" | "stop" | "pause" => verb = true,
            "musik" | "musiknya" | "lagu" | "lagunya" | "video" | "videonya" | "music" | "song" => music = true,
            "batalkan" | "cancel" => off = true,
            "power" | "tolong" | "please" | "the" | "in" | "after" | "dalam" | "setelah" | "lagi" | "nanti" | "timer" | "ya" => {}
            _ => return None,
        }
    }
    match minutes {
        None if off && music && text.contains("timer") => Some(0.0),
        Some(minutes) if !off && verb && music => Some(minutes),
        _ => None,
    }
}

/// Pause whatever plays once the time is up.
// shortcut: only as long as Power runs, keep it with the reminders when it has to outlive a restart.
fn stop_music_later(minutes: f64) -> String {
    let mine = MUSIC.fetch_add(1, Ordering::Relaxed) + 1;
    if minutes == 0.0 {
        return lang::pick("Very well, sir, the music plays on.", "Baik, Tuan, musiknya tidak jadi dihentikan.").into();
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs_f64(minutes * 60.0));
        if MUSIC.load(Ordering::Relaxed) == mine {
            match super::web::pause_all() {
                Ok(()) => log!("  (the music was paused, as asked)"),
                Err(e) => log!("  (the music was not paused: {e})"),
            }
        }
    });
    let (count, unit, satuan) = if minutes < 1.0 { ((minutes * 60.0).round(), "second", "detik") } else { (minutes, "minute", "menit") };
    let after = super::answers::written(count, lang::indonesian());
    match lang::indonesian() {
        true => format!("Baik, Tuan. Musiknya saya hentikan {after} {satuan} lagi."),
        false => format!("Very good, sir. I will stop the music in {after} {unit}{}.", if count == 1.0 { "" } else { "s" }),
    }
}

#[cfg(windows)]
/// The text that was copied last. What the app it came from marked as private, as password managers do, is not read.
fn copied() -> Result<String, String> {
    use windows_sys::Win32::System::{
        DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW},
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    };
    const CF_UNICODETEXT: u32 = 13;
    // Another program may be busy with it, for a moment.
    let opened = (0..5).any(|_| {
        let opened = unsafe { OpenClipboard(std::ptr::null_mut()) } != 0;
        if !opened {
            std::thread::sleep(Duration::from_millis(20));
        }
        opened
    });
    if !opened {
        return Err(lang::pick("Another program is using the clipboard, sir.", "Papan klipnya sedang dipakai program lain, Tuan.").into());
    }
    let found = unsafe {
        let private: Vec<u16> = "ExcludeClipboardContentFromMonitorProcessing\0".encode_utf16().collect();
        let private = IsClipboardFormatAvailable(RegisterClipboardFormatW(private.as_ptr())) != 0;
        let held = if private { std::ptr::null_mut() } else { GetClipboardData(CF_UNICODETEXT) };
        let text = if held.is_null() { null() } else { GlobalLock(held) as *const u16 };
        let found = (!text.is_null()).then(|| {
            let all = std::slice::from_raw_parts(text, GlobalSize(held) / 2);
            let end = all.iter().position(|c| *c == 0).unwrap_or(all.len());
            let found = String::from_utf16_lossy(&all[..end]);
            GlobalUnlock(held);
            found
        });
        CloseClipboard();
        if private {
            return Err(lang::pick(
                "That was copied as private, sir, so I will not read it out.",
                "Itu disalin sebagai rahasia, Tuan, jadi tidak saya bacakan.",
            )
            .into());
        }
        found
    };
    let none = || lang::pick("No text was copied, sir.", "Belum ada teks yang disalin, Tuan.").to_string();
    found.filter(|t| !t.trim().is_empty()).ok_or_else(none)
}

/// As much of a copied text as is pleasant to listen to, up to the end of a word.
fn aloud(text: &str) -> String {
    const LONGEST: usize = 1000;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(LONGEST) {
        None => text,
        Some((end, _)) => {
            let end = text[..end].rfind(' ').unwrap_or(end);
            format!("{}. {}", &text[..end], lang::pick("The rest is longer, sir.", "Selebihnya masih panjang, Tuan."))
        }
    }
}

// The questions, without the words that `asked` leaves out.
#[rustfmt::skip]
const BATTERY: &[&str] = &[
    "berapa baterai", "berapa persen baterai", "baterai berapa", "baterai berapa persen", "berapa sisa baterai", "sisa baterai",
    "sisa baterai berapa", "baterainya berapa", "baterainya berapa persen", "baterai tinggal berapa",
    "baterai tinggal berapa persen", "cek baterai", "what is battery level", "battery level", "how much battery is left",
    "how much battery do i have", "how much battery do i have left", "what is battery percentage", "check battery",
];
const VOLUME: &[&str] = &[
    "berapa volume", "berapa volumenya", "berapa volume suara", "volume berapa", "volumenya berapa", "volume berapa persen",
    "volumenya berapa persen", "cek volume", "what is volume", "what is volume level", "what volume is it", "how loud is it",
    "how loud is", "check volume",
];
#[rustfmt::skip]
const SPACE: &[&str] = &[
    "berapa sisa penyimpanan", "sisa penyimpanan", "sisa penyimpanan berapa", "sisa memori penyimpanan", "berapa sisa ruang disk",
    "berapa sisa hardisk", "sisa hardisk berapa", "berapa sisa ssd", "cek penyimpanan", "how much space is left",
    "how much disk space is left", "how much storage is left", "how much storage do i have left", "how much disk space do i have",
    "how much free space do i have", "disk space", "check storage",
];
#[rustfmt::skip]
const MEMORY: &[&str] = &[
    "apa yang memakai memori", "apa yang paling banyak memakai memori", "aplikasi yang paling banyak memakai memori",
    "aplikasi apa yang paling banyak memakai memori", "aplikasi apa yang paling banyak pakai memori",
    "aplikasi apa yang paling banyak makan memori", "aplikasi apa yang paling boros memori", "what is using memori",
    "what is using most memori", "what is using up memori", "what uses most memori", "which app uses most memori",
    "which app is using most memori", "which apps use most memori", "which apps are using most memori",
    "which program uses most memori", "which program is using most memori", "which programs use most memori",
    "which programs are using most memori",
];
const COPIED: &[&str] = &[
    "bacakan clipboard", "bacakan isi clipboard", "baca clipboard", "baca isi clipboard", "bacakan papan klip", "bacakan yang salin",
    "bacakan yang tadi salin", "bacakan teks yang salin", "apa isi clipboard", "read clipboard", "read clipboard aloud",
    "read what i copied", "read out clipboard", "what is in clipboard",
];
#[rustfmt::skip]
const OPEN: &[&str] = &[
    "apa saja yang terbuka", "aplikasi apa saja yang terbuka", "jendela apa saja yang terbuka", "aplikasi apa yang terbuka",
    "aplikasi apa yang sedang terbuka", "aplikasi apa saja yang sedang terbuka", "jendela apa yang terbuka", "what is open",
    "what apps are open", "what windows are open", "which windows are open", "which apps are open",
];

/// A question about the PC that has one exact answer: its battery, its free space, or what is open. Whole requests only.
pub fn asked(request: &str) -> Option<String> {
    if let Some(minutes) = music_stop_wanted(request) {
        return Some(stop_music_later(minutes));
    }
    let text = request.to_lowercase().replace(['.', '?', '!', ','], " ").replace("what's", "what is");
    let idle = [
        "power", "tolong", "coba", "sekarang", "now", "please", "my", "the", "saya", "ini", "itu", "currently", "right", "sih", "ya",
        "laptop", "laptopku", "pc", "komputer", "on", "di",
    ];
    let words = text.split_whitespace().filter(|w| !idle.contains(w));
    let words: Vec<&str> = words.map(|w| if matches!(w, "ram" | "memory") { "memori" } else { w }).collect();
    let said = words.join(" ");
    let asks = |questions: &[&str]| questions.contains(&said.as_str());
    Some(if asks(BATTERY) {
        battery()
    } else if asks(VOLUME) {
        loudness()
    } else if asks(SPACE) {
        space()
    } else if asks(MEMORY) {
        hungriest()
    } else if asks(COPIED) {
        copied().map_or_else(|why| why, |text| aloud(&text))
    } else if asks(OPEN) {
        open_windows()
    } else {
        return None;
    })
}

fn battery() -> String {
    match (crate::reminders::battery(), lang::indonesian()) {
        (Some((percent, true)), true) => format!("Baterainya {percent}% dan sedang diisi, Tuan."),
        (Some((percent, false)), true) => format!("Baterainya {percent}% dan tidak sedang diisi, Tuan."),
        (Some((percent, true)), false) => format!("The battery is at {percent}%, sir, and plugged in."),
        (Some((percent, false)), false) => format!("The battery is at {percent}%, sir, and not plugged in."),
        (None, _) => lang::pick("This PC has no battery, sir.", "PC ini tidak memakai baterai, Tuan.").into(),
    }
}

fn space() -> String {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else {
        return lang::pick("I cannot read the drives, sir.", "Drive-nya tidak bisa saya baca, Tuan.").into();
    };
    let id = lang::indonesian();
    let each = disks.iter().filter(|d| !d.is_removable()).map(|disk| {
        let gb = |bytes: u64| super::answers::written((bytes as f64 / 1024f64.powi(3)).round(), id);
        let (name, free, all) =
            (disk.mount_point().display().to_string().replace([':', '\\'], ""), gb(disk.available_space()), gb(disk.total_space()));
        pick!("drive {name} has {free} of {all} GB free", "drive {name} sisa {free} dari {all} GB")
    });
    let each = each.collect::<Vec<_>>().join(", ");
    if each.is_empty() {
        return lang::pick("I cannot read the drives, sir.", "Drive-nya tidak bisa saya baca, Tuan.").into();
    }
    format!("{}{}{}", each[..1].to_uppercase(), &each[1..], lang::pick(", sir.", ", Tuan."))
}

/// The three programs that hold the most memory, each with all its processes together.
fn hungriest() -> String {
    let mut programs = std::collections::HashMap::<String, u64>::new();
    if let Ok(mut system) = sysinfo::System::new() {
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        for process in system.processes().values() {
            let name = std::path::Path::new(process.name()).file_stem().unwrap_or_default().to_string_lossy().into_owned();
            *programs.entry(name).or_default() += process.memory();
        }
    }
    let mut programs: Vec<_> = programs.into_iter().collect();
    programs.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
    let id = lang::indonesian();
    let each = programs.iter().take(3).map(|(name, bytes)| {
        let gb = (*bytes as f64 / 1024f64.powi(3) * 10.0).round() / 10.0;
        format!("{name} {} GB", super::answers::written(gb, id))
    });
    match each.collect::<Vec<_>>().join(", ") {
        none if none.is_empty() => lang::pick("I cannot read the programs, sir.", "Programnya tidak bisa saya baca, Tuan.").into(),
        each if id => format!("Yang paling banyak memakai memori: {each}, Tuan."),
        each => format!("Using the most memory: {each}, sir."),
    }
}

fn open_windows() -> String {
    let mut names: Vec<String> = Vec::new();
    for title in crate::screen::open_titles() {
        let name = crate::screen::app_of(&title);
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    match (names.is_empty(), lang::indonesian()) {
        (true, _) => lang::pick("Nothing is open, sir.", "Tidak ada yang terbuka, Tuan.").into(),
        (_, true) => format!("Yang terbuka: {}.", names.join(", ")),
        (_, false) => format!("Open now: {}.", names.join(", ")),
    }
}

#[cfg(not(windows))]
pub fn has_sound(app: &str) -> bool {
    let _ = app;
    false
}

#[cfg(not(windows))]
pub fn set_app_volume(app: &str, percent: Option<u32>, step: i32) -> Result<String, String> {
    let _ = (app, percent, step);
    Err(crate::system::unavailable())
}

#[cfg(not(windows))]
pub fn mute_app(app: &str, mute: bool) -> Result<String, String> {
    let _ = (app, mute);
    Err(crate::system::unavailable())
}

#[cfg(not(windows))]
pub fn set_volume(percent: u32) -> Result<String, String> {
    let _ = percent;
    Err(crate::system::unavailable())
}

#[cfg(not(windows))]
fn volume() -> Result<(u32, bool), String> {
    Err(crate::system::unavailable())
}

#[cfg(not(windows))]
pub fn set_mute(mute: bool) -> Result<String, String> {
    let _ = mute;
    Err(crate::system::unavailable())
}

#[cfg(not(windows))]
pub fn lock() -> Result<String, String> {
    Err(crate::system::unavailable())
}

#[cfg(not(windows))]
fn copied() -> Result<String, String> {
    Err(crate::system::unavailable())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_copied_text_is_cut_at_a_word() {
        assert_eq!(aloud("satu\r\n  dua"), "satu dua");
        let cut = aloud(&"kata é ".repeat(300));
        assert!(cut.chars().count() < 1050 && (cut.contains("kata. ") || cut.contains("é. ")), "{cut}");
    }

    #[test]
    fn the_music_stops_later_only_when_a_time_is_said() {
        for (said, minutes) in [
            ("Matikan musiknya 30 menit lagi", 30.0),
            ("Stop the music in half an hour.", 30.0),
            ("Hentikan lagu setelah 2 jam", 120.0),
            ("Matikan musik satu setengah jam lagi", 90.0),
            ("Matikan musik 1,5 jam lagi, Power.", 90.0),
            ("Matikan musik 45 detik lagi", 0.75),
            ("Batalkan timer musik", 0.0),
        ] {
            assert_eq!(music_stop_wanted(said), Some(minutes), "{said}");
        }
        for said in [
            "Matikan musiknya",
            "Matikan musik jam 10",
            "Matikan lampu 10 menit lagi",
            "Ingatkan saya matikan musik 10 menit lagi",
            "Batalkan pengingat",
        ] {
            assert_eq!(music_stop_wanted(said), None, "{said}");
        }
    }

    #[test]
    fn only_whole_questions_about_the_pc_are_answered() {
        for said in [
            "Baterai laptop tinggal berapa persen?",
            "How much battery is left?",
            "Berapa sisa penyimpanan laptop saya?",
            "What windows are open?",
            "Volume sekarang berapa?",
            "What's the volume?",
            "Aplikasi apa yang paling banyak memakai RAM?",
            "What's using the most memory?",
            "How loud is the PC?",
            "Which programs use the most memory?",
        ] {
            assert!(asked(said).is_some_and(|answer| answer.len() > 10), "{said}");
        }
        for said in
            ["Berapa volume kubus?", "Baterai HP yang bagus apa?", "Berapa harga baterai laptop?", "Toko apa saja yang terbuka hari ini?"]
        {
            assert_eq!(asked(said), None, "{said}");
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "changes the volume for a moment"]
    fn the_volume_is_what_was_asked() {
        let now = || unsafe { speaker().unwrap().GetMasterVolumeLevelScalar().unwrap() };
        let (before, muted) = (now(), unsafe { speaker().unwrap().GetMute().unwrap().as_bool() });
        set_volume(37).unwrap();
        let after = now();
        step_volume(-7).unwrap();
        assert_eq!(volume().unwrap(), (30, false));
        let silent = || unsafe { speaker().unwrap().GetMute().unwrap().as_bool() };
        for mute in [true, true, false, false] {
            set_mute(mute).unwrap();
            assert_eq!(silent(), mute);
        }
        unsafe {
            speaker().unwrap().SetMasterVolumeLevelScalar(before, null()).unwrap();
            speaker().unwrap().SetMute(muted, null()).unwrap();
        }
        assert!((after - 0.37).abs() < 0.01, "{after}");
        assert!((now() - before).abs() < 0.01);
    }

    /// A player of silence, started and ended here: nobody else's volume is touched.
    #[cfg(windows)]
    #[test]
    #[ignore = "opens the speaker for a moment"]
    fn one_app_is_made_quieter_alone() {
        let file = std::env::temp_dir().join("power-silence.wav");
        let mut wav = b"RIFF\xa4\x3e\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x80\x3e\0\0".to_vec();
        wav.resize(44 + 16_000, 0);
        std::fs::write(&file, wav).unwrap();
        let script = format!("(New-Object Media.SoundPlayer '{}').PlayLooping(); Start-Sleep 20", file.display());
        let mut player = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &script]).spawn().unwrap();
        let started = std::time::Instant::now();
        while !has_sound("powershell") && started.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(200));
        }
        let now = || unsafe {
            let sounds = sounds_of("powershell").unwrap();
            let sound = sounds.last().expect("the player is not in the mixer");
            ((sound.GetMasterVolume().unwrap() * 100.0).round() as i32, sound.GetMute().unwrap().as_bool())
        };
        let (speaker, first) = (volume().unwrap(), now());
        let mut seen = Vec::new();
        for change in [
            || set_app_volume("powershell", Some(40), 0),
            || set_app_volume("powershell", None, -15),
            || mute_app("powershell", true),
            || set_app_volume("powershell", None, 10),
        ] {
            change().unwrap();
            seen.push(now());
        }
        set_app_volume("powershell", Some(first.0 as u32), 0).unwrap();
        player.kill().unwrap();
        player.wait().unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(seen, [(40, false), (25, false), (25, true), (35, false)]);
        assert_eq!(volume().unwrap(), speaker, "the speaker itself was changed");
        assert!(set_app_volume("no such application", Some(10), 0).is_err());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "changes the brightness for a moment"]
    fn the_screen_is_as_bright_as_asked() {
        let level = |told: String| told.split(' ').rev().nth(1).unwrap().parse::<i32>().unwrap();
        let before = level(set_brightness(None, 0).unwrap());
        let set = level(set_brightness(Some(40), 0).unwrap());
        let brighter = level(set_brightness(None, 20).unwrap());
        set_brightness(Some(before as u32), 0).unwrap();
        assert_eq!((set, brighter, level(set_brightness(None, 0).unwrap())), (40, 60, before));
    }
}
