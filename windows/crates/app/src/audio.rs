//! WASAPI device enumeration, 24 kHz mono PCM16LE audio traits/structs, and
//! WinRT `SpeechSynthesizer` TTS helper for Freefall on Windows.

use std::fmt;

use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Storage::Streams::{DataReader, InputStreamOptions};
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PropVariantClear, PropVariantToStringAlloc,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{GUID, HSTRING};

/// Standard Freefall voice sample rate (24 kHz).
pub const SAMPLE_RATE_HZ: u32 = 24_000;
/// Mono channel count.
pub const CHANNELS: u16 = 1;
/// 16-bit signed little-endian PCM.
pub const BITS_PER_SAMPLE: u16 = 16;

// Avoid requiring Win32_Devices_FunctionDiscovery in Cargo.toml.
#[repr(C)]
#[derive(Clone, Copy)]
struct LocalPropertyKey {
    fmtid: GUID,
    pid: u32,
}

const PKEY_DEVICE_FRIENDLY_NAME: LocalPropertyKey = LocalPropertyKey {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

/// Errors produced by audio device enumeration, capture, playback, or TTS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    NoDevice,
    AccessDenied(String),
    Com(String),
    Synthesis(String),
    InvalidFormat(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => f.write_str("No active audio device found"),
            Self::AccessDenied(msg) => write!(f, "Audio access denied: {msg}"),
            Self::Com(msg) => write!(f, "Audio COM error: {msg}"),
            Self::Synthesis(msg) => write!(f, "Speech synthesis error: {msg}"),
            Self::InvalidFormat(msg) => write!(f, "Invalid audio format: {msg}"),
        }
    }
}

impl std::error::Error for AudioError {}

/// Metadata describing an active WASAPI audio endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

/// 16-bit signed little-endian PCM audio frame (default: 24 kHz mono).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pcm16Frame {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

impl Pcm16Frame {
    pub fn new_mono_24k(samples: Vec<i16>) -> Self {
        Self {
            sample_rate: SAMPLE_RATE_HZ,
            channels: CHANNELS,
            samples,
        }
    }

    pub fn from_le_bytes(bytes: &[u8], sample_rate: u32, channels: u16) -> Result<Self, AudioError> {
        if bytes.len() % 2 != 0 {
            return Err(AudioError::InvalidFormat(
                "PCM16LE byte length must be even".to_string(),
            ));
        }
        let mut samples = Vec::with_capacity(bytes.len() / 2);
        for chunk in bytes.chunks_exact(2) {
            samples.push(i16::from_le_bytes([chunk[0], chunk[1]]));
        }
        Ok(Self {
            sample_rate,
            channels,
            samples,
        })
    }

    pub fn to_le_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.samples.len() * 2);
        for s in &self.samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    pub fn duration_ms(&self) -> u64 {
        let denom = u64::from(self.sample_rate) * u64::from(self.channels);
        if denom == 0 {
            0
        } else {
            (self.samples.len() as u64 * 1000) / denom
        }
    }
}

/// Trait implemented by 24 kHz mono PCM16LE audio capture backends.
pub trait AudioCapture: Send {
    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE_HZ
    }
    fn channels(&self) -> u16 {
        CHANNELS
    }
    fn read_frame(&mut self) -> Result<Option<Pcm16Frame>, AudioError>;
}

/// Trait implemented by 24 kHz mono PCM16LE audio playback backends.
pub trait AudioPlayback: Send {
    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE_HZ
    }
    fn channels(&self) -> u16 {
        CHANNELS
    }
    fn write_frame(&mut self, frame: &Pcm16Frame) -> Result<(), AudioError>;
    fn flush(&mut self) -> Result<(), AudioError>;
}

/// No-op capture source used when running headless or in tests.
#[derive(Debug, Default)]
pub struct NullAudioCapture;

impl AudioCapture for NullAudioCapture {
    fn read_frame(&mut self) -> Result<Option<Pcm16Frame>, AudioError> {
        Ok(None)
    }
}

/// No-op playback sink used when running headless or in tests.
#[derive(Debug, Default)]
pub struct NullAudioPlayback {
    pub frames_written: usize,
}

