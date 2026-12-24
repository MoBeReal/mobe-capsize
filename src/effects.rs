//! Sound playback, particle effects and the win cascade.

use crate::board::{Area, Board};
use crate::draw::{draw_card, draw_card_stamp, with_alpha, CARD_FACE, HIGHLIGHT};
use crate::sound::{self, Sfx, SONGS};
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;
use mobe_capsize::{Card, Rng};
use std::collections::HashMap;
use std::f32::consts::PI;

// ---------------------------------------------------------------------------
// Sound
// ---------------------------------------------------------------------------

/// How loud the music is at 100%, compared with the sound effects.
const MUSIC_LEVEL: f32 = 0.45;
/// Each song plays this many times through before the next one starts.
const SONG_REPEATS: f64 = 2.0;

pub struct Sounds {
    loaded: HashMap<Sfx, Sound>,
    last_played: HashMap<Sfx, f64>,
    songs: Vec<Option<Sound>>,
    #[cfg(not(target_arch = "wasm32"))]
    pending: Vec<(usize, std::sync::mpsc::Receiver<Vec<u8>>)>,
    playing: Option<(usize, f64)>, // which song, and when it started
    music_volume: f32,
    pub working: bool,
    pub status: String,
}

impl Sounds {
    /// Build every effect and the first song now; the other songs are made in the
    /// background. If something fails the game still runs, silently, and says why.
    pub async fn load() -> Sounds {
        let mut loaded = HashMap::new();
        let mut first_error: Option<String> = None;
        let all = Sfx::all();
        for &sfx in &all {
            match load_sound_from_bytes(&sound::wav(&sound::render(sfx))).await {
                Ok(s) => {
                    loaded.insert(sfx, s);
                }
                Err(e) => {
                    first_error.get_or_insert(format!("{:?}", e));
                }
            }
        }
        let mut songs: Vec<Option<Sound>> = (0..SONGS.len()).map(|_| None).collect();
        match load_sound_from_bytes(&sound::wav(&sound::render_music(0))).await {
            Ok(s) => songs[0] = Some(s),
            Err(e) => {
                first_error.get_or_insert(format!("{:?}", e));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let pending = (1..SONGS.len())
            .map(|track| {
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(sound::wav(&sound::render_music(track)));
                });
                (track, rx)
            })
            .collect();
        let working = first_error.is_none();
        let status = match &first_error {
            None => format!("All {} sound effects and the music loaded.", loaded.len()),
            Some(e) => format!("{} of {} sound effects loaded. Error: {}", loaded.len(), all.len(), e),
        };
        crate::settings::write_sound_check(&status);
        Sounds {
            loaded,
            last_played: HashMap::new(),
            songs,
            #[cfg(not(target_arch = "wasm32"))]
            pending,
            playing: None,
            music_volume: 1.0,
            working,
            status,
        }
    }

    pub fn play(&mut self, sfx: Sfx, volume: f32) {
        // Don't stack many copies of the same sound at once (e.g. a run of cards landing).
        let min_gap = match sfx {
            Sfx::Bounce => 0.09,
            Sfx::Deal => 0.02,
            _ => 0.03,
        };
        let now = get_time();
        if self.last_played.get(&sfx).is_some_and(|&t| now - t < min_gap) {
            return;
        }
        self.last_played.insert(sfx, now);
        if volume > 0.0 {
            if let Some(s) = self.loaded.get(&sfx) {
                play_sound(s, PlaySoundParams { looped: false, volume: (volume * 0.8).min(1.0) });
            }
        }
    }

    /// Play a sound at full volume, whatever the settings: for the sound check.
    pub fn play_test(&mut self) {
        if let Some(s) = self.loaded.get(&Sfx::Win) {
            play_sound(s, PlaySoundParams { looped: false, volume: 1.0 });
        }
    }

