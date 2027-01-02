//! Music and sounds, read from the player's own Geometry Dash folder.

use rodio::{OutputStream, OutputStreamBuilder, Sink, Source};
use std::{fs::File, path::Path, sync::Arc, time::Duration};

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
        let beat = beats(&peaks(&samples, rate as usize, channels as usize));
        Ok(Self { channels, rate, samples: samples.into(), beat })
    }

    pub fn beat(&self, time: f32) -> f32 {
        self.beat.get((time * 60.0) as usize).copied().unwrap_or(0.07)
    }
}

/// The highest peak of the music just after each moment, sixty times a second.
fn peaks(samples: &[f32], rate: usize, channels: usize) -> Vec<f32> {
    /// Seconds of music that count toward each value.
    const WINDOW: f32 = 0.0116;
    let window = ((rate as f32 * WINDOW) as usize * channels).max(1);
    let frames = samples.len() / channels.max(1) * 60 / rate.max(1);
    (0..frames)
        .map(|i| {
            let start = i * rate / 60 * channels;
            let part = &samples[start..(start + window).min(samples.len())];
            part.iter().fold(0.0, |most, s| s.abs().max(most))
        })
        .collect()
}

/// Ring sizes: every beat makes them swell to the same size, however loud it
/// is, and then they shrink. Fitted to recordings of Jumper and Time Machine;
/// the original's highest jumps, in loud parts, are left out.
fn beats(peaks: &[f32]) -> Vec<f32> {
    const SMALL: f32 = 0.07;
    const LARGE: f32 = 0.7;
    const SWELL: f32 = 0.217;
    const SHRINK: f32 = 0.051;
    /// Values the rings lag behind: they follow what is heard, not what is read.
    const LATE: usize = 5;
    let (mut size, mut usual, mut average, mut since, mut growing) = (SMALL, 0.0f32, 0.0f32, 99, false);
    let sizes = peaks.iter().map(|&now| {
        since += 1;
        average += (now - average) * 0.003;
        // The fewest values between two beats; more while it's loud.
        let rest = if average > 0.62 { 20 } else { 13 };
        if since > rest && now > usual * 1.14 + 0.017 && now > 0.245 {
            (usual, since, growing) = (now, 0, true);
        } else {
            usual = usual * 0.6 + now * 0.4;
        }
        size = if growing { (size + SWELL).min(LARGE) } else { (size - SHRINK).max(SMALL) };
        growing &= size < LARGE;
        size
    });
    std::iter::repeat_n(SMALL, LATE).chain(sizes).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn rings_swell_the_same_for_every_beat() {
        for loud in [0.4, 0.9] {
            let mut peaks = [0.0; 41];
            peaks[0] = loud;
            let beat = super::beats(&peaks);
            let most = beat.iter().copied().fold(0.0, f32::max);
            assert_eq!(most, 0.7);
            assert!(beat[12] < 0.7 && beat[12] > beat[16]);
            assert_eq!(beat[40], 0.07);
        }
    }

    #[test]
    fn peaks_follow_the_samples() {
        let mut samples = vec![0.0f32; 48_000];
        samples[24_000..].fill(-0.5);
        let peaks = super::peaks(&samples, 48_000, 1);
        assert_eq!(peaks.len(), 60);
        assert!(peaks[10] == 0.0 && peaks[40] == 0.5);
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
    /// What plays over and over outside of levels, and its file.
    menu: Option<(&'static str, Sink)>,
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
        for sink in self.menu.iter().map(|m| &m.1).chain(&self.song) {
            sink.set_volume(music);
        }
    }

    /// Plays a file until something else is played. After something else, it
    /// fades in over a number of seconds.
    pub fn menu_music(&mut self, resources: &Path, file: &'static str, fade: f32) -> Result<(), String> {
        self.stop_song();
        if self.menu.as_ref().is_none_or(|m| m.0 != file) {
            let fade = if self.menu.take().is_some() { fade } else { 0.0 };
            let sink = Sink::connect_new(self.stream.mixer());
            sink.set_volume(self.music);
            let music = decode(resources, file)?.repeat_infinite();
            // A fade of no length at all isn't allowed.
            sink.append(music.fade_in(Duration::from_secs_f32(fade.max(0.001))));
            self.menu = Some((file, sink));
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
        self.play_sound_at(resources, file, 1.0);
    }

    /// The same, but quieter.
    pub fn play_sound_at(&self, resources: &Path, file: &str, volume: f32) {
        match decode(resources, file) {
            Ok(sound) => {
                let sink = Sink::connect_new(self.stream.mixer());
                sink.set_volume(self.sound * volume);
                sink.append(sound);
                sink.detach();
            }
            Err(e) => eprintln!("{e}"),
        }
    }
}
