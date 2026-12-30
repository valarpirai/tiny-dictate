//! Mixes microphone audio to mono and resamples it to 16 kHz.

use std::f64::consts::PI;

const OUT_RATE: f64 = 16_000.0;
/** Zero crossings of the filter on each side of its centre. */
const LOBES: f64 = 8.0;

pub struct Resampler {
    channels: usize,
    step: f64,
    cutoff: f64,
    half: usize,
    buf: Vec<f32>,
    pos: f64,
}

impl Resampler {
    /** @param rate input rate in Hz @param channels interleaved input channels */
    pub fn new(rate: u32, channels: u16) -> Resampler {
        let step = rate as f64 / OUT_RATE;
        let cutoff = (1.0 / step).min(1.0);
        let half = (LOBES / cutoff).ceil() as usize;
        Resampler { channels: channels.max(1) as usize, step, cutoff, half, buf: vec![0.0; half], pos: half as f64 }
    }

    /** @param input interleaved samples, whole frames @return the 16 kHz mono samples now complete */
    pub fn push(&mut self, input: &[f32]) -> Vec<f32> {
        let n = self.channels as f32;
        self.buf.extend(input.chunks_exact(self.channels).map(|f| f.iter().sum::<f32>() / n));
        let mut out = Vec::new();
        while (self.pos as usize) + self.half + 1 < self.buf.len() {
            out.push(self.sample(self.pos));
            self.pos += self.step;
        }
        let drop = (self.pos as usize).saturating_sub(self.half).min(self.buf.len());
        self.buf.drain(..drop);
        self.pos -= drop as f64;
        out
    }

    /** Windowed sinc interpolation. @param at position in the buffer @return the filtered sample */
    fn sample(&self, at: f64) -> f32 {
        let centre = at as usize;
        let (mut sum, mut weight) = (0.0, 0.0);
        for i in centre.saturating_sub(self.half)..=centre + self.half {
            let x = (i as f64 - at) * self.cutoff;
            if x.abs() >= LOBES {
                continue;
            }
            let sinc = if x == 0.0 { 1.0 } else { (PI * x).sin() / (PI * x) };
            let w = sinc * (0.5 + 0.5 * (PI * x / LOBES).cos());
            sum += w * self.buf[i] as f64;
            weight += w;
        }
        (sum / weight) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_gives_16000_samples_at_any_rate() {
        for rate in [16_000, 44_100, 48_000] {
            let mut r = Resampler::new(rate, 1);
            let out: usize = vec![0.5f32; rate as usize].chunks(480).map(|c| r.push(c).len()).sum();
            assert!((out as i64 - 16_000).abs() < 100, "{rate}: {out}");
        }
    }

    #[test]
    fn stereo_is_averaged() {
        let input: Vec<f32> = (0..4800).flat_map(|_| [1.0, 0.0]).collect();
        let out = Resampler::new(48_000, 2).push(&input);
        assert!((out[out.len() / 2] - 0.5).abs() < 0.01);
    }
}
