//! Sound effects, synthesized in code, so the game needs no sound files.
//!
//! Each effect is generated once when the game starts and turned into a small
//! WAV file in memory, which macroquad then plays. Everything here is plain
//! Rust with no macroquad, so it can be tested on its own.

use std::f32::consts::PI;

pub const RATE: f32 = 44_100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Click,     // a button
    Pick,      // picking a card up
    Place,     // cards landing on a column
    Deal,      // one card landing during the deal
    Flip,      // a card turning over
    Draw,      // the swish of drawing from the stock
    Chime(u8), // a card reaching its foundation; pitch rises from ace (1) to king (13)
    Bonk,      // a move that isn't allowed
    Hint,      // a hint appearing
    Win,       // the winning fanfare
    Bounce,    // a card bouncing in the win cascade
}

impl Sfx {
    pub fn all() -> Vec<Sfx> {
        let mut all = vec![
            Sfx::Click,
            Sfx::Pick,
            Sfx::Place,
            Sfx::Deal,
            Sfx::Flip,
            Sfx::Draw,
            Sfx::Bonk,
            Sfx::Hint,
            Sfx::Win,
            Sfx::Bounce,
        ];
        all.extend((1..=13).map(Sfx::Chime));
        all
    }
}

/// White noise from a small random generator (the same every run).
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0
    }
}

/// A one-pole low-pass filter: keeps the low frequencies, softens the highs.
#[derive(Default)]
struct LowPass {
    y: f32,
}

impl LowPass {
    fn run(&mut self, x: f32, cutoff: f32) -> f32 {
        let a = 1.0 - (-2.0 * PI * cutoff / RATE).exp();
        self.y += a * (x - self.y);
        self.y
    }
}

/// Volume envelope: rises over `attack` seconds, then fades at `decay` per second.
fn env(t: f32, attack: f32, decay: f32) -> f32 {
    let rise = if attack > 0.0 { (t / attack).min(1.0) } else { 1.0 };
    rise * (-t * decay).exp()
}

/// A bell-like note: a few overtones that fade at different speeds.
fn bell(freq: f32, t: f32, decay: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let w = 2.0 * PI * freq * t;
    let tone = w.sin() * (-t * decay).exp()
        + 0.35 * (2.0 * w).sin() * (-t * decay * 1.6).exp()
        + 0.12 * (3.01 * w).sin() * (-t * decay * 2.5).exp();
    tone * (t / 0.005).min(1.0)
}

/// A tone whose pitch glides from `start` down to `end`; `phase` carries over between samples.
fn glide(phase: &mut f32, t: f32, start: f32, end: f32, speed: f32) -> f32 {
    let f = end + (start - end) * (-t * speed).exp();
    *phase += 2.0 * PI * f / RATE;
    phase.sin()
}

/// The major scale, in semitones above C, for the foundation chimes.
const SCALE: [f32; 13] = [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0, 12.0, 14.0, 16.0, 17.0, 19.0, 21.0];
const C5: f32 = 523.25;

pub fn chime_freq(rank: u8) -> f32 {
    C5 * 2f32.powf(SCALE[(rank.clamp(1, 13) - 1) as usize] / 12.0)
}

