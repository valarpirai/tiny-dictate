//! Captures the microphone and sends 16 kHz mono audio to the dictation worker.

use crate::dictation::Msg;
use crate::resample::Resampler;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, SampleFormat};
use std::sync::mpsc::Sender;

/** @return the names of the input devices */
pub fn devices() -> Vec<String> {
    let Ok(list) = cpal::default_host().input_devices() else { return Vec::new() };
    list.filter_map(|d| d.description().ok().map(|x| x.name().to_string())).collect()
}

/**
 * Starts recording. Dropping the stream stops it.
 * @param name device name, empty or unknown for the default @param tx where audio goes
 * @return the running stream
 */
pub fn record(name: &str, tx: Sender<Msg>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let named = host
        .input_devices()
        .ok()
        .and_then(|mut l| l.find(|d| d.description().is_ok_and(|x| x.name() == name)));
    let device = named.or_else(|| host.default_input_device()).ok_or("no microphone found")?;
    let supported = device.default_input_config().map_err(|e| e.to_string())?;
    if supported.sample_format() != SampleFormat::F32 {
        return Err("this microphone's audio format is not supported".into());
    }
    let mut resampler = Resampler::new(supported.sample_rate(), supported.channels());
    let lost = tx.clone();
    let stream = device
        .build_input_stream(
            supported.config(),
            move |data: &[f32], _: &_| {
                let _ = tx.send(Msg::Audio(resampler.push(data)));
            },
            move |e| {
                if matches!(e.kind(), ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated) {
                    let _ = lost.send(Msg::MicLost);
                }
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}
