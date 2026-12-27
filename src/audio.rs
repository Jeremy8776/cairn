//! The default speaker and microphone: volume, loudness, mute, and moving to the next speaker.

use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR};

type Result<T> = windows::core::Result<T>;

fn devices() -> Result<IMMDeviceEnumerator> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

/// Reads whichever speaker and microphone are the default at that moment. A reading is `None` when
/// there is no such device.
pub struct Sound(Option<IMMDeviceEnumerator>);

impl Sound {
    /// Must be used only on the thread that created it.
    pub fn new() -> Sound {
        Sound(devices().ok())
    }

    fn open<T: Interface>(&self, flow: EDataFlow) -> Option<T> {
        unsafe {
            let device = self.0.as_ref()?.GetDefaultAudioEndpoint(flow, eConsole).ok()?;
            device.Activate(CLSCTX_ALL, None).ok()
        }
    }

    /// 0 to 100, and 0 when muted.
    pub fn volume(&self) -> Option<u8> {
        let speaker: IAudioEndpointVolume = self.open(eRender)?;
        unsafe {
            if speaker.GetMute().ok()?.as_bool() {
                return Some(0);
            }
            Some((speaker.GetMasterVolumeLevelScalar().ok()? * 100.0).round() as u8)
        }
    }

    pub fn microphone_off(&self) -> Option<bool> {
        let microphone: IAudioEndpointVolume = self.open(eCapture)?;
        Some(unsafe { microphone.GetMute() }.ok()?.as_bool())
    }

    /// For [`Loudness::now`]. Opened once, because it is read many times a second.
    pub fn loudness(&self) -> Option<Loudness> {
        self.open(eRender).map(Loudness)
    }
}

impl Default for Sound {
    fn default() -> Self {
        Sound::new()
    }
}

pub struct Loudness(IAudioMeterInformation);

impl Loudness {
    /// How loud the speaker is, 0 to 1, or `None` when it has gone away.
    pub fn now(&self) -> Option<f32> {
        unsafe { self.0.GetPeakValue() }.ok()
    }
}

pub fn toggle_microphone() -> std::result::Result<(), String> {
    let toggle = || -> Result<()> {
        unsafe {
            let device = devices()?.GetDefaultAudioEndpoint(eCapture, eConsole)?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            volume.SetMute(!volume.GetMute()?.as_bool(), std::ptr::null())
        }
    };
    toggle().map_err(|e| format!("The microphone could not be switched: {}", e.message()))
}

/// Makes the next speaker in Windows' list the default one.
pub fn next_speaker() -> std::result::Result<(), String> {
    let next = || -> Result<bool> {
        unsafe {
            let all = devices()?;
            let current = Text(all.GetDefaultAudioEndpoint(eRender, eConsole)?.GetId()?);
            let list = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            let ids: Vec<Text> =
                (0..list.GetCount()?).map(|n| list.Item(n)?.GetId().map(Text)).collect::<Result<_>>()?;
            let at = ids.iter().position(|id| id.0.as_wide() == current.0.as_wide()).unwrap_or(0);
            if ids.len() < 2 {
                return Ok(false);
            }
            set_default(PCWSTR(ids[(at + 1) % ids.len()].0.0)).map(|()| true)
        }
    };
    match next() {
        Ok(true) => Ok(()),
        Ok(false) => Err("There is only one speaker to choose from.".into()),
        Err(e) => Err(format!("The speaker could not be changed: {}", e.message())),
    }
}

/// Text that Windows allocated and that has to be given back.
struct Text(windows::core::PWSTR);

impl Drop for Text {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.0.cast())) };
    }
}

/// Windows has no documented way for a program to do this. Its own sound settings use an interface
/// called IPolicyConfig, which has been the same since Windows 7 and which other speaker switchers
/// use as well.
unsafe fn set_default(id: PCWSTR) -> Result<()> {
    const CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const POLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    /// Where SetDefaultEndpoint is in the interface's list of functions.
    const SET_DEFAULT: usize = 13;
    type SetDefault = unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT;
    unsafe {
        let client: IUnknown = CoCreateInstance(&CLIENT, None, CLSCTX_ALL)?;
        let mut raw = std::ptr::null_mut();
        client.query(&POLICY, &mut raw).ok()?;
        // SAFETY: the query succeeded, so `raw` is a counted reference to that interface. Its first
        // field points to the list of functions, which is longer than SET_DEFAULT.
        let _release = IUnknown::from_raw(raw);
        let functions = *raw.cast::<*const usize>();
        let set: SetDefault = std::mem::transmute(*functions.add(SET_DEFAULT));
        for role in [eConsole, eMultimedia, eCommunications] {
            set(raw, id, role).ok()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_are_in_range_when_there_is_a_speaker() {
        let s = Sound::new();
        assert!(s.volume().is_none_or(|v| v <= 100));
        assert!(s.loudness().and_then(|l| l.now()).is_none_or(|v| (0.0..=1.0).contains(&v)));
    }
}
