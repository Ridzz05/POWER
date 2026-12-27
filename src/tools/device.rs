//! The PC itself: how loud it is.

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
}