/// Generate a sound effect as samples between -1 and 1.
pub fn render(sfx: Sfx) -> Vec<f32> {
    let mut noise = Noise(0x2545_F491_4F6C_DD1D);
    let mut lp = LowPass::default();
    let mut lp2 = LowPass::default();
    let mut lp3 = LowPass::default();
    let mut phase = 0.0f32;

    let (dur, peak): (f32, f32) = match sfx {
        Sfx::Click => (0.025, 0.25),
        Sfx::Pick => (0.05, 0.35),
        Sfx::Place => (0.12, 0.55),
        Sfx::Deal => (0.05, 0.30),
        Sfx::Flip => (0.06, 0.35),
        Sfx::Draw => (0.16, 0.35),
        Sfx::Chime(_) => (0.6, 0.30),
        Sfx::Bonk => (0.18, 0.50),
        Sfx::Hint => (0.45, 0.22),
        Sfx::Win => (1.6, 0.45),
        Sfx::Bounce => (0.07, 0.30),
    };
    let n = (dur * RATE) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE;
        let s = match sfx {
            // A bright, very short tick.
            Sfx::Click => {
                lp.run(noise.next(), 6000.0) * env(t, 0.0005, 300.0) * 0.6
                    + (2.0 * PI * 2400.0 * t).sin() * env(t, 0.0, 350.0) * 0.4
            }
            // A soft papery tick.
            Sfx::Pick => {
                lp.run(noise.next(), 3500.0) * env(t, 0.001, 120.0)
                    + (2.0 * PI * 1500.0 * t).sin() * env(t, 0.0, 160.0) * 0.3
            }
            // A low "thock": a falling tone plus a muffled tap.
            Sfx::Place => {
                glide(&mut phase, t, 240.0, 120.0, 35.0) * env(t, 0.002, 55.0)
                    + lp.run(noise.next(), 1200.0) * env(t, 0.001, 90.0) * 0.8
            }
            // A lighter tap, repeated quickly while dealing.
            Sfx::Deal => {
                lp.run(noise.next(), 2500.0) * env(t, 0.001, 140.0)
                    + (2.0 * PI * 700.0 * t).sin() * env(t, 0.0, 180.0) * 0.25
            }
            // A crisp snap: only the high part of the noise.
            Sfx::Flip => {
                let x = noise.next();
                let high = x - lp.run(x, 1800.0);
                lp3.run(lp2.run(high, 5000.0), 5000.0) * env(t, 0.002, 90.0)
            }
            // A swish: noise that gets brighter, swelling and fading.
            Sfx::Draw => {
                let cutoff = 900.0 + 3500.0 * (t / dur);
                lp.run(noise.next(), cutoff) * (PI * t / dur).sin().powi(2)
            }
            Sfx::Chime(rank) => bell(chime_freq(rank), t, 6.0),
            // A dull, low "bonk" that drops in pitch.
            Sfx::Bonk => {
                let s = glide(&mut phase, t, 160.0, 90.0, 25.0);
                (s + 0.25 * (2.0 * phase).sin()) * env(t, 0.002, 16.0) + noise.next() * env(t, 0.0, 200.0) * 0.1
            }
            // Two gentle high notes.
            Sfx::Hint => {
                let note = |t: f32, f: f32| if t < 0.0 { 0.0 } else { (2.0 * PI * f * t).sin() * env(t, 0.004, 12.0) };
                note(t, 1318.5) + note(t - 0.09, 1760.0)
            }
            // A rising arpeggio, C-E-G-C, the last note ringing longer.
            Sfx::Win => {
                bell(523.25, t, 5.0)
                    + bell(659.25, t - 0.11, 5.0)
                    + bell(783.99, t - 0.22, 5.0)
                    + bell(1046.5, t - 0.33, 2.5)
            }
            // A small soft thud.
            Sfx::Bounce => {
                glide(&mut phase, t, 200.0, 110.0, 50.0) * env(t, 0.001, 55.0)
                    + lp.run(noise.next(), 800.0) * env(t, 0.0, 120.0) * 0.4
            }
        };
        out.push(s);
    }
    finish(&mut out, peak);
    out
}

/// Scale to the wanted loudness and fade the last few milliseconds to avoid clicks.
fn finish(samples: &mut [f32], peak: f32) {
    let max = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if max > 0.0 {
        for s in samples.iter_mut() {
            *s *= peak / max;
        }
    }
    let fade = ((0.003 * RATE) as usize).min(samples.len());
    let len = samples.len();
    for i in 0..fade {
        samples[len - 1 - i] *= i as f32 / fade as f32;
    }
}