    /// Keep the music matching the settings: on or off, its volume, and moving on to
    /// the next song after a while. Call once per frame.
    pub async fn update_music(&mut self, on: bool, volume: f32) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut ready = Vec::new();
            self.pending.retain(|(track, rx)| match rx.try_recv() {
                Ok(bytes) => {
                    ready.push((*track, bytes));
                    false
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => true,
                Err(_) => false,
            });
            for (track, bytes) in ready {
                if let Ok(s) = load_sound_from_bytes(&bytes).await {
                    self.songs[track] = Some(s);
                }
            }
        }
        let on = on && volume > 0.0;
        let now = get_time();
        match self.playing {
            Some((track, started)) if on => {
                if (volume - self.music_volume).abs() > 0.001 {
                    if let Some(s) = &self.songs[track] {
                        set_sound_volume(s, volume * MUSIC_LEVEL);
                    }
                    self.music_volume = volume;
                }
                // Time for the next song (if it's ready)?
                let secs = sound::music_len(track) as f64 / sound::RATE as f64;
                if now - started > secs * SONG_REPEATS {
                    let next = (1..=SONGS.len())
                        .map(|k| (track + k) % SONGS.len())
                        .find(|&t| self.songs[t].is_some())
                        .unwrap_or(track);
                    if next != track {
                        if let Some(s) = &self.songs[track] {
                            stop_sound(s);
                        }
                        self.start_song(next, volume);
                    } else {
                        self.playing = Some((track, now));
                    }
                }
            }
            Some((track, _)) => {
                if let Some(s) = &self.songs[track] {
                    stop_sound(s);
                }
                self.playing = None;
            }
            None if on => {
                let first = (0..SONGS.len()).find(|&t| self.songs[t].is_some());
                if let Some(t) = first {
                    self.start_song(t, volume);
                }
            }
            None => {}
        }
    }

    fn start_song(&mut self, track: usize, volume: f32) {
        if let Some(s) = &self.songs[track] {
            play_sound(s, PlaySoundParams { looped: true, volume: volume * MUSIC_LEVEL });
            self.playing = Some((track, get_time()));
            self.music_volume = volume;
        }
    }
}

/// Something to happen at a set time: a sound, or a burst of particles.
#[derive(Clone, Copy, Debug)]
pub enum Effect {
    Sound(Sfx, f32), // effect and volume
    TestSound,       // the Stats panel's sound check: plays even when muted
    Sparkle(Area),
    Dust(Area),
    Splash(Vec2), // a boat going over
    Confetti,
}

/// How much sound and sparkle goes with a change on the table.
#[derive(Clone, Copy, PartialEq)]
pub enum Fx {
    Full,  // a normal move: sounds and particles
    Quiet, // undo, or cards sliding back: sounds only
    Deal,  // a light tap per card
}

// ---------------------------------------------------------------------------
// Particles: sparkles, dust, confetti
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Spark,
    Dust,
    Confetti,
}

pub struct Particle {
    pos: Vec2,
    vel: Vec2,
    age: f32,
    life: f32,
    size: f32,
    color: Color,
    look: Look,
    gravity: f32,
    drag: f32,
    angle: f32,
    spin: f32,
}

const MAX_PARTICLES: usize = 2500;

pub const CONFETTI_COLORS: [Color; 6] = [
    Color { r: 1.00, g: 0.84, b: 0.20, a: 1.0 },
    Color { r: 0.90, g: 0.20, b: 0.25, a: 1.0 },
    Color { r: 0.25, g: 0.55, b: 0.95, a: 1.0 },
    Color { r: 0.35, g: 0.85, b: 0.45, a: 1.0 },
    Color { r: 0.95, g: 0.45, b: 0.80, a: 1.0 },
    Color { r: 0.98, g: 0.98, b: 0.98, a: 1.0 },
];

pub struct Particles {
    list: Vec<Particle>,
    rng: Rng,
}

impl Particles {
    pub fn new(seed: u64) -> Particles {
        Particles { list: Vec::new(), rng: Rng::new(seed) }
    }

    /// A random number from `a` to `b`.
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        let unit = (self.rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
        a + (b - a) * unit
    }

    fn add(&mut self, p: Particle) {
        if self.list.len() < MAX_PARTICLES {
            self.list.push(p);
        }
    }

    fn base(pos: Vec2, vel: Vec2, life: f32, size: f32, color: Color, look: Look) -> Particle {
        Particle { pos, vel, age: 0.0, life, size, color, look, gravity: 0.0, drag: 0.0, angle: 0.0, spin: 0.0 }
    }

