/*
 * SimpMusic - https://github.com/maxrave-dev/SimpMusic
 * Copyright (C) 2023-present maxrave-dev and contributors
 *
 * Licensed under the GNU General Public License v3.0 with additional terms
 * under section 7 (see the LICENSE file). In short:
 * - Do not use this code in closed-source or non-GPL software. Any software
 *   that includes it and is distributed must be released, with its full
 *   source code, under the GPL v3.
 * - Keep this notice intact and show "Based on SimpMusic by maxrave-dev"
 *   in the app's About or Credits screen.
 * - Give modified versions a different name, application ID and icon, and do
 *   not use the SimpMusic name or logo.
 * - Do not use this code to train, fine-tune or evaluate AI models.
 *
 * Violations will be reported, including DMCA takedown notices to the
 * hosting service or app store.
 */

//! Real-time mid-side + vocal-band attenuation DSP for the Sing-Along vocal dial
//! (parity with `composeApp` `SingAlongDsp` / `SingAlongState`).

use gpui_kit::gpui::{App, Global};
use std::f32::consts::PI;

const LOW_CUT_HZ: f32 = 220.0;
const HIGH_CUT_HZ: f32 = 4_200.0;
const PCM16_INV: f32 = 1.0 / 32768.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SingAlongModel {
    #[default]
    Legacy,
    OpenUnmix,
    MdxNet,
    HtDemucs,
}

impl SingAlongModel {
    pub const ALL: [Self; 4] = [Self::Legacy, Self::OpenUnmix, Self::MdxNet, Self::HtDemucs];

    pub fn id(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::OpenUnmix => "open-unmix",
            Self::MdxNet => "mdx-net",
            Self::HtDemucs => "htdemucs",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Legacy => "Legacy",
            Self::OpenUnmix => "Open-Unmix",
            Self::MdxNet => "MDX-Net",
            Self::HtDemucs => "HTDemucs",
        }
    }

    pub fn size_label(self) -> &'static str {
        match self {
            Self::Legacy => "0 MB · Instant",
            Self::OpenUnmix => "~25 MB · Lite",
            Self::MdxNet => "~45 MB · Balanced",
            Self::HtDemucs => "~95 MB · Best",
        }
    }

    pub fn is_ready(self) -> bool {
        self == Self::Legacy
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SingAlongConfig {
    pub enabled: bool,
    pub attenuation: f32,
    pub vocal_band_only: bool,
    pub model: SingAlongModel,
}

impl Global for SingAlongConfig {}

impl Default for SingAlongConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            attenuation: 0.65,
            vocal_band_only: true,
            model: SingAlongModel::Legacy,
        }
    }
}

impl SingAlongConfig {
    pub fn current(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }

    pub fn set(cfg: Self, cx: &mut App) {
        cx.set_global(cfg);
    }

    pub fn effective_attenuation(&self) -> f32 {
        if self.enabled {
            self.attenuation.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"enabled\": {},\n  \"attenuation\": {:.3},\n  \"vocalBandOnly\": {},\n  \"model\": \"{}\"\n}}",
            self.enabled, self.attenuation, self.vocal_band_only, self.model.id()
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SingAlongDsp {
    sample_rate: f32,
    low_coeff: f32,
    high_coeff: f32,
    low_state: f32,
    high_state: f32,
}

impl Default for SingAlongDsp {
    fn default() -> Self {
        Self::new(44_100)
    }
}

impl SingAlongDsp {
    pub fn new(sample_rate_hz: u32) -> Self {
        let mut dsp = Self {
            sample_rate: sample_rate_hz.max(8_000) as f32,
            low_coeff: 0.0,
            high_coeff: 0.0,
            low_state: 0.0,
            high_state: 0.0,
        };
        dsp.recompute_coeffs();
        dsp
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: u32) {
        let next = sample_rate_hz.max(8_000) as f32;
        if (next - self.sample_rate).abs() > f32::EPSILON {
            self.sample_rate = next;
            self.recompute_coeffs();
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.low_state = 0.0;
        self.high_state = 0.0;
    }

    fn recompute_coeffs(&mut self) {
        self.low_coeff = (-2.0 * PI * LOW_CUT_HZ / self.sample_rate).exp();
        self.high_coeff = (-2.0 * PI * HIGH_CUT_HZ / self.sample_rate).exp();
    }

    #[inline]
    fn attenuate_mid(&mut self, mid: f32, keep: f32, vocal_band_only: bool) -> f32 {
        if vocal_band_only {
            self.low_state = self.low_coeff * self.low_state + (1.0 - self.low_coeff) * mid;
            self.high_state = self.high_coeff * self.high_state + (1.0 - self.high_coeff) * mid;
            let low = self.low_state;
            let high = mid - self.high_state;
            let vocal = mid - low - high;
            low + high + vocal * keep
        } else {
            mid * keep
        }
    }

    pub fn process_stereo_f32(&mut self, samples: &mut [f32], cfg: SingAlongConfig) {
        let amount = cfg.effective_attenuation();
        if amount <= 0.0001 {
            return;
        }
        let keep = 1.0 - amount;
        for frame in samples.chunks_exact_mut(2) {
            let l = frame[0];
            let r = frame[1];
            let mid = 0.5 * (l + r);
            let side = 0.5 * (l - r);
            let mid_out = self.attenuate_mid(mid, keep, cfg.vocal_band_only);
            frame[0] = (mid_out + side).clamp(-1.0, 1.0);
            frame[1] = (mid_out - side).clamp(-1.0, 1.0);
        }
    }

    pub fn process_interleaved_i16(&mut self, samples: &mut [i16], cfg: SingAlongConfig) {
        let amount = cfg.effective_attenuation();
        if amount <= 0.0001 {
            return;
        }
        let keep = 1.0 - amount;
        for frame in samples.chunks_exact_mut(2) {
            let l = frame[0] as f32 * PCM16_INV;
            let r = frame[1] as f32 * PCM16_INV;
            let mid = 0.5 * (l + r);
            let side = 0.5 * (l - r);
            let mid_out = self.attenuate_mid(mid, keep, cfg.vocal_band_only);
            frame[0] = ((mid_out + side).clamp(-1.0, 1.0) * 32767.0) as i16;
            frame[1] = ((mid_out - side).clamp(-1.0, 1.0) * 32767.0) as i16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_band_cancels_centered_mono_signal() {
        let mut dsp = SingAlongDsp::new(48_000);
        let mut buf = [0.5_f32, 0.5, -0.4, -0.4];
        dsp.process_stereo_f32(
            &mut buf,
            SingAlongConfig {
                enabled: true,
                attenuation: 1.0,
                vocal_band_only: false,
                model: SingAlongModel::Legacy,
            },
        );
        for s in buf {
            assert!(s.abs() < 1e-5, "expected silence, got {s}");
        }
    }

    #[test]
    fn preserves_hard_panned_stereo_signal() {
        let mut dsp = SingAlongDsp::new(48_000);
        let mut buf = [0.6_f32, -0.6, -0.3, 0.3];
        let orig = buf;
        dsp.process_stereo_f32(
            &mut buf,
            SingAlongConfig {
                enabled: true,
                attenuation: 1.0,
                vocal_band_only: false,
                model: SingAlongModel::Legacy,
            },
        );
        for (a, b) in buf.iter().zip(orig.iter()) {
            assert!((a - b).abs() < 1e-5);
        }
    }
}
