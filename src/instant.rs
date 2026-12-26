//! Simple commands run at once, without asking the model. Only a whole sentence matches.

use serde_json::{json, Value};

pub fn parse(request: &str) -> Option<(&'static str, Value)> {
    let original = request.trim().trim_end_matches(['.', '!', '?', ',']);
    let mut text = original.to_lowercase().replace(',', "");
    // Again until nothing comes off: "could you please ..." has two.
    while let Some(rest) = ["please ", "can you ", "could you ", "no ", "okay ", "ok ", "just ", "now "]
        .iter()
        .find_map(|lead| text.strip_prefix(lead))
    {
        text = rest.to_string();
    }
    for tail in [" please", " for me", " again", " a bit", " a little", " more", " now"] {
        if let Some(rest) = text.strip_suffix(tail) {
            text = rest.to_string();
        }
    }
    let scroll = |d: &str| Some(("scroll", json!({"direction": d})));
    let key = |k: &str| Some(("press_key", json!({"key": k})));
    let media = |a: &str| Some(("media", json!({"action": a})));
    let open = |t: &str| Some(("open", json!({"target": t})));
    let look = |c: &str| Some(("appearance", json!({"change": c})));
    // "make the orb blue", "change your color to blue", "make yourself smaller"
    let orb = [
        "make the orb ", "make yourself ", "change the orb to ", "change your color to ", "change color to ",
        "change the color to ", "change your colour to ", "change colour to ", "change the colour to ",
    ]
    .iter()
    .find_map(|lead| text.strip_prefix(lead));
    if let Some(change) = orb.filter(|c| *c == "bigger" || *c == "smaller" || crate::orb::palette(c).is_some()) {
        return look(change);
    }
    if let Some(on) = captions(&text) {
        return look(if on { "captions_on" } else { "captions_off" });
    }
    match text.as_str() {
        "bigger orb" => look("bigger"),
        "smaller orb" => look("smaller"),
        "scroll down" | "scroll it down" | "scroll the page down" | "page down" => scroll("down"),
        "scroll up" | "scroll it up" | "scroll the page up" | "page up" => scroll("up"),
        "scroll to the top" | "go to the top" => scroll("top"),
        "scroll to the bottom" | "go to the bottom" => scroll("bottom"),
        "go back" => key("back"),
        "close the tab" | "close tab" | "close this tab" => key("close_tab"),
        "new tab" | "open a new tab" => key("new_tab"),
        "next tab" => key("next_tab"),
        "refresh" | "refresh the page" => key("refresh"),
        "press enter" => key("enter"),
        "press escape" => key("escape"),
        "press space" => key("space"),
        "full screen" | "fullscreen" => key("fullscreen"),
        "pause" | "play" | "pause the video" | "play the video" | "pause the music" => media("play_pause"),
        "volume up" | "turn it up" | "turn up the volume" => media("volume_up"),
        "volume down" | "turn it down" | "turn down the volume" => media("volume_down"),
        "mute" | "unmute" => media("mute"),
        "open chrome" | "open google chrome" => open("chrome"),
        "open notepad" => open("notepad"),
        "open calculator" | "open the calculator" => open("calc"),
        "open file explorer" | "open explorer" => open("explorer"),
        "open youtube" => open("https://www.youtube.com"),
        "open google" => open("https://www.google.com"),
        "open gmail" => open("https://mail.google.com"),
        _ => {
            // The words after the command keep their original capitals.
            let rest = |prefix: &str| {
                let found = text.strip_prefix(prefix)?;
                let lower = original.to_lowercase();
                let at = lower.rfind(found)?;
                Some(original.get(at..).unwrap_or(found).to_string())
            };
            for prefix in ["search youtube for ", "open youtube and search for ", "open youtube and search ", "open youtube and type "] {
                if let Some(q) = rest(prefix) {
                    let q = q.trim_matches(['"', '\'']);
                    return open(&format!("https://www.youtube.com/results?search_query={}", crate::tools::encode(q)));
                }
            }
            if let Some(q) = rest("search for ").or_else(|| rest("google ")) {
                return Some(("web_search", json!({"query": q})));
            }
            if let Some(t) = rest("click on ").or_else(|| rest("click ")) {
                return Some(("click", json!({"target": t})));
            }
            rest("type ").map(|t| ("type_text", json!({"text": t})))
        }
    }
}

/// "show captions", "turn the subtitles off", "captions back on"…: true to show them.
fn captions(text: &str) -> Option<bool> {
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| !matches!(*w, "the" | "your" | "my" | "back" | "turn" | "switch" | "again" | "dude"))
        .collect();
    let about = |w: &str| matches!(w, "caption" | "captions" | "subtitle" | "subtitles" | "text");
    let (verb, thing) = match words[..] {
        [verb, thing] if about(thing) => (verb, thing),
        [thing, verb] if about(thing) => (verb, thing),
        _ => return None,
    };
    match verb {
        "show" | "on" | "enable" | "unhide" => Some(true),
        // "text off" is too close to other things; captions and subtitles are not.
        "hide" | "off" | "disable" | "remove" if thing != "text" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_commands_skip_the_model() {
        assert_eq!(parse("No, just scroll down again.").unwrap().1["direction"], "down");
        assert_eq!(parse("Change your color to blue.").unwrap().1["change"], "blue");
        assert_eq!(parse("Make the orb smaller").unwrap().1["change"], "smaller");
        assert!(parse("make yourself useful").is_none());
        assert_eq!(parse("Open Google Chrome.").unwrap().1["target"], "chrome");
        assert_eq!(parse("Click on the Subscribe button.").unwrap().1["target"], "the Subscribe button");
        let youtube = parse("Could you please open YouTube and type \"SpongeBob\"?").unwrap();
        assert_eq!(youtube.1["target"], "https://www.youtube.com/results?search_query=SpongeBob");
        assert_eq!(parse("Search for SpongeBob movies").unwrap().1["query"], "SpongeBob movies");
    }

    #[test]
    fn captions_in_any_order() {
        for (text, to) in [
            ("Show captions.", "captions_on"),
            ("Turn the captions back on", "captions_on"),
            ("turn on subtitles", "captions_on"),
            ("Show caption again", "captions_on"),
            ("Hide the captions", "captions_off"),
            ("Turn off captions.", "captions_off"),
        ] {
            assert_eq!(parse(text).unwrap().1["change"], to, "{text}");
        }
        assert!(parse("remove the text").is_none());
    }

    #[test]
    fn anything_more_goes_to_the_model() {
        for text in ["don't scroll down", "scroll down to the comments", "open the second video", "what is on my screen", ""] {
            assert!(parse(text).is_none(), "{text}");
        }
    }
}