    /// Gold and white sparks bursting out of a card that reached its foundation.
    pub fn sparkle(&mut self, area: Area, ui: f32) {
        let centre = vec2(area.x + area.w / 2.0, area.y + area.h / 2.0);
        for _ in 0..22 {
            let p = vec2(area.x + self.range(0.0, area.w), area.y + self.range(0.0, area.h));
            let dir = p - centre;
            let len = dir.length().max(1.0);
            let speed = self.range(80.0, 260.0) * ui;
            let color = if self.range(0.0, 1.0) < 0.6 { HIGHLIGHT } else { CARD_FACE };
            let mut s = Self::base(
                p,
                dir * (speed / len),
                self.range(0.45, 0.85),
                self.range(5.0, 10.0) * ui,
                color,
                Look::Spark,
            );
            s.gravity = 120.0 * ui;
            s.drag = 2.0;
            self.add(s);
        }
    }

    /// A soft puff of dust along the bottom of cards that landed on a column.
    pub fn dust(&mut self, area: Area, ui: f32) {
        let centre_x = area.x + area.w / 2.0;
        for _ in 0..14 {
            let x = area.x + self.range(-0.05, 1.05) * area.w;
            let y = area.y + area.h - self.range(0.0, 6.0) * ui;
            let side = if x < centre_x { -1.0 } else { 1.0 };
            let vel = vec2(side * self.range(40.0, 150.0) * ui, -self.range(5.0, 45.0) * ui);
            let mut d =
                Self::base(vec2(x, y), vel, self.range(0.3, 0.5), self.range(5.0, 11.0) * ui, CARD_FACE, Look::Dust);
            d.drag = 5.0;
            self.add(d);
        }
    }

    /// Water thrown up by a boat going over.
    pub fn splash(&mut self, at: Vec2, ui: f32) {
        for i in 0..26 {
            let vel = vec2(self.range(-110.0, 110.0), -self.range(60.0, 230.0)) * ui;
            let color = if i % 3 == 0 { WHITE } else { Color::new(0.62, 0.88, 0.95, 1.0) };
            let mut d = Self::base(
                at + vec2(self.range(-14.0, 14.0) * ui, 0.0),
                vel,
                self.range(0.45, 0.8),
                self.range(5.0, 9.0) * ui,
                color,
                Look::Dust,
            );
            d.gravity = 520.0 * ui;
            d.drag = 0.6;
            self.add(d);
        }
    }

