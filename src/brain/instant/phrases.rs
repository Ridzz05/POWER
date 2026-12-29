//! Commands known by the whole sentence.

use serde_json::json;

use super::Command;
use crate::lang;

/// A tool, the name and the value of its argument, and what is said for it.
type Row = (&'static str, &'static str, &'static str, &'static [&'static str]);

#[rustfmt::skip] // it would give every argument a line
const WHOLE: &[Row] = &[
    ("arrange", "how", "minimize", &[
        "minimize", "minimize it", "minimize the window", "minimize this window", "minimalkan", "minimalkan jendela",
        "minimalkan jendelanya", "minimalkan jendela ini", "kecilkan jendela", "kecilkan jendelanya", "sembunyikan jendela ini",
    ]),
    ("arrange", "how", "maximize", &[
        "maximize", "maximize it", "maximize the window", "maximize this window", "maksimalkan", "maksimalkan jendela",
        "maksimalkan jendelanya", "maksimalkan jendela ini", "besarkan jendela", "besarkan jendelanya",
    ]),
    ("arrange", "how", "left", &[
        "snap left", "snap the window left", "snap the window to the left", "put the window on the left",
        "geser jendela ke kiri", "taruh jendela di kiri", "jendela ke kiri", "pindahkan jendela ke kiri",
    ]),
    ("arrange", "how", "right", &[
        "snap right", "snap the window right", "snap the window to the right", "put the window on the right",
        "geser jendela ke kanan", "taruh jendela di kanan", "jendela ke kanan", "pindahkan jendela ke kanan",
    ]),
    ("screenshot", "", "", &[
        "take a screenshot", "screenshot", "take a picture of the screen", "ambil screenshot", "ambil tangkapan layar",
        "tangkap layar", "tangkapan layar", "screenshot layar", "foto layar",
    ]),
    ("lock", "", "", &[
        "lock the pc", "lock my pc", "lock the computer", "lock the laptop", "lock my laptop", "lock the screen",
        "lock my computer", "kunci laptop", "kunci laptopnya", "kunci laptop saya", "kunci pc", "kunci komputer", "kunci layar",
        "kunci layarnya",
    ]),
    ("arrange", "how", "restore", &["restore the window", "kembalikan ukuran jendela", "kembalikan ukuran jendelanya"]),
    ("arrange", "how", "desktop", &[
        "show the desktop", "show desktop", "tampilkan desktop", "ke desktop", "minimize all", "minimize everything",
        "minimalkan semua", "minimalkan semua jendela",
    ]),
    ("open_settings", "", "", &[
        "open settings", "open your settings", "open power settings", "buka pengaturan", "buka pengaturanmu",
        "buka pengaturannya", "buka pengaturan power", "buka setelan", "buka setelanmu", "buka setting", "buka settings",
    ]),
    ("scroll", "direction", "down", &[
        "scroll down", "scroll it down", "scroll the page down", "page down", "gulir ke bawah", "scroll ke bawah",
        "geser ke bawah", "gulir turun", "gulir bawah", "geser turun", "scroll bawah", "scroll turun", "ke bawah",
        "turun ke bawah",
    ]),
    ("scroll", "direction", "up", &[
        "scroll up", "scroll it up", "scroll the page up", "page up", "gulir ke atas", "scroll ke atas", "geser ke atas",
        "gulir naik", "gulir atas", "geser naik", "scroll atas", "scroll naik", "ke atas", "naik ke atas",
    ]),
    ("scroll", "direction", "top", &[
        "scroll to the top", "go to the top", "gulir ke paling atas", "scroll ke paling atas", "ke paling atas",
    ]),
    ("scroll", "direction", "bottom", &[
        "scroll to the bottom", "go to the bottom", "gulir ke paling bawah", "scroll ke paling bawah", "ke paling bawah",
    ]),
    ("close_app", "app", "chrome", &[
        "close chrome", "close google chrome", "exit chrome", "exit google chrome", "quit chrome", "quit google chrome",
        "close the chrome", "tutup chrome", "tutup google chrome", "keluar dari chrome", "keluar dari google chrome",
    ]),
    ("close_app", "app", "calculator", &["close calculator", "close the calculator", "tutup kalkulator"]),
    ("close_app", "app", "notepad", &["close notepad", "close the notepad", "tutup notepad"]),
    ("press_key", "key", "back", &[
        "go back", "kembali", "balik", "mundur", "halaman sebelumnya", "kembali ke halaman sebelumnya",
    ]),
    ("press_key", "key", "close_tab", &[
        "close the tab", "close tab", "close this tab", "tutup tab", "tutup tab ini", "tutup tab itu", "tutup tabnya",
    ]),
    ("press_key", "key", "new_tab", &["new tab", "open a new tab", "tab baru", "buka tab baru"]),
    ("press_key", "key", "next_tab", &["next tab", "tab berikutnya", "tab selanjutnya", "pindah tab", "ganti tab"]),
    ("press_key", "key", "previous_tab", &["previous tab", "tab sebelumnya"]),
    ("press_key", "key", "reopen_tab", &[
        "reopen the tab", "reopen the closed tab", "reopen the last tab", "bring back the tab", "buka lagi tab tadi",
        "buka lagi tab yang tadi", "buka lagi tab yang ditutup", "buka lagi tab yang tadi ditutup",
        "buka kembali tab yang ditutup", "buka kembali tab yang tadi ditutup", "kembalikan tab tadi",
        "kembalikan tab yang tadi ditutup",
    ]),
    ("press_key", "key", "zoom_in", &[
        "zoom in", "zoom in the page", "perbesar tampilan", "perbesar tampilannya", "perbesar halaman", "perbesar halamannya",
    ]),
    ("press_key", "key", "zoom_out", &[
        "zoom out", "zoom out the page", "perkecil tampilan", "perkecil tampilannya", "perkecil halaman", "perkecil halamannya",
    ]),
    ("press_key", "key", "zoom_reset", &[
        "reset zoom", "reset the zoom", "zoom normal", "kembalikan zoom", "kembalikan ukuran halaman",
    ]),
    ("press_key", "key", "refresh", &[
        "refresh", "refresh the page", "muat ulang", "muat ulang halaman", "muat ulang halamannya", "refresh halaman",
        "refresh halamannya", "muat ulang halaman ini", "segarkan halaman",
    ]),
    ("press_key", "key", "enter", &["press enter", "tekan enter"]),
    ("press_key", "key", "escape", &["press escape", "tekan escape"]),
    ("press_key", "key", "space", &["press space", "tekan spasi"]),
    ("press_key", "key", "fullscreen", &[
        "full screen", "fullscreen", "layar penuh", "buat layar penuh", "jadikan layar penuh", "buat jadi layar penuh",
    ]),
    ("media", "action", "play_pause", &[
        "pause", "play", "pause the video", "play the video", "pause the music", "jeda", "jeda videonya", "jeda musiknya",
        "jeda lagunya", "jeda dulu", "pause videonya", "pause musiknya", "pause lagunya", "hentikan videonya",
        "hentikan musiknya", "hentikan lagunya", "putar videonya", "putar musiknya", "putar lagunya", "lanjutkan videonya",
        "lanjutkan musiknya", "lanjutkan lagunya", "play the music",
    ]),
    ("media", "action", "next", &["next song", "next track", "lagu berikutnya", "lagu selanjutnya"]),
    ("media", "action", "previous", &["previous song", "previous track", "lagu sebelumnya"]),
    ("media", "action", "volume_up", &["volume up", "turn it up", "turn up the volume"]),
    ("media", "action", "volume_down", &["volume down", "turn it down", "turn down the volume"]),
    ("media", "action", "mute", &["mute", "bisukan"]),
    ("media", "action", "unmute", &["unmute"]),
    ("open", "target", "chrome", &["open chrome", "open google chrome", "buka chrome", "buka google chrome"]),
    ("open", "target", "notepad", &["open notepad", "buka notepad"]),
    ("open", "target", "calc", &["open calculator", "open the calculator", "buka kalkulator"]),
    ("open", "target", "explorer", &["open file explorer", "open explorer", "buka file explorer", "buka explorer"]),
    ("open", "target", "https://www.youtube.com", &["open youtube", "buka youtube"]),
    ("open", "target", "https://www.google.com", &["open google", "buka google"]),
    ("open", "target", "https://mail.google.com", &["open gmail", "buka gmail"]),
    ("close_settings", "", "", &[
        "close settings", "close your settings", "close the settings", "close power settings", "close setting", "tutup setting",
        "tutup settings", "tutup settingnya", "tutup setelan", "tutup setelannya", "tutup setelanmu", "tutup pengaturan",
        "tutup pengaturannya", "tutup pengaturanmu", "tutup halaman pengaturan", "tutup halaman setelan",
    ]),
];

const BRIGHTER: &[&str] = &[
    "terangkan layar", "terangkan layarnya", "cerahkan layar", "cerahkan layarnya", "naikkan kecerahan", "naikkan kecerahannya",
    "tambah kecerahan", "naikkan kecerahan layar", "brightness up", "make the screen brighter", "increase the brightness",
    "turn up the brightness",
];

const DARKER: &[&str] = &[
    "redupkan layar", "redupkan layarnya", "gelapkan layar", "gelapkan layarnya", "turunkan kecerahan", "turunkan kecerahannya",
    "kurangi kecerahan", "turunkan kecerahan layar", "brightness down", "make the screen darker", "dim the screen",
    "decrease the brightness", "turn down the brightness",
];

const SLEEP: &[&str] = &[
    "tidurkan laptop", "tidurkan laptopnya", "tidurkan laptop saya", "tidurkan pc", "tidurkan komputer", "tidurkan komputernya",
    "put the pc to sleep", "put my pc to sleep", "put the computer to sleep", "put my computer to sleep", "put the laptop to sleep",
    "put my laptop to sleep",
];

const OFF: &[&str] = &[
    "matikan laptop", "matikan laptopnya", "matikan laptop saya", "matikan pc", "matikan komputer", "matikan komputernya",
    "shut down the pc", "shut down my pc", "shut down the computer", "shut down my computer", "shut down the laptop",
    "shut down my laptop", "turn off the pc", "turn off my pc", "turn off the computer", "turn off my computer", "turn off the laptop",
    "turn off my laptop",
];

const RESTART: &[&str] = &[
    "restart laptop", "restart laptopnya", "restart laptop saya", "restart pc", "restart komputer", "nyalakan ulang laptop",
    "nyalakan ulang pc", "nyalakan ulang komputer", "restart the pc", "restart my pc", "restart the computer", "restart my computer",
    "restart the laptop", "restart my laptop", "reboot", "reboot the pc", "reboot my pc",
];

pub fn whole(text: &str) -> Option<Command> {
    if let Some((tool, arg, value, _)) = WHOLE.iter().find(|(.., said)| said.contains(&text)) {
        return Some((tool, if arg.is_empty() { json!({}) } else { json!({(*arg): value}) }));
    }
    let step = |by: i64| Some(("brightness", json!({"step": by})));
    // The owner is asked for a yes before any command.
    let run = |command: &str, purpose: &str| Some(("run_command", json!({"command": command, "purpose": purpose})));
    match text {
        _ if BRIGHTER.contains(&text) => step(20),
        _ if DARKER.contains(&text) => step(-20),
        _ if SLEEP.contains(&text) => run(
            "Add-Type -AssemblyName System.Windows.Forms; \
             [System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)",
            lang::pick("put this PC to sleep", "menidurkan PC ini"),
        ),
        // Without /f, and at once: with a delay Windows would force apps to close and lose unsaved work.
        _ if OFF.contains(&text) => run("shutdown /s /t 0", lang::pick("shut this PC down", "mematikan PC ini")),
        _ if RESTART.contains(&text) => run("shutdown /r /t 0", lang::pick("restart this PC", "menyalakan ulang PC ini")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{super::parse, *};

    #[test]
    fn nothing_is_said_for_two_commands() {
        let all = WHOLE.iter().map(|row| row.3).chain([BRIGHTER, DARKER, SLEEP, OFF, RESTART]);
        let mut all: Vec<&str> = all.flatten().copied().collect();
        all.sort_unstable();
        assert!(all.windows(2).all(|two| two[0] != two[1]));
    }

    #[test]
    fn whole_sentences_are_known() {
        for (said, how) in [
            ("Minimalkan jendela ini", "minimize"),
            ("Maximize the window.", "maximize"),
            ("Tampilkan desktop", "desktop"),
            ("Geser jendela ke kiri.", "left"),
        ] {
            assert_eq!(parse(said), Some(("arrange", json!({"how": how}))), "{said}");
        }
        assert_eq!(parse("Ambil screenshot dong."), Some(("screenshot", json!({}))));
        for said in ["Tolong tidurkan laptop saya", "Put my PC to sleep."] {
            assert_eq!(parse(said).map(|p| p.0), Some("run_command"), "{said}");
        }
        for (said, command) in [
            ("Tolong matikan laptop saya", "shutdown /s /t 0"),
            ("Shut down the computer.", "shutdown /s /t 0"),
            ("Restart the PC", "shutdown /r /t 0"),
        ] {
            assert_eq!(parse(said).unwrap().1["command"], command, "{said}");
        }
        for said in ["Jangan matikan laptop", "Matikan laptop jam 10", "Turn off the lights", "Restart the video"] {
            assert!(parse(said).is_none_or(|p| p.0 != "run_command"), "{said}");
        }
        assert_eq!(parse("Kunci laptopnya."), Some(("lock", json!({}))));
        assert_ne!(parse("Kunci jawaban matematika").map(|p| p.0), Some("lock"));
    }
}
