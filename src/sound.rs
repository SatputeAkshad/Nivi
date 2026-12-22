//! Three loops worked out from noise and sine waves, as WAV files in memory.

use std::f32::consts::TAU;

const RATE: usize = 22_050;
/// Long enough not to sound like a loop at once.
const SECONDS: usize = 16;
/// The end fades into the start over this many samples, so no click is heard.
const JOIN: usize = RATE / 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Rain,
    Lofi,
    Waves,
}

impl Sound {
    pub const ALL: [Sound; 3] = [Sound::Rain, Sound::Lofi, Sound::Waves];

    pub fn name(self) -> &'static str {
        match self {
            Sound::Rain => "Rain",
            Sound::Lofi => "Lofi keys",
            Sound::Waves => "Night waves",
        }
    }

    pub fn line(self) -> &'static str {
        match self {
            Sound::Rain => "Rain on the window. Tap again to stop.",
            Sound::Lofi => "Slow chords and vinyl. Tap again to stop.",
            Sound::Waves => "The tide coming in. Tap again to stop.",
        }
    }

    pub fn glyph(self) -> char {
        match self {
            Sound::Rain => '\u{EB42}',
            Sound::Lofi => '\u{E8D6}',
            Sound::Waves => '\u{E708}',
        }
    }
}

/// A small random number generator: the same sound every time.
struct Noise(u32);

impl Noise {
    /// Between -1 and 1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn samples(sound: Sound) -> Vec<f32> {
    // Fmaj7, Em7, Dm7, Cmaj7.
    const CHORDS: [[f32; 4]; 4] = [
        [174.61, 220.00, 261.63, 329.63],
        [164.81, 196.00, 246.94, 293.66],
        [146.83, 174.61, 220.00, 261.63],
        [130.81, 164.81, 196.00, 246.94],
    ];
    let mut noise = Noise(0x5EED_1234);
    let (mut soft, mut deep, mut tick) = (0.0f32, 0.0f32, 0.0f32);
    (0..RATE * SECONDS + JOIN)
        .map(|n| {
            let t = n as f32 / RATE as f32;
            let white = noise.next();
            soft += (white - soft) * 0.25;
            deep += (white - deep) * 0.02;
            match sound {
                Sound::Rain => {
                    if noise.next() > 0.9985 {
                        tick = noise.next() * 0.5;
                    }
                    tick *= 0.96;
                    soft * 0.28 + deep * 0.5 + tick * white.abs()
                }
                Sound::Lofi => {
                    let beat = 4.0;
                    let chord = CHORDS[(t / beat) as usize % 4];
                    let into = t % beat;
                    let swell = (into / 0.08).min(1.0) * (-into * 0.55).exp() * ((beat - into) / 0.2).min(1.0);
                    let keys: f32 = chord.iter().map(|f| (TAU * f * t).sin() + 0.25 * (TAU * 2.0 * f * t).sin()).sum();
                    if noise.next() > 0.9995 {
                        tick = noise.next() * 0.3;
                    }
                    tick *= 0.7;
                    keys * swell * 0.09 + tick + soft * 0.012
                }
                Sound::Waves => {
                    // Two swells in each loop.
                    let swell = 0.5 - 0.5 * (TAU * t / 8.0).cos();
                    deep * (0.6 + 2.2 * swell * swell) + soft * 0.10 * swell * swell
                }
            }
        })
        .collect()
}

/// A mono 16-bit WAV file that loops without a seam.
pub fn wave(sound: Sound) -> Vec<u8> {
    let mut s = samples(sound);
    let len = RATE * SECONDS;
    for i in 0..JOIN {
        let k = i as f32 / JOIN as f32;
        s[i] = s[i] * k + s[len + i] * (1.0 - k);
    }
    s.truncate(len);
    let bytes = (len * 2) as u32;
    let mut out = Vec::with_capacity(44 + len * 2);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // PCM
    out.extend(1u16.to_le_bytes()); // one channel
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for v in s {
        out.extend(((v.clamp(-1.0, 1.0) * 14_000.0) as i16).to_le_bytes());
    }
    out
}