    /// Confetti shot up from the bottom corners, plus some falling from the top.
    pub fn confetti(&mut self, ui: f32) {
        let (sw, sh) = (screen_width(), screen_height());
        for i in 0..220 {
            let color = CONFETTI_COLORS[self.rng.below(CONFETTI_COLORS.len())];
            let (pos, vel) = if i < 160 {
                let left = i % 2 == 0;
                let x = if left { 0.0 } else { sw };
                let vx = self.range(220.0, 620.0) * ui * if left { 1.0 } else { -1.0 };
                (vec2(x, sh), vec2(vx, -self.range(650.0, 1150.0) * ui))
            } else {
                (
                    vec2(self.range(0.0, sw), -20.0 * ui),
                    vec2(self.range(-40.0, 40.0) * ui, self.range(50.0, 200.0) * ui),
                )
            };
            let mut c = Self::base(pos, vel, self.range(3.5, 5.5), self.range(7.0, 13.0) * ui, color, Look::Confetti);
            c.gravity = 520.0 * ui;
            c.drag = 1.2;
            c.angle = self.range(0.0, 2.0 * PI);
            c.spin = self.range(4.0, 10.0) * if self.range(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
            self.add(c);
        }
    }

    /// A tiny spark drifting up from the edge of a hinted card.
    pub fn shimmer(&mut self, area: Area, ui: f32) {
        let along = self.range(0.0, 2.0 * (area.w + area.h));
        let p = if along < area.w {
            vec2(area.x + along, area.y)
        } else if along < area.w + area.h {
            vec2(area.x + area.w, area.y + along - area.w)
        } else if along < 2.0 * area.w + area.h {
            vec2(area.x + along - area.w - area.h, area.y + area.h)
        } else {
            vec2(area.x, area.y + along - 2.0 * area.w - area.h)
        };
        let vel = vec2(self.range(-10.0, 10.0) * ui, -self.range(20.0, 60.0) * ui);
        let mut s = Self::base(p, vel, 0.6, self.range(3.0, 6.0) * ui, HIGHLIGHT, Look::Spark);
        s.gravity = -20.0 * ui;
        self.add(s);
    }

    /// One spark flying off from `pos`, for the Undo button's warning.
    pub fn spark(&mut self, pos: Vec2, vel: Vec2, color: Color, ui: f32) {
        let mut s = Self::base(pos, vel, self.range(0.45, 0.8), self.range(4.0, 7.5) * ui, color, Look::Spark);
        s.gravity = 90.0 * ui;
        s.drag = 2.5;
        self.add(s);
    }

    pub fn update(&mut self) {
        let dt = get_frame_time().min(1.0 / 30.0);
        let floor = screen_height() + 60.0;
        for p in &mut self.list {
            p.age += dt;
            p.vel.y += p.gravity * dt;
            p.vel *= (1.0 - p.drag * dt).max(0.0);
            if p.look == Look::Confetti {
                // Flutter: drift sideways as the piece tumbles.
                p.vel.x += (p.age * 3.0 + p.spin).sin() * 40.0 * dt;
            }
            p.angle += p.spin * dt;
            p.pos += p.vel * dt;
        }
        self.list.retain(|p| p.age < p.life && p.pos.y < floor);
    }

    pub fn draw(&self) {
        for p in &self.list {
            let t = p.age / p.life;
            match p.look {
                Look::Spark => {
                    let s = p.size * (1.0 - 0.7 * t);
                    let c = with_alpha(p.color, 1.0 - t);
                    draw_circle(p.pos.x, p.pos.y, s * 0.45, with_alpha(p.color, 0.35 * (1.0 - t)));
                    // A four-pointed star.
                    let (x, y, w) = (p.pos.x, p.pos.y, s * 0.22);
                    draw_triangle(vec2(x, y - s), vec2(x - w, y), vec2(x + w, y), c);
                    draw_triangle(vec2(x, y + s), vec2(x - w, y), vec2(x + w, y), c);
                    draw_triangle(vec2(x - s, y), vec2(x, y - w), vec2(x, y + w), c);
                    draw_triangle(vec2(x + s, y), vec2(x, y - w), vec2(x, y + w), c);
                }
                Look::Dust => {
                    draw_circle(p.pos.x, p.pos.y, p.size * (0.6 + 0.9 * t), with_alpha(p.color, 0.3 * (1.0 - t)));
                }
                Look::Confetti => {
                    // A small rectangle, turning, and squashed as if flipping over.
                    let alpha = ((1.0 - t) / 0.2).min(1.0);
                    let (hw, hh) = (p.size / 2.0, p.size * 0.28 * (p.angle * 1.3).cos().abs().max(0.15));
                    let (sin, cos) = p.angle.sin_cos();
                    let corner = |dx: f32, dy: f32| vec2(p.pos.x + dx * cos - dy * sin, p.pos.y + dx * sin + dy * cos);
                    let (a, b, c, d) = (corner(-hw, -hh), corner(hw, -hh), corner(hw, hh), corner(-hw, hh));
                    let color = with_alpha(p.color, alpha);
                    draw_triangle(a, b, c, color);
                    draw_triangle(a, c, d, color);
                }
            }
        }
    }
}

impl Particles {
    pub fn clear(&mut self) {
        self.list.clear();
    }
}

// ---------------------------------------------------------------------------
// Win cascade: cards jump off the finished piles and bounce away, leaving trails
// ---------------------------------------------------------------------------

struct Bouncer {
    card: Card,
    pos: Vec2,
    vel: Vec2,
}

/// The trails, painted onto a canvas that is kept from frame to frame. Each frame adds
/// only the cards' new positions, so the trails can grow without limit and drawing them
/// costs the same however long they get (as in the classic Windows celebration).
struct Trails {
    canvas: RenderTarget,
    camera: Camera2D,
    size: (f32, f32),
}

impl Trails {
    fn new(size: (f32, f32)) -> Trails {
        // One canvas pixel per screen pixel, also on scaled displays.
        let d = screen_dpi_scale();
        let canvas = render_target((size.0 * d).round().max(1.0) as u32, (size.1 * d).round().max(1.0) as u32);
        canvas.texture.set_filter(FilterMode::Linear);
        let mut camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, size.0, size.1));
        camera.render_target = Some(canvas.clone());
        set_camera(&camera);
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        set_default_camera();
        Trails { canvas, camera, size }
    }
}

