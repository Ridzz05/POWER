//! Finding a control by its own label, as Windows' accessibility tree names it. Takes a fraction of a second and
//! no model, so it is tried before the vision model looks for the thing on a picture of the screen.

use std::{sync::mpsc, thread, time::Duration};

use windows::Win32::{
    Foundation::{HWND, POINT},
    System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED},
    UI::Accessibility::*,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::widget;

/// A window too big to list in this time is left to the vision model.
const PATIENCE: Duration = Duration::from_millis(900);

/// Press the one control in the front window whose label is exactly what `target` names, without the mouse where
/// the control allows it. False when there is none or more than one: a wrong click is worse than a slower one.
pub fn press(target: &str) -> Result<bool, String> {
    let wanted = label(target);
    // The title bar's own buttons close and hide the whole window; "close" may well mean something inside it.
    if wanted.is_empty() || ["close", "minimize", "maximize", "restore", "tutup"].contains(&wanted.as_str()) {
        return Ok(false);
    }
    act(move |automation| {
        let found = search(automation, |_, name| label(name) == wanted).unwrap_or_default();
        let at = only(found.iter().map(|f| f.0).collect())?;
        Some((at, found.into_iter().next().map(|f| f.1)))
    })
}

/// Bring the one browser tab in the front window whose title has all of these words to the front. False when there is none, or
/// more than one.
pub fn select_tab(said: &str) -> Result<bool, String> {
    let wanted = label(said);
    if wanted.is_empty() {
        return Ok(false);
    }
    act(move |automation| {
        let has_all = |name: &str| wanted.split(' ').all(|w| label(name).split(' ').any(|n| n == w));
        let found = search(automation, |kind, name| kind == UIA_TabItemControlTypeId && has_all(name)).unwrap_or_default();
        let at = only(found.iter().map(|f| f.0).collect())?;
        Some((at, found.into_iter().next().map(|f| f.1)))
    })
}

/// The tabs of the front window, left to right: their titles, and whether each is the one in front.
pub fn tabs() -> Vec<(String, bool)> {
    on_tabs(|tabs| {
        tabs.iter()
            .map(|(name, element)| {
                let selected = unsafe {
                    element
                        .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                        .and_then(|p| p.CurrentIsSelected())
                };
                (name.clone(), selected.is_ok_and(|s| s.as_bool()))
            })
            .collect()
    })
}

/// Bring the tab at this place, counted from 0 at the left, to the front.
pub fn select_tab_at(place: usize) -> bool {
    on_tabs(move |tabs| tabs.get(place).is_some_and(|(_, element)| invoke(element).is_some()))
}

/// The top row of tab items: a page can have tabs of its own further down.
fn on_tabs<T: Default + Send + 'static>(then: impl FnOnce(Vec<(String, IUIAutomationElement)>) -> T + Send + 'static) -> T {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(automation) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return };
        let mut found = search(&automation, |kind, _| kind == UIA_TabItemControlTypeId).unwrap_or_default();
        let top = found.iter().map(|f| f.0 .1).min().unwrap_or_default();
        found.retain(|f| f.0 .1 - top <= 8);
        found.sort_by_key(|f| f.0 .0);
        let named = found.into_iter().map(|(_, e)| (e.CurrentName().map(|n| n.to_string()).unwrap_or_default(), e));
        let _ = send.send(then(named.collect()));
    });
    receive.recv_timeout(PATIENCE).unwrap_or_default()
}

/// Press what is at a pixel the vision model chose, without the mouse where that control allows it.
pub fn press_at(x: i32, y: i32) -> Result<(), String> {
    let pressed = act(move |automation| {
        let element = unsafe { automation.ElementFromPoint(POINT { x, y }) }.ok();
        Some(((x, y), element))
    })?;
    if pressed {
        Ok(())
    } else {
        super::click_at(x, y)
    }
}