/// Package samples as a 16-bit mono WAV file.
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // format chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&(RATE as u32 * 2).to_le_bytes()); // bytes per second
    out.extend_from_slice(&2u16.to_le_bytes()); // bytes per sample
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

// ---------------------------------------------------------------------------
// Background music: a calm 16-bar loop in C major, about 50 seconds long.
//
// Electric piano chords, a soft bass, a bell-like melody and a quiet shaker,
// with a touch of echo. Every note is written into a circular buffer: a note
// that rings past the end continues at the start, so the loop has no seam.
// ---------------------------------------------------------------------------

/// One piece of background music, written out as data.
pub struct Song {
    #[allow(dead_code)] // used when exporting the music as files
    pub name: &'static str,
    pub bpm: f32,
    /// Each bar's chord: (bass note, chord notes), as MIDI note numbers (60 = middle C).
    /// The list repeats if the melody is longer.
    pub chords: &'static [(u8, [u8; 4])],
    /// The melody, bar by bar: (beat within the bar, MIDI note, length in beats).
    pub melody: &'static [&'static [(f32, u8, f32)]],
    /// When the chord is played in each bar: (beat, loudness).
    pub comp: &'static [(f32, f64)],
    /// Bass notes in each bar: (beat, semitones above the chord's bass note).
    pub bass: &'static [(f32, u8)],
}