impl AudioPlayback for NullAudioPlayback {
    fn write_frame(&mut self, _frame: &Pcm16Frame) -> Result<(), AudioError> {
        self.frames_written += 1;
        Ok(())
    }

    fn flush(&mut self) -> Result<(), AudioError> {
        Ok(())
    }
}

/// RAII guard for COM initialization on the current thread.
struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn init_mta() -> Result<Self, AudioError> {
        // SAFETY: Standard COM initialization on current thread.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            Ok(Self {
                should_uninit: true,
            })
        } else {
            // RPC_E_CHANGED_MODE (0x80010106) means COM is already initialized on this thread.
            const RPC_E_CHANGED_MODE: i32 = 0x8001_0106u32 as i32;
            if hr.0 == RPC_E_CHANGED_MODE {
                Ok(Self {
                    should_uninit: false,
                })
            } else {
                Err(AudioError::Com(format!("CoInitializeEx failed: {}", hr.0)))
            }
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: Paired with successful `CoInitializeEx` on this thread.
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn read_device_id(device: &IMMDevice) -> String {
    // SAFETY: `GetId` allocates a CoTaskMem UTF-16 string freed below.
    unsafe {
        match device.GetId() {
            Ok(pwstr) => {
                let id = pwstr.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pwstr.0.cast()));
                id
            }
            Err(_) => String::new(),
        }
    }
}

fn read_device_friendly_name(device: &IMMDevice) -> String {
    // SAFETY: Reads `PKEY_DEVICE_FRIENDLY_NAME` from the read-only endpoint property store.
    unsafe {
        let store: IPropertyStore = match device.OpenPropertyStore(STGM_READ) {
            Ok(s) => s,
            Err(_) => return "Microphone".to_string(),
        };
        let key_ptr = (&PKEY_DEVICE_FRIENDLY_NAME as *const LocalPropertyKey).cast();
        let mut prop: PROPVARIANT = match store.GetValue(key_ptr) {
            Ok(v) => v,
            Err(_) => return "Microphone".to_string(),
        };
        let name = match PropVariantToStringAlloc(&prop) {
            Ok(pwstr) => {
                let s = pwstr.to_string().unwrap_or_else(|_| "Microphone".to_string());
                CoTaskMemFree(Some(pwstr.0.cast()));
                s
            }
            Err(_) => "Microphone".to_string(),
        };
        let _ = PropVariantClear(&mut prop);
        name
    }
}

/// Enumerate active WASAPI audio input (capture) devices.
///
/// Returns `Err(AudioError::NoDevice)` if no active capture endpoints exist.
pub fn enumerate_input_devices() -> Result<Vec<AudioDeviceInfo>, AudioError> {
    let _com = ComGuard::init_mta()?;

    // SAFETY: Standard WASAPI COM calls on initialized thread.
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| AudioError::Com(format!("MMDeviceEnumerator failed: {}", e.code().0)))?;

        let default_id = enumerator
            .GetDefaultAudioEndpoint(eCapture, eConsole)
            .ok()
            .map(|d| read_device_id(&d))
            .unwrap_or_default();

        let collection = enumerator
            .EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)
            .map_err(|e| AudioError::Com(format!("EnumAudioEndpoints failed: {}", e.code().0)))?;

        let count = collection
            .GetCount()
            .map_err(|e| AudioError::Com(format!("GetCount failed: {}", e.code().0)))?;

        if count == 0 {
            return Err(AudioError::NoDevice);
        }

        let mut devices = Vec::with_capacity(count as usize);
        for i in 0..count {
            if let Ok(device) = collection.Item(i) {
                let id = read_device_id(&device);
                let name = read_device_friendly_name(&device);
                let is_default = !default_id.is_empty() && id == default_id;
                devices.push(AudioDeviceInfo {
                    id,
                    name,
                    is_default,
                });
            }
        }

        if devices.is_empty() {
            Err(AudioError::NoDevice)
        } else {
            Ok(devices)
        }
    }
}