/// Find on a thread of its own, since an app that does not answer must not hold Power up, show the pointer, then
/// press. Nothing is pressed unless this side is still waiting and says so.
fn act(find: impl FnOnce(&IUIAutomation) -> Option<((i32, i32), Option<IUIAutomationElement>)> + Send + 'static) -> Result<bool, String> {
    let (found, finding) = mpsc::channel();
    let (go, asked) = mpsc::channel::<()>();
    let (done, pressing) = mpsc::channel();
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(automation) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return };
        let Some((at, element)) = find(&automation) else { return };
        if found.send(at).is_ok() && asked.recv().is_ok() {
            let _ = done.send(element.is_some_and(|e| invoke(&e).is_some()));
        }
    });
    let Ok((x, y)) = finding.recv_timeout(PATIENCE) else { return Ok(false) };
    widget::pointer(x, y);
    let _ = go.send(());
    // No answer in time means the press opened a window that holds the call up: it was pressed.
    if pressing.recv_timeout(PATIENCE).unwrap_or(true) {
        return Ok(true);
    }
    super::click_at(x, y)?;
    Ok(true)
}

/// Buttons, links, menu entries, tabs and check boxes can be pressed by the app itself.
fn invoke(element: &IUIAutomationElement) -> Option<()> {
    unsafe {
        let kind = element.CurrentControlType().ok()?;
        if [UIA_ButtonControlTypeId, UIA_HyperlinkControlTypeId, UIA_MenuItemControlTypeId, UIA_SplitButtonControlTypeId].contains(&kind) {
            element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok()?.Invoke().ok()
        } else if [UIA_TabItemControlTypeId, UIA_RadioButtonControlTypeId].contains(&kind) {
            element.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).ok()?.Select().ok()
        } else if kind == UIA_CheckBoxControlTypeId {
            element.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).ok()?.Toggle().ok()
        } else {
            None
        }
    }
}

/// Is the focus in a box for searching? Enter there looks something up; it sends nothing to anyone.
pub fn in_search_box() -> bool {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let focused = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            .and_then(|a| a.GetFocusedElement())
            .and_then(|e| Ok((e.CurrentControlType()?, e.CurrentName()?.to_string())));
        let _ = send.send(
            focused.is_ok_and(|(kind, name)| [UIA_EditControlTypeId, UIA_ComboBoxControlTypeId].contains(&kind) && names_a_search(&name)),
        );
    });
    receive.recv_timeout(PATIENCE).unwrap_or(false)
}

fn names_a_search(name: &str) -> bool {
    let name = name.to_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    ["search", "cari", "telusuri", "penelusuran"].iter().any(|w| words.contains(w))
        // A box that also takes messages is not only for searching.
        && !["message", "chat", "ask", "pesan", "tanya"].iter().any(|w| words.contains(w))
}

/// What is left of a description once the words about its kind are gone: "the Send button" is "send".
fn label(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| {
            !matches!(
                *w,
                "" | "the"
                    | "a"
                    | "an"
                    | "on"
                    | "button"
                    | "link"
                    | "tab"
                    | "icon"
                    | "menu"
                    | "item"
                    | "option"
                    | "field"
                    | "checkbox"
                    | "labelled"
                    | "labeled"
                    | "called"
                    | "named"
                    | "tombol"
                    | "ikon"
                    | "tautan"
                    | "yang"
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

fn search(
    automation: &IUIAutomation,
    wanted: impl Fn(UIA_CONTROLTYPE_ID, &str) -> bool,
) -> windows::core::Result<Vec<((i32, i32), IUIAutomationElement)>> {
    let mut found = Vec::new();
    unsafe {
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
            if !clickable || element.CachedIsOffscreen()?.as_bool() || !wanted(kind, &element.CachedName()?.to_string()) {
                continue;
            }
            let area = element.CachedBoundingRectangle()?;
            if area.right > area.left && area.bottom > area.top {
                found.push((((area.left + area.right) / 2, (area.top + area.bottom) / 2), element));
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
        assert!(names_a_search("Search") && names_a_search("Cari di YouTube"));
        assert!(!names_a_search("Message #general") && !names_a_search("Ask or search anything") && !names_a_search("Research notes"));
    }
}
