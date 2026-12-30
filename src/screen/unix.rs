//! Not Windows: nothing on the screen can be seen or touched yet, and every request for it says so.

#[path = "words.rs"]
mod words;

use crate::system::unavailable;
pub use words::{app_of, is_risky};

fn no<T>() -> Result<T, String> {
    Err(unavailable())
}

pub fn hands_off() -> Result<(), String> {
    no()
}
pub fn ours() {}
pub fn capture() -> Result<String, String> {
    no()
}
pub fn windows() -> Vec<String> {
    Vec::new()
}
pub fn open_titles() -> Vec<String> {
    Vec::new()
}
pub fn click(_x: f64, _y: f64) -> Result<(), String> {
    no()
}
pub fn double_click(_x: f64, _y: f64) -> Result<(), String> {
    no()
}
pub fn type_text(_text: &str) -> Result<(), String> {
    no()
}
pub fn press(_name: &str) -> Result<(), String> {
    no()
}
/// Nothing can be typed here yet, so there is no terminal to type into by mistake.
pub fn terminal_in_front() -> bool {
    false
}
pub fn agent_in_front() -> bool {
    false
}
pub fn close_app(_name: &str) -> Result<String, String> {
    no()
}
pub fn close_all_but(_keep: &[String], _confirm: &mut dyn FnMut(&str) -> bool) -> Result<String, String> {
    no()
}
pub fn take_picture() -> Result<String, String> {
    no()
}
pub fn arrange(_how: &str, _app: &str) -> Result<String, String> {
    no()
}
pub fn switch_to(_name: &str) -> Result<String, String> {
    no()
}
pub fn is_open(_name: &str) -> bool {
    false
}
pub fn runs_as(_name: &str, programs: &[String]) -> Vec<bool> {
    vec![false; programs.len()]
}
pub fn front() -> (String, String) {
    (String::new(), String::new())
}
pub fn program_of(_id: u32) -> String {
    String::new()
}
pub fn press_labelled(_target: &str) -> Result<bool, String> {
    no()
}
pub fn press_at(_x: i32, _y: i32) -> Result<(), String> {
    no()
}
pub fn select_tab(_said: &str) -> Result<bool, String> {
    no()
}
pub fn select_tab_at(_place: usize) -> bool {
    false
}
pub fn tabs() -> Vec<(String, bool)> {
    Vec::new()
}
pub fn in_search_box() -> bool {
    false
}
