//! A request taken apart.

/// The words alone, without what stands between them.
pub fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect()
}

/// What the owner said, without the note for the model on the line after it.
pub fn said(request: &str) -> &str {
    request.split("\n(").next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_taken_apart() {
        assert_eq!(words(" Buka CV-Ilham.pdf, ya? "), ["Buka", "CV", "Ilham", "pdf", "ya"]);
        assert!(words("?!").is_empty());
        assert_eq!(said("buka tab (baru)\n(Reply in English.)"), "buka tab (baru)");
        assert_eq!(said(""), "");
    }
}
