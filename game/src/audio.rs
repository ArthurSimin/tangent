//! Music and sounds, read from the player's own Geometry Dash folder.

use rodio::{OutputStream, OutputStreamBuilder, Sink, Source};
use std::{fs::File, path::Path, sync::Arc};

/// A song held in memory, so attempts restart instantly.
pub struct Song {
    channels: u16,
    rate: u32,
    samples: Arc<[f32]>,
    /// Size of the rings on rods, sixty times a second.
    beat: Vec<f32>,
}

impl Song {
    pub fn load(resources: &Path, file: &str) -> Result<Self, String> {
        let source = decode(resources, file)?;
        let (channels, rate) = (source.channels(), source.sample_rate());
        let samples: Vec<f32> = source.collect();
        let beat = beats(&loudness(&samples, rate as usize, channels as usize));
        Ok(Self { channels, rate, samples: samples.into(), beat })
    }

    pub fn beat(&self, time: f32) -> f32 {
        self.beat.get((time * 60.0) as usize).copied().unwrap_or(0.1)
    }
}

/// How loud the music is, sixty times a second; 1 is as loud as it gets.
fn loudness(samples: &[f32], rate: usize, channels: usize) -> Vec<f32> {
    /// Seconds of music that count toward each value.
    const WINDOW: f32 = 0.021;
    let window = ((rate as f32 * WINDOW) as usize * channels).max(1);
    let frames = samples.len() / channels.max(1) * 60 / rate.max(1);
    let mut loud: Vec<f32> = (0..frames)
        .map(|i| {
            let start = i * rate / 60 * channels;
            let part = &samples[start..(start + window).min(samples.len())];
            (part.iter().map(|s| s * s).sum::<f32>() / part.len().max(1) as f32).sqrt()
        })
        .collect();
    let mut sorted = loud.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let top = sorted.get(frames * 99 / 100).copied().unwrap_or(1.0).max(0.001);
    loud.iter_mut().for_each(|l| *l = (*l / top).min(1.0));
    loud
}

/// Ring sizes: they jump when the music suddenly gets louder, then shrink.
fn beats(loud: &[f32]) -> Vec<f32> {
    /// Ring size lost per value, and the fewest values between two jumps.
    const SHRINK: f32 = 0.054;
    const REST: u32 = 19;
    let (mut size, mut usual, mut since) = (0.1f32, 0.0f32, REST);
    loud.iter()
        .map(|&now| {
            size = (size - SHRINK).max(0.1);
            since += 1;
            if since > REST && now > usual * 1.1 && now > 0.3 {
                size = size.max(now);
                usual = now;
                since = 0;
            } else {
                usual = usual * 0.4 + now * 0.6;
            }
            size
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn rings_jump_on_a_beat_and_shrink() {
        let mut loud = [0.0; 31];
        loud[0] = 0.8;
        let beat = super::beats(&loud);
        assert_eq!(beat[0], 0.8);
        assert!(beat[5] < 0.8 && beat[5] > beat[10]);
        assert_eq!(beat[30], 0.1);
    }

    #[test]
    fn loudness_follows_the_samples() {
        let mut samples = vec![0.0f32; 48_000];
        samples[24_000..].fill(0.5);
        let loud = super::loudness(&samples, 48_000, 1);
        assert_eq!(loud.len(), 60);
        assert!(loud[10] == 0.0 && loud[40] == 1.0);
    }
}

/// Plays a song's shared samples without copying them.
struct Tape {
    channels: u16,
    rate: u32,
    samples: Arc<[f32]>,
    next: usize,
    again: bool,
}

impl Iterator for Tape {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.again && self.next >= self.samples.len() {
            self.next = 0;
        }
        let sample = self.samples.get(self.next).copied();
        self.next += 1;
        sample
    }
}

impl Source for Tape {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

fn decode(resources: &Path, file: &str) -> Result<rodio::Decoder<std::io::BufReader<File>>, String> {
    let path = resources.join(file);
    let bad = |e: String| format!("Couldn't read {}: {e}", path.display());
    let file = File::open(&path).map_err(|e| bad(e.to_string()))?;
    rodio::Decoder::try_from(file).map_err(|e| bad(e.to_string()))
}

pub struct Audio {
    stream: OutputStream,
    menu: Option<Sink>,
    song: Option<Sink>,
    /// Volumes of the music and of everything else, 0 to 1.
    music: f32,
    sound: f32,
}

impl Audio {
    pub fn open() -> Result<Self, String> {
        let mut stream =
            OutputStreamBuilder::open_default_stream().map_err(|e| e.to_string())?;
        stream.log_on_drop(false);
        Ok(Self { stream, menu: None, song: None, music: 1.0, sound: 1.0 })
    }

    pub fn set_volumes(&mut self, music: f32, sound: f32) {
        (self.music, self.sound) = (music, sound);
        for sink in [&self.menu, &self.song].into_iter().flatten() {
            sink.set_volume(music);
        }
    }

    pub fn menu_music(&mut self, resources: &Path) -> Result<(), String> {
        self.stop_song();
        if self.menu.is_none() {
            let sink = Sink::connect_new(self.stream.mixer());
            sink.set_volume(self.music);
            sink.append(decode(resources, "menuLoop.mp3")?.repeat_infinite());
            self.menu = Some(sink);
        }
        Ok(())
    }

    pub fn stop_menu(&mut self) {
        self.menu = None;
    }

    /// Plays a song once, or over and over.
    pub fn play_song(&mut self, song: &Song, again: bool) {
        let sink = Sink::connect_new(self.stream.mixer());
        sink.set_volume(self.music);
        sink.append(Tape {
            channels: song.channels,
            rate: song.rate,
            samples: song.samples.clone(),
            next: 0,
            again,
        });
        self.song = Some(sink);
    }

    pub fn pause_song(&self, paused: bool) {
        if let Some(song) = &self.song {
            if paused { song.pause() } else { song.play() }
        }
    }

    pub fn stop_song(&mut self) {
        self.song = None;
    }

    pub fn play_sound(&self, resources: &Path, file: &str) {
        match decode(resources, file) {
            Ok(sound) => {
                let sink = Sink::connect_new(self.stream.mixer());
                sink.set_volume(self.sound);
                sink.append(sound);
                sink.detach();
            }
            Err(e) => eprintln!("{e}"),
        }
    }
}
