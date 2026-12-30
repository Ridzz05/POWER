//! What titles and buttons say: the same on every system.

/// The last part of a title names the app: "Inbox - Gmail - Google Chrome". A name may have a hyphen of its own.
pub fn app_of(title: &str) -> String {
    let title = title.replace(" \u{2013} ", " - ").replace(" \u{2014} ", " - ").replace(" | ", " - ");
    title.rsplit(" - ").next().unwrap_or(&title).trim().to_string()
}

/// Clicking these may send, delete or spend something.
pub fn is_risky(target: &str) -> bool {
    target.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| {
        matches!(
            w,
            "send"
                | "delete"
                | "remove"
                | "buy"
                | "pay"
                | "purchase"
                | "order"
                | "submit"
                | "post"
                | "publish"
                | "confirm"
                | "transfer"
                | "install"
                | "uninstall"
                | "run"
                | "kirim"
                | "kirimkan"
                | "hapus"
                | "buang"
                | "beli"
                | "bayar"
                | "pesan"
                | "posting"
                | "terbitkan"
                | "konfirmasi"
                | "setuju"
                | "pasang"
                | "instal"
                | "copot"
                | "jalankan"
        )
    })
}