pub struct Cascade {
    queue: Vec<(Card, Vec2)>, // next card to launch (and where from) is at the end
    flying: Vec<Bouncer>,
    trails: Option<Trails>,
    pub launched: std::collections::HashSet<(usize, u8)>,
    next_launch: f64,
    every: f64,
    rng: Rng,
}

impl Cascade {
    /// `cards` in launch order, each with the place it jumps from.
    pub fn new(mut cards: Vec<(Card, Vec2)>, seed: u64) -> Cascade {
        let every = (14.0 / cards.len().max(1) as f64).min(0.28);
        cards.reverse();
        Cascade {
            queue: cards,
            flying: Vec::new(),
            trails: None,
            launched: Default::default(),
            next_launch: 0.0,
            every,
            rng: Rng::new(seed),
        }
    }

    /// Move the cards; returns how many bounced this frame (for the sound).
    pub fn update(&mut self, b: &Board) -> usize {
        let now = get_time();
        let mut bounces = 0;
        if now >= self.next_launch {
            if let Some((card, from)) = self.queue.pop() {
                let side = if self.rng.below(2) == 0 { -1.0 } else { 1.0 };
                let vx = side * (120 + self.rng.below(260)) as f32 * b.ui;
                let vy = -(self.rng.below(380) as f32) * b.ui;
                self.launched.insert(card.key());
                self.flying.push(Bouncer { card: Card { face_up: true, ..card }, pos: from, vel: vec2(vx, vy) });
                self.next_launch = now + self.every;
            }
        }
        let dt = get_frame_time().min(1.0 / 30.0);
        let floor = screen_height() - b.ch;
        for f in &mut self.flying {
            f.vel.y += 1600.0 * b.ui * dt;
            f.pos += f.vel * dt;
            if f.pos.y > floor {
                f.pos.y = floor;
                if f.vel.y > 120.0 * b.ui {
                    bounces += 1;
                }
                f.vel.y = -f.vel.y * 0.72;
            }
        }
        self.paint_trails(b);
        let sw = screen_width();
        self.flying.retain(|f| f.pos.x + b.cw > 0.0 && f.pos.x < sw);
        bounces
    }

    pub fn finished(&self) -> bool {
        self.queue.is_empty() && self.flying.is_empty()
    }

    /// Add each flying card's outline at its new position to the trails.
    fn paint_trails(&mut self, b: &Board) {
        let size = (screen_width(), screen_height());
        // A new window size needs a new canvas; the old trails don't fit it.
        if self.trails.as_ref().is_none_or(|t| t.size != size) {
            self.trails = Some(Trails::new(size));
        }
        let Some(trails) = &self.trails else { return };
        if self.flying.is_empty() {
            return;
        }
        set_camera(&trails.camera);
        for f in &self.flying {
            draw_card_stamp(b, f.pos);
        }
        set_default_camera();
    }

    pub fn draw(&self, b: &Board) {
        if let Some(t) = &self.trails {
            // A canvas comes out upside down unless flipped when it's drawn.
            let params =
                DrawTextureParams { dest_size: Some(vec2(t.size.0, t.size.1)), flip_y: true, ..Default::default() };
            draw_texture_ex(&t.canvas.texture, 0.0, 0.0, WHITE, params);
        }
        for f in &self.flying {
            draw_card(b, &f.card, f.pos.x, f.pos.y);
        }
    }
}

pub enum CascadeState {
    NotStarted,
    Running(Box<Cascade>),
    Done,
}