pub const SONGS: [Song; 3] = [
    // "Afternoon": calm, in C major.
    Song {
        name: "Afternoon",
        bpm: 74.0,
        chords: &[
            (36, [52, 55, 59, 62]), // C major 9
            (45, [48, 52, 55, 59]), // A minor 9
            (41, [52, 57, 60, 64]), // F major 7
            (43, [50, 55, 59, 64]), // G6
            (40, [50, 55, 59, 62]), // E minor 7
            (45, [48, 52, 55, 60]), // A minor 7
            (38, [48, 53, 57, 60]), // D minor 7
            (43, [50, 53, 55, 60]), // G suspended
        ],
        melody: &[
            &[(0.0, 76, 1.5), (1.5, 79, 0.5), (2.0, 83, 1.0), (3.0, 81, 1.0)],
            &[(0.0, 79, 2.0), (2.5, 76, 0.5), (3.0, 72, 1.0)],
            &[(0.0, 76, 1.0), (1.0, 77, 0.5), (1.5, 81, 1.5), (3.0, 84, 1.0)],
            &[(0.0, 83, 2.0), (2.0, 79, 1.0), (3.0, 76, 1.0)],
            &[(0.0, 74, 1.0), (1.0, 79, 1.0), (2.0, 83, 1.5), (3.5, 81, 0.5)],
            &[(0.0, 79, 1.5), (1.5, 76, 0.5), (2.0, 72, 2.0)],
            &[(0.0, 77, 1.0), (1.0, 81, 1.0), (2.0, 84, 1.0), (3.0, 81, 1.0)],
            &[(0.0, 79, 3.0)],
            &[(0.0, 88, 1.0), (1.0, 86, 0.5), (1.5, 83, 1.5), (3.0, 79, 1.0)],
            &[(0.0, 81, 1.5), (1.5, 79, 0.5), (2.0, 76, 2.0)],
            &[(0.0, 84, 1.0), (1.0, 81, 1.0), (2.0, 77, 1.0), (3.0, 76, 1.0)],
            &[(0.0, 74, 1.5), (1.5, 76, 0.5), (2.0, 79, 2.0)],
            &[(0.0, 83, 1.0), (1.0, 81, 0.5), (1.5, 79, 1.0), (2.5, 74, 1.5)],
            &[(0.0, 76, 1.0), (1.0, 79, 1.0), (2.0, 81, 2.0)],
            &[(0.0, 77, 1.5), (1.5, 76, 0.5), (2.0, 74, 2.0)],
            &[(0.0, 72, 1.0), (2.0, 74, 2.0)],
        ],
        comp: &[(0.0, 1.0), (1.5, 0.5), (3.0, 0.4)],
        bass: &[(0.0, 0), (2.0, 7)],
    },
    // "Evening": slower and warmer, in F major.
    Song {
        name: "Evening",
        bpm: 66.0,
        chords: &[
            (41, [53, 57, 60, 64]), // F major 7
            (38, [53, 57, 60, 64]), // D minor 9
            (46, [53, 57, 58, 62]), // B-flat major 7
            (36, [53, 55, 58, 60]), // C7 suspended
            (45, [52, 55, 57, 60]), // A minor 7
            (38, [50, 53, 57, 60]), // D minor 7
            (43, [50, 53, 55, 58]), // G minor 7
            (36, [52, 55, 58, 62]), // C9
        ],
        melody: &[
            &[(0.0, 81, 1.5), (1.5, 79, 0.5), (2.0, 77, 2.0)],
            &[(0.5, 74, 1.0), (1.5, 77, 1.0), (2.5, 81, 1.5)],
            &[(0.0, 81, 1.0), (1.0, 77, 1.0), (2.0, 74, 2.0)],
            &[(0.0, 79, 3.0)],
            &[(0.0, 76, 1.0), (1.0, 79, 1.0), (2.0, 84, 1.5), (3.5, 81, 0.5)],
            &[(0.0, 81, 2.0), (2.0, 77, 1.0), (3.0, 74, 1.0)],
            &[(0.0, 74, 1.0), (1.0, 77, 1.0), (2.0, 79, 1.0), (3.0, 82, 1.0)],
            &[(0.0, 81, 1.5), (1.5, 79, 2.5)],
            &[(0.0, 84, 1.0), (1.0, 81, 1.0), (2.0, 79, 1.0), (3.0, 77, 1.0)],
            &[(0.0, 77, 1.5), (1.5, 76, 0.5), (2.0, 74, 2.0)],
            &[(0.0, 74, 1.0), (1.0, 77, 1.0), (2.0, 81, 2.0)],
            &[(0.0, 79, 1.0), (1.0, 77, 1.0), (2.0, 79, 2.0)],
            &[(0.0, 81, 1.0), (1.0, 84, 1.0), (2.0, 88, 1.5), (3.5, 86, 0.5)],
            &[(0.0, 84, 2.0), (2.0, 81, 2.0)],
            &[(0.0, 79, 1.0), (1.0, 77, 1.0), (2.0, 74, 2.0)],
            &[(0.0, 76, 2.0), (2.0, 79, 2.0)],
        ],
        comp: &[(0.0, 1.0), (2.0, 0.55)],
        bass: &[(0.0, 0), (2.5, 7)],
    },
    // "Morning": brighter and livelier, in G major.
    Song {
        name: "Morning",
        bpm: 84.0,
        chords: &[
            (43, [54, 57, 59, 62]), // G major 9
            (40, [54, 55, 59, 62]), // E minor 9
            (36, [52, 55, 59, 62]), // C major 9
            (38, [54, 57, 59, 62]), // D6
            (47, [50, 54, 57, 59]), // B minor 7
            (40, [50, 55, 59, 62]), // E minor 7
            (45, [52, 55, 57, 60]), // A minor 7
            (38, [55, 57, 60, 62]), // D7 suspended
        ],
        melody: &[
            &[(0.0, 83, 1.0), (1.0, 86, 1.0), (2.0, 88, 1.0), (3.0, 86, 1.0)],
            &[(0.0, 83, 1.5), (1.5, 81, 0.5), (2.0, 79, 2.0)],
            &[(0.0, 76, 1.0), (1.0, 79, 1.0), (2.0, 83, 1.0), (3.0, 81, 1.0)],
            &[(0.0, 81, 2.0), (2.5, 78, 1.5)],
            &[(0.0, 74, 1.0), (1.0, 78, 1.0), (2.0, 81, 1.0), (3.0, 83, 1.0)],
            &[(0.0, 86, 2.0), (2.0, 83, 1.0), (3.0, 79, 1.0)],
            &[(0.0, 81, 1.0), (1.0, 79, 1.0), (2.0, 76, 1.0), (3.0, 79, 1.0)],
            &[(0.0, 81, 3.0)],
            &[(0.0, 86, 1.0), (1.0, 88, 1.0), (2.0, 91, 1.5), (3.5, 88, 0.5)],
            &[(0.0, 86, 1.0), (1.0, 83, 1.0), (2.0, 79, 2.0)],
            &[(0.0, 88, 1.0), (1.0, 86, 1.0), (2.0, 83, 1.0), (3.0, 79, 1.0)],
            &[(0.0, 81, 1.0), (1.0, 83, 1.0), (2.0, 86, 2.0)],
            &[(0.0, 83, 1.5), (1.5, 81, 0.5), (2.0, 78, 2.0)],
            &[(0.0, 79, 1.0), (1.0, 83, 1.0), (2.0, 86, 1.0), (3.0, 83, 1.0)],
            &[(0.0, 84, 1.0), (1.0, 83, 1.0), (2.0, 81, 2.0)],
            &[(0.0, 79, 1.0), (1.0, 81, 1.0), (2.0, 74, 2.0)],
        ],
        comp: &[(0.0, 1.0), (1.5, 0.5), (2.5, 0.45), (3.5, 0.35)],
        bass: &[(0.0, 0), (2.0, 7), (3.5, 12)],
    },
];

