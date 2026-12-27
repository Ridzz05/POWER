//! The PC itself: how loud it is, and how bright its screen.

use std::ptr::null;

use windows::Win32::{
    Media::Audio::{eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
    System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED},
};

use crate::lang;

fn speaker() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}

/// The volume of the default speaker, in percent as Windows shows it. A muted speaker is heard again.
pub fn set_volume(percent: u32) -> Result<String, String> {
    let set = || unsafe {
        let speaker = speaker()?;
        speaker.SetMasterVolumeLevelScalar(percent.min(100) as f32 / 100.0, null())?;
        speaker.SetMute(percent == 0, null())
    };
    set().map_err(|e| format!("{}: {}", lang::pick("the volume was not changed", "volumenya tidak berubah"), e.message()))?;
    Ok(format!("The volume is {} %.", percent.min(100)))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "changes the volume for a moment"]
    fn the_volume_is_what_was_asked() {
        let now = || unsafe { speaker().unwrap().GetMasterVolumeLevelScalar().unwrap() };
        let (before, muted) = (now(), unsafe { speaker().unwrap().GetMute().unwrap().as_bool() });
        set_volume(37).unwrap();
        let after = now();
        unsafe {
            speaker().unwrap().SetMasterVolumeLevelScalar(before, null()).unwrap();
            speaker().unwrap().SetMute(muted, null()).unwrap();
        }
        assert!((after - 0.37).abs() < 0.01, "{after}");
        assert!((now() - before).abs() < 0.01);
    }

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