/// Synthesize `text` to WAV bytes using WinRT `Windows.Media.SpeechSynthesis.SpeechSynthesizer`.
pub fn synthesize_speech_wav(text: &str) -> Result<Vec<u8>, AudioError> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }

    let synth = SpeechSynthesizer::new()
        .map_err(|e| AudioError::Synthesis(format!("SpeechSynthesizer::new failed: {}", e.code().0)))?;

    let stream = synth
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))
        .map_err(|e| {
            AudioError::Synthesis(format!("SynthesizeTextToStreamAsync failed: {}", e.code().0))
        })?
        .join()
        .map_err(|e| AudioError::Synthesis(format!("Speech synthesis failed: {}", e.code().0)))?;

    let size = stream
        .Size()
        .map_err(|e| AudioError::Synthesis(format!("Stream::Size failed: {}", e.code().0)))?;
    if size == 0 {
        return Ok(Vec::new());
    }
    let size_u32 = u32::try_from(size)
        .map_err(|_| AudioError::Synthesis("Synthesized audio stream exceeds 4 GiB".to_string()))?;

    let input = stream
        .GetInputStreamAt(0)
        .map_err(|e| AudioError::Synthesis(format!("GetInputStreamAt failed: {}", e.code().0)))?;
    let reader = DataReader::CreateDataReader(&input)
        .map_err(|e| AudioError::Synthesis(format!("CreateDataReader failed: {}", e.code().0)))?;
    reader
        .SetInputStreamOptions(InputStreamOptions::ReadAhead)
        .map_err(|e| {
            AudioError::Synthesis(format!("SetInputStreamOptions failed: {}", e.code().0))
        })?;

    let loaded = reader
        .LoadAsync(size_u32)
        .map_err(|e| AudioError::Synthesis(format!("DataReader::LoadAsync failed: {}", e.code().0)))?
        .join()
        .map_err(|e| AudioError::Synthesis(format!("DataReader::Load failed: {}", e.code().0)))?;

    let mut bytes = vec![0u8; loaded as usize];
    reader
        .ReadBytes(&mut bytes)
        .map_err(|e| AudioError::Synthesis(format!("DataReader::ReadBytes failed: {}", e.code().0)))?;

    Ok(bytes)
}

/// High-level speak helper returning synthesized WAV byte length.
pub fn speak_text(text: &str) -> Result<usize, AudioError> {
    let wav = synthesize_speech_wav(text)?;
    Ok(wav.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm16_frame_roundtrips_le_bytes() {
        let samples = vec![0i16, 1234, -1234, i16::MAX, i16::MIN];
        let frame = Pcm16Frame::new_mono_24k(samples.clone());
        let bytes = frame.to_le_bytes();
        let decoded = Pcm16Frame::from_le_bytes(&bytes, SAMPLE_RATE_HZ, CHANNELS).unwrap();
        assert_eq!(decoded.samples, samples);
        assert_eq!(decoded.sample_rate, 24_000);
        assert_eq!(decoded.channels, 1);
    }

    #[test]
    fn pcm16_frame_rejects_odd_byte_length() {
        let err = Pcm16Frame::from_le_bytes(&[1, 2, 3], SAMPLE_RATE_HZ, CHANNELS).unwrap_err();
        assert!(matches!(err, AudioError::InvalidFormat(_)));
    }

    #[test]
    fn pcm16_duration_ms_computes_accurately() {
        let frame = Pcm16Frame::new_mono_24k(vec![0i16; 24_000]);
        assert_eq!(frame.duration_ms(), 1000);
        let half = Pcm16Frame::new_mono_24k(vec![0i16; 12_000]);
        assert_eq!(half.duration_ms(), 500);
    }

    #[test]
    fn null_audio_backends_work() {
        let mut cap = NullAudioCapture;
        assert_eq!(cap.sample_rate(), SAMPLE_RATE_HZ);
        assert_eq!(cap.read_frame().unwrap(), None);

        let mut sink = NullAudioPlayback::default();
        sink.write_frame(&Pcm16Frame::new_mono_24k(vec![0; 240]))
            .unwrap();
        sink.flush().unwrap();
        assert_eq!(sink.frames_written, 1);
    }
}
