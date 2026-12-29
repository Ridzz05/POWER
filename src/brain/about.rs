//! "Peter, apa saja yang bisa kau lakukan?": answered in full and at once. A small model leaves half of it out.

use crate::lang;

/// Whole requests only: "what can you do about this error?" is for the model.
fn wanted(request: &str) -> bool {
    let text = request.to_lowercase().replace(|c: char| !c.is_alphanumeric(), " ");
    let idle = [
        "peter", "power", "hey", "hai", "halo", "hello", "oke", "okay", "nah", "jadi", "tolong", "coba", "please", "dong", "sih", "ya",
        "saja", "aja", "semua", "emang", "memang", "all", "untuk", "untukku", "saya", "aku",
    ];
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| !idle.contains(w))
        .map(|w| if matches!(w, "kau" | "anda" | "lu" | "lo") { "kamu" } else { w })
        .collect();
    matches!(
        words.join(" ").as_str(),
        "apa yang bisa kamu lakukan"
            | "apa yang bisa kamu kerjakan"
            | "apa yang bisa kamu bantu"
            | "apa yang kamu bisa"
            | "apa yang bisa dilakukan"
            | "kamu bisa apa"
            | "bisa apa kamu"
            | "kamu bisa ngapain"
            | "apa kemampuan kamu"
            | "apa kemampuanmu"
            | "kemampuan kamu apa"
            | "sebutkan kemampuan kamu"
            | "sebutkan kemampuanmu"
            | "apa fitur kamu"
            | "apa fiturmu"
            | "fitur kamu apa"
            | "what can you do"
            | "what else can you do"
            | "what are you able to do"
            | "what are your capabilities"
            | "what are your abilities"
            | "what are your features"
            | "what are your skills"
            | "what can you help with"
            | "what can you help me with"
            | "what can you help me do"
            | "tell me what you can do"
            | "list your capabilities"
            | "list your features"
    )
}

// shortcut: written by hand, so a new ability needs a few words here.
pub fn abilities(request: &str) -> Option<String> {
    wanted(request).then(|| {
        lang::pick(
            "Here is what I can do, sir. I open apps, folders and files, and switch, move and close windows and tabs. I click, type, \
             scroll and look at what is on your screen. I set the volume, of one app too, and the brightness, take screenshots. I lock the PC, put it \
             to sleep, restart it or shut it down. I play songs, search the web, and tell you the weather and the news. I answer the time and date, do sums, \
             convert units and money, and report the battery, disk space, memory and open apps. I count the days to a date and flip a coin. I keep reminders, timers, lists and notes, \
             and brief you on your day. I read out what you copied, stop the music later, work with your phone, change the colour \
             and size of my orb, change how long I listen after a reply, and remember things about you. I can run commands too, and I ask before anything risky.",
            "Ini yang bisa saya kerjakan, Tuan. Membuka aplikasi, folder dan file, serta pindah, geser dan tutup jendela atau tab. \
             Mengklik, mengetik, menggulir dan melihat isi layar. Mengatur volume, juga per aplikasi, dan kecerahan, mengambil screenshot, mengunci, \
             menidurkan, me-restart atau mematikan laptop. Memutar lagu, mencari di web, serta memberi tahu cuaca dan berita. Menjawab jam dan tanggal, \
             menghitung, mengonversi satuan dan mata uang, dan mengecek baterai, sisa disk, pemakaian memori serta aplikasi yang terbuka. Menghitung hari menuju suatu tanggal dan melempar koin. Mencatat \
             pengingat, timer, daftar dan catatan, juga meringkas agenda hari ini. Membacakan teks yang Tuan salin, mematikan musik \
             nanti, tersambung ke HP, mengganti warna dan ukuran orb, mengatur lama saya mendengar setelah menjawab, dan mengingat hal tentang Tuan. Saya juga bisa menjalankan \
             perintah, dan untuk hal yang berisiko saya tanya dulu.",
        )
        .into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_what_it_can_do_is_answered_at_once() {
        for said in [
            "Peter, apa saja yang bisa kau lakukan?",
            "Apa yang bisa kamu lakukan untuk saya",
            "Power, kamu bisa apa aja sih?",
            "What can you do, Peter?",
            "What are your capabilities?",
        ] {
            assert!(abilities(said).is_some_and(|answer| answer.len() > 200), "{said}");
        }
        for said in ["Apa yang bisa kamu lakukan dengan file ini?", "What can you do about this error?", "Apa isi folder ini?"] {
            assert_eq!(abilities(said), None, "{said}");
        }
    }
}