pub fn midi_freq(note: u8) -> f64 {
    440.0 * 2f64.powf((note as f64 - 69.0) / 12.0)
}

/// Length of a song's loop in samples.
pub fn music_len(track: usize) -> usize {
    let song = &SONGS[track % SONGS.len()];
    let beats = song.melody.len() as f64 * 4.0;
    (beats * 60.0 / song.bpm as f64 * RATE as f64).round() as usize
}

/// One partial (overtone) of a note: frequency multiple, level, fade per second.
type Partial = (f64, f64, f64);

/// Add a note into a looping buffer, wrapping past the end.
/// `hold` is how long it sounds before being let go; after that it fades at `release` per second.
#[allow(clippy::too_many_arguments)]
fn add_note(
    buf: &mut [f32],
    start: usize,
    freq: f64,
    partials: &[Partial],
    attack: f64,
    hold: f64,
    release: f64,
    length: f64,
    gain: f64,
) {
    let len = buf.len();
    let n = (length * RATE as f64) as usize;
    let attack_n = (attack * RATE as f64).max(1.0);
    let hold_n = (hold * RATE as f64) as usize;
    let release_step = (-release / RATE as f64).exp();
    for &(mult, level, decay) in partials {
        // A rotating phasor is much faster than calling sin() for every sample.
        let w = 2.0 * std::f64::consts::PI * freq * mult / RATE as f64;
        if freq * mult > 0.45 * RATE as f64 {
            continue; // above what the sample rate can carry
        }
        let (step_c, step_s) = (w.cos(), w.sin());
        let (mut c, mut s) = (1.0f64, 0.0f64);
        let decay_step = (-decay / RATE as f64).exp();
        let mut amp = level * gain;
        let mut released = 1.0f64;
        for k in 0..n {
            let rise = ((k as f64 + 1.0) / attack_n).min(1.0);
            buf[(start + k) % len] += (s * amp * rise * released) as f32;
            let nc = c * step_c - s * step_s;
            s = s * step_c + c * step_s;
            c = nc;
            amp *= decay_step;
            if k >= hold_n {
                released *= release_step;
            }
        }
    }
}

