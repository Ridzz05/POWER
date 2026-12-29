//! The tools as the model is told about them.

use serde_json::{json, Value};

pub fn specs() -> Value {
    let tool = |name: &str, about: &str, arg: &str, note: &str| {
        let mut properties = json!({});
        let mut required = Vec::new();
        if !arg.is_empty() {
            properties[arg] = json!({"type": "string", "description": note});
            required.push(arg);
        }
        json!({"type": "function", "function": {"name": name, "description": about,
               "parameters": {"type": "object", "properties": properties, "required": required}}})
    };
    json!([
        tool("open", "Open an app, website, folder or file.", "target", "App name such as notepad, an https URL, or a full path"),
        tool("close_app", "Close an app and all its windows, gently. Always use this to close or quit an app, never a command. For browser tabs use close_tabs.", "app", "The app's name, such as Google Chrome or notepad"),
        tool("web_search", "Show web search results in the browser.", "query", "What to search for"),
        tool("play", "Play a song, an artist or a kind of music at once, on YouTube.", "what", "Title and artist as the owner said them, or the kind of music"),
        tool("look_up", "Find a fact on the internet and get it as text to answer from: news, prices, sports, who holds an office now, anything that changes or that you are not sure of.", "question", "What to find out, as a short search in the owner's language, with names written in full"),
        {"type": "function", "function": {
            "name": "weather",
            "description": "The weather now or on one of the next days: rain, temperature. Always use this for weather, never guess.",
            "parameters": {"type": "object", "properties": {
                "place": {"type": "string", "description": "City, only if the owner named one"},
                "day": {"type": "string", "description": "today, tomorrow, or a weekday in English; leave it out for now"}
            }}
        }},
        tool("media", "Press a media or volume key.", "action", "play_pause, next, previous, volume_up, volume_down, mute or unmute"),
        tool("scroll", "Scroll the window in front, such as a web page. Call again to go further.", "direction", "down, up, top or bottom"),
        tool("look", "Look at the screen and answer a question about it. The only way to know what is on it.", "question", "What to find out"),
        tool("click", "Find something on the screen by sight and click it once. To open a desktop icon or a file, use double_click.", "target", "Its exact visible label when it has one, such as Sign in (much faster); otherwise describe it, such as: the second video thumbnail"),
        tool("double_click", "Find something on the screen by sight and double-click it, which opens a desktop icon, shortcut or file.", "target", "Such as: the GIMP desktop icon"),
        tool("type_text", "Type into the focused field. Does not press Enter.", "text", "The text"),
        tool("close_other_tabs", "Close every browser tab except the one in front. Use this, not one tab at a time, when the owner asks to close all the other tabs.", "browser", "Leave empty"),
        tool("close_tabs", "Close browser tabs by their place from the left, at once and without looking at the screen; also tells which tabs are open. Always use this, never click, to close or list tabs.", "which", "Places such as 2 or 1,3, or last; or list to close nothing. When unsure which tab is meant, list first"),
        tool("press_key", "Press a key.", "key", "enter, escape, tab, space, backspace, back, next_tab, previous_tab, close_tab, reopen_tab, new_tab, zoom_in, zoom_out, zoom_reset, address_bar, select_all, copy, paste, refresh or fullscreen"),
        tool("list_files", "List a folder.", "path", "Full path, or ~ for the user's home"),
        tool("system_status", "CPU, memory, battery and uptime.", "", ""),
        tool("open_settings", "Open the page where the owner sets your orb and captions.", "", ""),
        tool("appearance", "Change the colour or size of your own orb. The only way to do it.", "change", "bigger, smaller, gold, blue, red, green, purple or white"),
        {"type": "function", "function": {
            "name": "remind",
            "description": "Set a reminder or a timer, to be said aloud when the time comes. Only when the owner names a time or a duration, never to remember a fact. Give in_minutes, or time.",
            "parameters": {"type": "object", "properties": {
                "text": {"type": "string", "description": "What to be reminded of, in a few words of the owner's language, for example: take your medicine. Leave it out for a plain timer"},
                "in_minutes": {"type": "number", "description": "Minutes from now, for example 10, or 0.5 for 30 seconds"},
                "time": {"type": "string", "description": "Clock time, 24 hours, HH:MM"},
                "day": {"type": "string", "description": "With time: today, tomorrow, a weekday in English such as friday, or YYYY-MM-DD. Leave it out for the next time the clock shows it"}
            }}
        }},
        tool("list_reminders", "The reminders and timers that are set.", "", ""),
        tool("cancel_reminder", "Cancel a reminder or timer.", "which", "Its time as HH:MM, or a word from its text, timer for a plain timer, or all only when the owner said all"),
        {"type": "function", "function": {
            "name": "run_command",
            "description": "Run a PowerShell command, only when no other tool can do it. The owner is asked to say yes first.",
            "parameters": {"type": "object", "required": ["command", "purpose"], "properties": {
                "command": {"type": "string"},
                "purpose": {"type": "string", "description": "What it does, in a few plain words of the language you reply in, with no code, for example: delete the old log files"}
            }}
        }},
    ])
}
