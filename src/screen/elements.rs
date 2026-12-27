//! Finding a control by its own label, as Windows' accessibility tree names it. Takes a fraction of a second and
//! no model, so it is tried before the vision model looks for the thing on a picture of the screen.

use std::{sync::mpsc, thread, time::Duration};

use windows::Win32::{
    Foundation::HWND,
    System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED},
    UI::Accessibility::*,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// A window too big to list in this time is left to the vision model.
const PATIENCE: Duration = Duration::from_millis(900);

/// The centre, in pixels, of the one control in the front window whose label is exactly what `target` names.
/// None when there is none or more than one: a wrong click is worse than a slower one.
pub fn find(target: &str) -> Option<(i32, i32)> {
    let wanted = label(target);
    // The title bar's own buttons close and hide the whole window; "close" may well mean something inside it.
    if wanted.is_empty() || ["close", "minimize", "maximize", "restore", "tutup"].contains(&wanted.as_str()) {
        return None;
    }
    let (send, receive) = mpsc::channel();
    // Its own thread: an app that does not answer must not hold Power up.
    thread::spawn(move || {
        let _ = send.send(search(&wanted).unwrap_or_default());
    });
    only(receive.recv_timeout(PATIENCE).ok()?)
}

/// What is left of a description once the words about its kind are gone: "the Send button" is "send".
fn label(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| {
            !matches!(
                *w,
                "" | "the" | "a" | "an" | "on" | "button" | "link" | "tab" | "icon" | "menu" | "item" | "option" | "field"
                    | "checkbox" | "labelled" | "labeled" | "called" | "named" | "tombol" | "ikon" | "tautan" | "yang"
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// One place, though the tree may list a control and its wrapper both.
fn only(found: Vec<(i32, i32)>) -> Option<(i32, i32)> {
    let first = *found.first()?;
    found.iter().all(|p| (p.0 - first.0).abs() <= 8 && (p.1 - first.1).abs() <= 8).then_some(first)
}

fn search(wanted: &str) -> windows::core::Result<Vec<(i32, i32)>> {
    let mut found = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let window = automation.ElementFromHandle(HWND(GetForegroundWindow()))?;
        let cache = automation.CreateCacheRequest()?;
        for property in [UIA_NamePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsOffscreenPropertyId, UIA_ControlTypePropertyId] {
            cache.AddProperty(property)?;
        }
        let all = window.FindAllBuildCache(TreeScope_Descendants, &automation.ControlViewCondition()?, &cache)?;
        for i in 0..all.Length()? {
            let element = all.GetElement(i)?;
            let kind = element.CachedControlType()?;
            let clickable = [
                UIA_ButtonControlTypeId, UIA_HyperlinkControlTypeId, UIA_TabItemControlTypeId, UIA_MenuItemControlTypeId,
                UIA_ListItemControlTypeId, UIA_CheckBoxControlTypeId, UIA_RadioButtonControlTypeId, UIA_EditControlTypeId,
                UIA_ComboBoxControlTypeId, UIA_TreeItemControlTypeId, UIA_SplitButtonControlTypeId,
            ]
            .contains(&kind);
            if !clickable || element.CachedIsOffscreen()?.as_bool() || label(&element.CachedName()?.to_string()) != wanted {
                continue;
            }
            let area = element.CachedBoundingRectangle()?;
            if area.right > area.left && area.bottom > area.top {
                found.push(((area.left + area.right) / 2, (area.top + area.bottom) / 2));
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_exact_label_is_clicked() {
        assert_eq!(label("the Send button"), "send");
        assert_eq!(label("\"Sign in\" link"), "sign in");
        assert_ne!(label("the second video thumbnail"), "video");
        assert_eq!(only(vec![(10, 10), (12, 11)]), Some((10, 10)));
        assert_eq!(only(vec![(10, 10), (300, 10)]), None);
        assert_eq!(only(vec![]), None);
    }
}
