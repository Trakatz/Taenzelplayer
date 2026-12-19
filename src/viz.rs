//! Spektrum für den Visualizer: kleine FFT über die zuletzt gespielten Samples.

use crate::player::{Tap, RING};
use std::sync::atomic::Ordering::Relaxed;

const N: usize = 2048;

#[derive(Default)]
pub struct Viz {
    pub bars: Vec<f32>,
    pub peaks: Vec<f32>,
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        for k in 0..len / 2 {
            let (s, c) = (ang * k as f32).sin_cos();
            for i in (k..n).step_by(len) {
                let h = i + len / 2;
                let (tr, ti) = (re[h] * c - im[h] * s, re[h] * s + im[h] * c);
                re[h] = re[i] - tr;
                im[h] = im[i] - ti;
                re[i] += tr;
                im[i] += ti;
            }
        }
        len <<= 1;
    }
}

impl Viz {
    pub fn update(&mut self, tap: &Tap, n: usize, playing: bool, dt: f32) {
        let n = n.max(1);
        self.bars.resize(n, 0.0);
        self.peaks.resize(n, 0.0);
        let mut mags = [0f32; N / 2];
        if playing {
            let h = tap.head.load(Relaxed);
            let mut re: Vec<f32> = (0..N)
                .map(|i| {
                    let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
                    f32::from_bits(tap.ring[h.wrapping_sub(N).wrapping_add(i) % RING].load(Relaxed)) * w
                })
                .collect();
            let mut im = vec![0f32; N];
            fft(&mut re, &mut im);
            for (k, m) in mags.iter_mut().enumerate() {
                *m = re[k].hypot(im[k]) / (N as f32 / 4.0);
            }
        }
        // logarithmische Bänder, ca. 40 Hz - 15 kHz bei 44,1 kHz
        let (lo, hi) = (2.0f32, 700.0f32);
        let edge = |i: usize| lo * (hi / lo).powf(i as f32 / n as f32);
        for i in 0..n {
            let a = edge(i) as usize;
            let b = (edge(i + 1).ceil() as usize).max(a + 1).min(N / 2);
            let m = mags[a..b].iter().cloned().fold(0.0, f32::max);
            // Höhen etwas anheben, sonst ist rechts nie was los
            let db = 20.0 * (m + 1e-6).log10() + i as f32 / n as f32 * 14.0;
            let v = ((db + 52.0) / 52.0).clamp(0.0, 1.0);
            self.bars[i] = v.max(self.bars[i] - dt * 2.2);
            self.peaks[i] = self.bars[i].max(self.peaks[i] - dt * 0.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_finds_a_sine() {
        let mut re: Vec<f32> = (0..N).map(|i| (std::f32::consts::TAU * 64.0 * i as f32 / N as f32).sin()).collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        let m: Vec<f32> = (0..N / 2).map(|k| re[k].hypot(im[k])).collect();
        let max = m.iter().cloned().fold(0.0, f32::max);
        assert_eq!(m.iter().position(|x| *x == max), Some(64));
    }
}
