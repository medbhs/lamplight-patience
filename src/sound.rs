//! Short synthesised sounds, played through the desktop's own command-line player.

use std::path::PathBuf;
use std::process::{Command, Stdio};

const RATE: f32 = 22050.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    Deal,
    Lift,
    Place,
    Refuse,
    Home,
    Hint,
    Win,
}

const ALL: [Sound; 7] = [Sound::Deal, Sound::Lift, Sound::Place, Sound::Refuse, Sound::Home, Sound::Hint, Sound::Win];

pub struct Player {
    program: Option<&'static str>,
    folder: PathBuf,
}

impl Player {
    pub fn new(folder: PathBuf) -> Self {
        let program = ["pw-play", "paplay", "aplay"].into_iter().find(|name| {
            std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(name).is_file()))
        });
        let written = std::fs::create_dir_all(&folder).is_ok()
            && ALL.iter().all(|&s| std::fs::write(folder.join(format!("{s:?}.wav")), wav(&samples(s))).is_ok());
        Player { program: program.filter(|_| written), folder }
    }

    pub fn available(&self) -> bool {
        self.program.is_some()
    }

    pub fn play(&self, sound: Sound) {
        let Some(program) = self.program else { return };
        let child = Command::new(program)
            .arg(self.folder.join(format!("{sound:?}.wav")))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Ok(mut child) = child {
            // Collect the finished process without holding up the game.
            std::thread::spawn(move || child.wait());
        }
    }
}

/// Paper sliding: noise through a low-pass filter with a soft start and end.
fn brush(seconds: f32, smooth: f32, level: f32) -> Vec<f32> {
    let mut rng = crate::cards::Rng::new(7);
    let count = (seconds * RATE) as usize;
    let mut low = 0.0;
    (0..count)
        .map(|i| {
            let noise = rng.below(20001) as f32 / 10000.0 - 1.0;
            low += (noise - low) * smooth;
            low * level * (std::f32::consts::PI * i as f32 / count as f32).sin().powi(2)
        })
        .collect()
}

/// Bell-like notes given as (start, frequency, length).
fn notes(list: &[(f32, f32, f32)], level: f32) -> Vec<f32> {
    let end = list.iter().map(|n| n.0 + n.2).fold(0.0, f32::max);
    let mut out = vec![0.0; (end * RATE) as usize];
    for &(start, pitch, length) in list {
        let first = (start * RATE) as usize;
        for (i, sample) in out[first..].iter_mut().take((length * RATE) as usize).enumerate() {
            let t = i as f32 / RATE;
            let wave = |k: f32| (std::f32::consts::TAU * pitch * k * t).sin();
            let envelope = (t * 300.0).min(1.0) * (-5.0 * t / length).exp() * (1.0 - t / length);
            *sample += level * envelope * (wave(1.0) + 0.3 * wave(2.76) + 0.12 * wave(5.4));
        }
    }
    out
}

fn samples(sound: Sound) -> Vec<f32> {
    match sound {
        Sound::Deal => brush(0.13, 0.35, 0.8),
        Sound::Lift => brush(0.07, 0.5, 0.4),
        Sound::Place => {
            let mut out = notes(&[(0.0, 150.0, 0.09)], 0.4);
            out.iter_mut().zip(brush(0.05, 0.6, 0.5)).for_each(|(a, b)| *a += b);
            out
        }
        Sound::Refuse => notes(&[(0.0, 196.0, 0.12), (0.09, 165.0, 0.16)], 0.3),
        Sound::Home => notes(&[(0.0, 587.0, 0.35), (0.06, 880.0, 0.45)], 0.22),
        Sound::Hint => notes(&[(0.0, 740.0, 0.4)], 0.2),
        Sound::Win => notes(
            &[
                (0.0, 294.0, 1.2),
                (0.16, 440.0, 1.2),
                (0.32, 494.0, 1.2),
                (0.5, 659.0, 1.4),
                (0.74, 740.0, 1.4),
                (1.05, 988.0, 2.0),
                (1.05, 587.0, 2.0),
            ],
            0.18,
        ),
    }
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let rate = RATE as u32;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for s in samples {
        out.extend(((s.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_audible_and_do_not_clip() {
        for sound in ALL {
            let peak = samples(sound).iter().fold(0.0f32, |a, s| a.max(s.abs()));
            assert!((0.05..1.0).contains(&peak), "{sound:?} peaks at {peak}");
            assert_eq!(&wav(&samples(sound))[..4], b"RIFF");
        }
    }
}