/// Render one song as a seamless loop.
pub fn render_music(track: usize) -> Vec<f32> {
    let song = &SONGS[track % SONGS.len()];
    let bars = song.melody.len();
    let len = music_len(track);
    let beat = len as f64 / (bars as f64 * 4.0); // samples per beat
    let at = |bar: usize, b: f64| ((bar as f64 * 4.0 + b) * beat).round() as usize;
    let secs_per_beat = 60.0 / song.bpm as f64;
    let mut wet = vec![0.0f32; len]; // chords and melody: these get the echo
    let mut dry = vec![0.0f32; len]; // bass and shaker: kept clean
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    let mut vary = Noise(0xD1B5_4A32_D192_ED03); // small velocity changes, so it sounds played

    let epiano: [Partial; 3] = [(1.0, 1.0, 1.1), (2.0, 0.25, 4.0), (3.98, 0.08, 9.0)];
    let bass: [Partial; 2] = [(1.0, 1.0, 1.5), (2.0, 0.4, 2.5)];
    let bell: [Partial; 3] = [(1.0, 1.0, 1.4), (2.0, 0.18, 3.0), (3.0, 0.05, 5.0)];

    for bar in 0..bars {
        let (root, chord) = song.chords[bar % song.chords.len()];
        for &(b, vel) in song.comp {
            for (i, &note) in chord.iter().enumerate() {
                let v = vel * (1.0 + 0.1 * vary.next() as f64);
                // Spread the notes a few milliseconds apart, like a hand on the keys.
                let start = at(bar, b as f64) + i * (0.006 * RATE as f64) as usize;
                add_note(&mut wet, start, midi_freq(note), &epiano, 0.008, 2.0 * secs_per_beat, 3.0, 3.0, 0.16 * v);
            }
        }
        for &(b, up) in song.bass {
            let v = 1.0 + 0.08 * vary.next() as f64;
            add_note(
                &mut dry,
                at(bar, b as f64),
                midi_freq(root + up),
                &bass,
                0.012,
                1.8 * secs_per_beat,
                6.0,
                2.2,
                0.32 * v,
            );
        }
        // Melody.
        for &(b, note, beats) in song.melody[bar] {
            let v = 1.0 + 0.1 * vary.next() as f64;
            add_note(
                &mut wet,
                at(bar, b as f64),
                midi_freq(note),
                &bell,
                0.02,
                beats as f64 * secs_per_beat,
                5.0,
                beats as f64 * secs_per_beat + 1.2,
                0.2 * v,
            );
        }
        // A quiet shaker on the off-beats.
        for k in 0..4 {
            let start = at(bar, k as f64 + 0.5);
            let mut lp = LowPass::default();
            let n = (0.05 * RATE) as usize;
            let level = if k % 2 == 1 { 0.045 } else { 0.03 };
            for j in 0..n {
                let x = noise.next();
                let high = x - lp.run(x, 4000.0);
                dry[(start + j) % len] += high * level * env(j as f32 / RATE, 0.004, 70.0);
            }
        }
    }

    // Soft tremolo on the piano: a whole number of wobbles per loop, so it stays seamless.
    let loop_secs = len as f64 / RATE as f64;
    let wobbles = (4.5 * loop_secs).round();
    for (i, s) in wet.iter_mut().enumerate() {
        *s *= (1.0 + 0.1 * (2.0 * std::f64::consts::PI * wobbles * i as f64 / len as f64).sin()) as f32;
    }

    // Echo of three-quarters of a beat. Run over the loop twice so the echoes wrap around too.
    let delay = (0.75 * beat).round() as usize;
    let mut line = vec![0.0f32; delay];
    let mut echoed = vec![0.0f32; len];
    for pass in 0..2 {
        for i in 0..len {
            let d = line[i % delay];
            let x = wet[i];
            line[i % delay] = x + d * 0.35;
            if pass == 1 {
                echoed[i] = x + d * 0.3;
            }
        }
        // Keep the delay line aligned with the loop position for the second pass.
        line.rotate_left(len % delay);
    }

    // Mix, warm up the top end (also run twice so the filter wraps), and set the level.
    let mut out: Vec<f32> = (0..len).map(|i| echoed[i] + dry[i]).collect();
    let mut lp = LowPass::default();
    for pass in 0..2 {
        for s in out.iter_mut() {
            let y = lp.run(*s, 6000.0);
            if pass == 1 {
                *s = y;
            }
        }
    }
    let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 0.0 {
        for s in out.iter_mut() {
            *s *= 0.5 / peak;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_sane() {
        for sfx in Sfx::all() {
            let s = render(sfx);
            assert!(!s.is_empty(), "{:?} is empty", sfx);
            assert!(s.iter().all(|v| v.is_finite()), "{:?} has bad samples", sfx);
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.1 && peak <= 0.6, "{:?} peak {}", sfx, peak);
            assert!(s.last().unwrap().abs() < 1e-3, "{:?} ends with a click", sfx);
            assert!(s.len() as f32 / RATE <= 1.7, "{:?} is too long", sfx);
        }
    }

    #[test]
    fn wav_header_is_valid() {
        let bytes = wav(&render(Sfx::Pick));
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(&bytes[36..40], b"data");
        let data_len = u32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize;
        assert_eq!(bytes.len(), 44 + data_len);
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 44_100);
    }

    /// Estimate pitch by counting zero crossings.
    fn pitch(samples: &[f32]) -> f32 {
        let part = &samples[..(0.2 * RATE) as usize];
        let crossings = part.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
        crossings as f32 / 2.0 / 0.2
    }

    #[test]
    fn chimes_rise_from_ace_to_king() {
        let pitches: Vec<f32> = (1..=13).map(|r| pitch(&render(Sfx::Chime(r)))).collect();
        assert!(pitches.windows(2).all(|w| w[1] > w[0]), "{:?}", pitches);
        assert!((pitches[0] - 523.0).abs() < 15.0, "ace should be about C5: {}", pitches[0]);
    }

    #[test]
    fn music_loops_are_seamless_and_steady() {
        for track in 0..SONGS.len() {
            check_song(track);
        }
    }

    fn check_song(track: usize) {
        let m = render_music(track);
        assert_eq!(m.len(), music_len(track));
        let song = &SONGS[track];
        let secs = m.len() as f32 / RATE;
        assert!((secs - song.melody.len() as f32 * 4.0 * 60.0 / song.bpm).abs() < 0.01, "length {}", secs);
        assert!(m.iter().all(|v| v.is_finite()));
        let peak = m.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!((peak - 0.5).abs() < 1e-3);
        // The jump from the last sample back to the first is no bigger than ordinary steps.
        let biggest_step = m.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        let seam = (m[0] - m[m.len() - 1]).abs();
        assert!(seam <= biggest_step, "seam {} vs biggest step {}", seam, biggest_step);
        // Every bar has sound in it (no silent gaps).
        let bars = song.melody.len();
        let bar = m.len() / bars;
        for b in 0..bars {
            let part = &m[b * bar..(b + 1) * bar];
            let rms = (part.iter().map(|v| v * v).sum::<f32>() / part.len() as f32).sqrt();
            assert!(rms > 0.03, "bar {} is too quiet: {}", b + 1, rms);
        }
    }

    /// Writes every sound as a .wav file, to listen to or inspect:
    /// SOUND_DUMP=some/folder cargo test dump_sounds -- --ignored
    #[test]
    #[ignore]
    fn dump_sounds() {
        let dir = std::env::var("SOUND_DUMP").unwrap_or_else(|_| "sounds".into());
        std::fs::create_dir_all(&dir).unwrap();
        for sfx in Sfx::all() {
            let name = format!("{:?}", sfx).replace(['(', ')'], "");
            std::fs::write(format!("{}/{}.wav", dir, name), wav(&render(sfx))).unwrap();
        }
        for (i, song) in SONGS.iter().enumerate() {
            std::fs::write(format!("{}/Music {}.wav", dir, song.name), wav(&render_music(i))).unwrap();
        }
    }
}
