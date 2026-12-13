//! Fun: ten effects, drawn locally (the Settings → Fun page).
//!
//! Two hook points only: the avatar funnel (`ui::paint_avatar`) and one overlay
//! layer above the app. An effect that reached into the message list, the member
//! list and the settings page would be ten chances to break the layout, and these
//! are none. With everything off, `any()` is false and neither hook does anything.
//!
//! They are meant to be *seen*, so each one moves: the particles have weight,
//! twinkle and sway, the light follows the cursor, and the colours keep cycling.

use crate::paths;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2, vec2};
use std::path::PathBuf;

/// One effect. `key` is what the save file stores, so an effect can be added later
/// without moving the others around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feature {
    pub key: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    /// Where to look once it is on.
    pub where_to: &'static str,
}

pub const FEATURES: [Feature; 11] = [
    Feature { key: "sparkles", title: "Cursor sparkles", desc: "The pointer drags a trail of stars and glints behind it, each one shrinking as it fades.", where_to: "Move the mouse, slowly, then fast." },
    Feature { key: "glow", title: "Cursor light", desc: "A soft coloured light rides under the pointer and follows it everywhere.", where_to: "Look at what's under your cursor." },
    Feature { key: "snow", title: "Snowing", desc: "Snow falls from the top of the window to the bottom, each flake drifting and spinning as it goes, and it piles up along the bottom edge.", where_to: "Look up. It keeps falling." },
    Feature { key: "rain", title: "Emoji rain", desc: "Emoji fall the height of the window, each drifting sideways as it goes.", where_to: "Watch the middle of the screen." },
    Feature { key: "confetti", title: "Confetti on send", desc: "A throw of paper every time you send a message: it flies up, catches weight and tumbles out.", where_to: "Say something in any chat." },
    Feature { key: "stars", title: "Shooting stars", desc: "Every second or so a streak crosses the window and fades behind it.", where_to: "Wait, and look up." },
    Feature { key: "frame", title: "Frame wave", desc: "The window's edge runs round the colour wheel, with a glow outside it.", where_to: "Look at the edges." },
    Feature { key: "aurora", title: "Aurora", desc: "Three wide bands of light sweep slowly across the app, like a sky.", where_to: "Look at anything for a few seconds." },
    Feature { key: "bar", title: "Rainbow bar", desc: "A spectrum slides along the bottom edge, lit from above.", where_to: "Look at the bottom." },
    Feature { key: "halo", title: "Neon avatars", desc: "Every picture sits in its own coloured light, and the colour keeps moving.", where_to: "Look at the member list." },
    Feature { key: "ring", title: "Spinning rings", desc: "A ring of twelve hues turns around every face, out of step with the others.", where_to: "Look at the DM list, or at yourself." },
];

/// A live particle. `spin` makes a rectangle tumble by changing how wide it is,
/// which is the whole trick of paper in a 2D painter.
#[derive(Clone, Debug)]
struct P {
    pos: Pos2,
    vel: Vec2,
    life: f32,
    hue: f32,
    glyph: Option<&'static str>,
    size: f32,
    spin: f32,
    heavy: bool,
    /// A snowflake: sideways sway, and it settles along the bottom edge.
    snow: bool,
}

const SPARKS: [&str; 6] = ["✨", "⭐", "💫", "🌟", "✦", "🫧"];
const RAIN: [&str; 12] = ["✨", "🌈", "⭐", "💫", "🎉", "🔥", "🌟", "💜", "🫧", "🎈", "🍩", "🦄"];
const SNOW: [&str; 4] = ["❄", "❅", "❆", "•"];

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Fun {
    flags: Vec<String>,
    #[serde(skip)]
    parts: Vec<P>,
    #[serde(skip)]
    streaks: Vec<P>,
    #[serde(skip)]
    last: f64,
    #[serde(skip)]
    now: f32,
    #[serde(skip)]
    next_streak: f32,
    #[serde(skip)]
    prev_mouse: Option<Pos2>,
    #[serde(skip)]
    mouse: Option<Pos2>,
    #[serde(skip)]
    burst: u32,
}

/// What the avatar funnel needs to know: where to draw the picture, and what to
/// draw behind and around it.
#[derive(Clone, Copy)]
pub struct AvatarFx {
    pub rect: Rect,
    pub halo: Option<Color32>,
    pub ring: Option<(Color32, f32)>,
}

impl Fun {
    fn file() -> Option<PathBuf> {
        Some(paths::config_dir()?.join("fun.json"))
    }

    pub fn load() -> Self {
        match Self::file().and_then(|f| std::fs::read(f).ok()) {
            Some(b) => serde_json::from_slice(&b).unwrap_or_default(),
            None => Self::default(),
        }
    }

    fn save(&self) {
        let Some(path) = Self::file() else { return };
        // Only the switches are stored; the particles are one frame's business.
        let keep = Fun { flags: self.flags.clone(), ..Default::default() };
        if let Ok(b) = serde_json::to_vec_pretty(&keep) {
            let _ = std::fs::create_dir_all(path.parent().expect("a config dir"));
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(&tmp, path);
            }
        }
    }

    pub fn on(&self, key: &str) -> bool {
        self.flags.iter().any(|f| f == key)
    }

    /// Is anything switched on? Every hook asks this first.
    pub fn any(&self) -> bool {
        !self.flags.is_empty()
    }

    pub fn set(&mut self, key: &str, v: bool) {
        self.flags.retain(|f| f != key);
        if v {
            self.flags.push(key.to_string());
        }
        self.parts.clear();
        self.streaks.clear();
        self.save();
    }

    pub fn all_off(&mut self) {
        self.flags.clear();
        self.parts.clear();
        self.streaks.clear();
        self.save();
    }

    /// Called when a message goes out.
    pub fn boom(&mut self) {
        if self.on("confetti") {
            self.burst = self.burst.wrapping_add(1);
        }
    }

    fn push(&mut self, q: P) {
        if self.parts.len() < 420 {
            self.parts.push(q);
        }
    }

    fn throw(&mut self, at: Pos2, n: usize) {
        for _ in 0..n {
            let a = rand_f32() * std::f32::consts::TAU;
            let sp = 90.0 + rand_f32() * 340.0;
            let glyph = (rand_f32() < 0.25).then(|| SPARKS[(rand_f32() * 6.0) as usize % 6]);
            self.push(P {
                pos: at,
                vel: vec2(a.cos() * sp, a.sin() * sp - 220.0),
                life: 1.0,
                hue: rand_f32(),
                glyph,
                size: 7.0 + rand_f32() * 11.0,
                spin: rand_f32() * 6.0,
                heavy: true,
                snow: false,
            });
        }
    }

    /// The overlay pass: advances everything, then paints it.
    pub fn paint(&mut self, p: &egui::Painter, ctx: &egui::Context) {
        if !self.any() {
            return;
        }
        let rect = ctx.screen_rect();
        let now = ctx.input(|i| i.time) as f32;
        let dt = if self.last == 0.0 { 0.016_f32 } else { f64::from((f64::from(now) - self.last).clamp(0.0, 0.08)) as f32 };
        self.last = f64::from(now);
        self.now = now;

        // --- making particles ------------------------------------------------
        self.mouse = ctx.pointer_hover_pos();
        if self.on("sparkles") {
            if let (Some(m), Some(prev)) = (self.mouse, self.prev_mouse) {
                let d = (m - prev).length();
                if d > 6.0 {
                    let n = ((d / 26.0) as usize).clamp(1, 4);
                    for _ in 0..n {
                        let glyph = (rand_f32() < 0.55).then(|| SPARKS[(rand_f32() * 6.0) as usize % 6]);
                        self.push(P {
                            pos: m.lerp(prev, rand_f32() * 0.6),
                            vel: vec2((rand_f32() - 0.5) * 46.0, 12.0 + rand_f32() * 40.0),
                            life: 0.7 + rand_f32() * 0.5,
                            hue: rand_f32(),
                            glyph,
                            size: 8.0 + rand_f32() * 12.0,
                            spin: rand_f32() * 6.0,
                            heavy: false,
                snow: false,
                        });
                    }
                }
            }
            self.prev_mouse = self.mouse;
        } else {
            self.prev_mouse = None;
        }
        if self.on("snow") {
            // Snow is steady, not bursty: about twenty flakes on screen at a time.
            let have = self.parts.iter().filter(|q| q.glyph == Some("❄") || q.glyph == Some("❅") || q.glyph == Some("❆") || q.glyph == Some("•")).count();
            while have < 46 && self.parts.len() < 260 {
                let g = SNOW[(rand_f32() * 4.0) as usize % 4];
                self.push(P {
                    pos: Pos2::new(rect.left() + rand_f32() * rect.width(), rect.top() - 20.0 - rand_f32() * rect.height() * 0.4),
                    vel: vec2((rand_f32() - 0.5) * 12.0, 26.0 + rand_f32() * 54.0),
                    life: 6.0 + rand_f32() * 6.0,
                    hue: 0.55 + rand_f32() * 0.1,
                    glyph: Some(g),
                    size: 9.0 + rand_f32() * 15.0,
                    spin: rand_f32() * 6.28,
                    heavy: false,
                snow: false,
                    snow: true,
                });
                break;
            }
        }
        if self.on("rain") && self.parts.len() < 130 && rand_f32() < 0.55 {
            self.push(P {
                pos: Pos2::new(rect.left() + rand_f32() * rect.width(), rect.top() - 26.0),
                vel: vec2((rand_f32() - 0.5) * 18.0, 40.0 + rand_f32() * 70.0),
                life: 1.4 + rand_f32() * 1.6,
                hue: rand_f32(),
                glyph: Some(RAIN[(rand_f32() * 12.0) as usize % 12]),
                size: 14.0 + rand_f32() * 16.0,
                spin: rand_f32() * 6.28,
                heavy: false,
                snow: false,
            });
        }
        if self.burst > 0 {
            self.burst = 0;
            self.throw(Pos2::new(rect.center().x, rect.bottom() - 120.0), 70);
        }
        if self.on("stars") && now as f32 > self.next_streak {
            self.next_streak = now as f32 + 0.8 + rand_f32() * 1.6;
            let from = Pos2::new(rect.left() + rand_f32() * rect.width() * 0.4, rect.top() + rand_f32() * rect.height() * 0.4);
            let a = 0.5 + rand_f32() * 0.5;
            let sp = 900.0 + rand_f32() * 700.0;
            self.streaks.push(P { pos: from, vel: vec2(a.cos() * sp, a.sin() * sp * 0.45), life: 1.0, hue: rand_f32(), glyph: None, size: 3.0, spin: 0.0, heavy: false });
        }

        // --- moving them -----------------------------------------------------
        let raining = self.on("rain");
        for q in &mut self.parts {
            q.pos += q.vel * dt;
            if q.heavy {
                q.vel.y += 1250.0 * dt;
                q.vel *= 0.995;
                q.spin += dt * 7.0;
                q.life -= dt * 0.55;
            } else if q.snow {
                // Drift sideways on a slow sine, turn as it falls, and never accelerate.
                q.spin += dt * 1.4;
                q.vel.x = (q.pos.y * 0.012 + q.spin).sin() * 26.0;
                q.pos.x += q.vel.x * dt;
                q.life -= dt * 0.05;
            } else if q.glyph.is_some() && raining && q.size > 14.0 {
                q.vel.x += (q.pos.y * 0.02 + q.spin).sin() * 26.0 * dt;
                q.pos.x += (q.pos.y * 0.05 + q.spin).cos() * 12.0 * dt;
                q.life -= dt * 0.22;
            } else {
                q.vel.y += 120.0 * dt;
                q.vel *= 0.94;
                q.size *= 1.0 - dt * 0.7;
                q.life -= dt * 1.5;
            }
        }
        self.parts.retain(|q| q.life > 0.0 && q.size > 1.0 && q.pos.y < rect.bottom() + (if q.snow { 4.0 } else { 80.0 }));
        for s in &mut self.streaks {
            s.pos += s.vel * dt;
            s.life -= dt * 1.1;
        }
        self.streaks.retain(|s| s.life > 0.0 && s.pos.x < rect.right() + 60.0 && s.pos.y < rect.bottom() + 60.0);

        // --- painting --------------------------------------------------------
        if self.on("aurora") {
            let t = self.now;
            for (i, ph) in [0.0f32, 0.33, 0.66].into_iter().enumerate() {
                let x = rect.left() + ((t * 0.06 + ph).rem_euclid(1.0)) * (rect.width() + rect.width() * 0.5) - rect.width() * 0.25;
                let y = rect.top() + rect.height() * (0.28 + 0.34 * (t * 0.11 + i as f32 * 1.7).sin().abs());
                let c = self.hue(ph, 0.7);
                let r = rect.width() * 0.3;
                for k in 0..6 {
                    let rr = r * (1.0 - k as f32 * 0.14);
                    p.circle_filled(Pos2::new(x, y + k as f32 * 6.0), rr, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 9 - k as u8));
                }
            }
        }
        if self.on("glow") {
            if let Some(m) = self.mouse {
                let c = self.hue(0.15, 0.75);
                for (i, (rr, a)) in [(120.0f32, 8u8), (78.0, 12), (46.0, 16), (22.0, 22)].iter().enumerate() {
                    let _ = i;
                    p.circle_filled(m, *rr, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), *a));
                }
                p.circle_stroke(m, 6.0, Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 120)));
            }
        }
        if self.on("frame") {
            let steps = 64;
            for i in 0..steps {
                let f = i as f32 / steps as f32;
                let c = self.hue(f, 0.85);
                let a = edge_point(rect, f);
                let b = edge_point(rect, ((i + 1) as f32 / steps as f32).min(1.0));
                p.add(Shape::line(vec![a, b], Stroke::new(9.0_f32, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 34))));
                p.add(Shape::line(vec![a, b], Stroke::new(3.5_f32, c)));
            }
        }
        if self.on("bar") {
            let n = 30;
            let w = rect.width() / n as f32;
            let off = self.now * 0.25;
            for i in 0..n {
                let c = self.hue(i as f32 / n as f32 + off, 0.85);
                let x = rect.left() + i as f32 * w;
                p.rect_filled(Rect::from_min_size(Pos2::new(x, rect.bottom() - 5.0), vec2(w + 1.0, 5.0)), 0.0, c);
                p.rect_filled(Rect::from_min_size(Pos2::new(x, rect.bottom() - 26.0), vec2(w + 1.0, 21.0)), 0.0, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 26));
            }
        }
        for s in &self.streaks {
            let c = self.hue(s.hue, 0.6);
            let len = s.vel.length();
            let dir = if len > 1.0 { s.vel / len } else { vec2(1.0, 0.0) };
            for k in 0..10 {
                let t = 1.0 - k as f32 / 10.0;
                let pt = s.pos - dir * (k as f32 * 14.0);
                p.circle_filled(pt, (3.5 * t).max(0.4), Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (200.0 * t * s.life) as u8));
            }
            p.circle_filled(s.pos, 3.0, Color32::WHITE.gamma_multiply(s.life));
        }
        for q in &self.parts {
            let base = hsv(q.hue, 0.75, 1.0);
            let a = (q.life.clamp(0.0, 1.0) * 255.0) as u8;
            let c = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), a);
            match q.glyph {
                Some(g) => {
                    // Flakes are white-blue and slightly transparent; emoji keep their own colours.
                    let col = if q.snow { Color32::from_rgba_unmultiplied(226, 238, 255, ((q.life.clamp(0.0, 1.0) * 210.0) as u8).max(60)) } else { c };
                    p.text(q.pos, Align2::CENTER_CENTER, g, FontId::proportional(q.size), col);
                }
                None => {
                    let wide = (q.size * (0.25 + q.spin.sin().abs() * 0.75)).max(1.5);
                    let r = Rect::from_center_size(q.pos, vec2(wide, q.size * 0.62));
                    p.rect_filled(r, 1.0, c);
                }
            }
        }
    }

    /// A hue for this moment, `phase` apart, so nothing pulses in unison.
    fn hue(&self, phase: f32, sat: f32) -> Color32 {
        hsv((self.now * 0.11 + phase).rem_euclid(1.0), sat, 1.0)
    }

    /// Avatar effects: the rect to draw in, a light behind it, and the ring to
    /// turn around it (a base hue, and how far it has gone).
    pub fn avatar(&self, rect: Rect, name: &str) -> AvatarFx {
        if !self.any() {
            return AvatarFx { rect, halo: None, ring: None };
        }
        let h = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 100;
        let ph = h as f32 / 100.0;
        AvatarFx {
            rect,
            halo: self.on("halo").then(|| self.hue(ph, 0.75)),
            ring: self.on("ring").then(|| (self.hue(ph, 0.85), ph)),
        }
    }

    /// A ring's twelve hues, turning.
    pub fn ring_hues(&self, phase: f32) -> Vec<Color32> {
        (0..12).map(|i| self.hue(phase + i as f32 / 12.0 + self.now * 0.08, 0.8)).collect()
    }
}

/// A point on the rectangle's perimeter, `t` of the way round it.
fn edge_point(rect: Rect, t: f32) -> Pos2 {
    let w = rect.width();
    let h = rect.height();
    let per = 2.0 * (w + h);
    let d = (t * per) % per;
    if d < w {
        Pos2::new(rect.left() + d, rect.top())
    } else if d < w + h {
        Pos2::new(rect.right(), rect.top() + (d - w))
    } else if d < 2.0 * w + h {
        Pos2::new(rect.right() - (d - w - h), rect.bottom())
    } else {
        Pos2::new(rect.left(), rect.bottom() - (d - 2.0 * w - h))
    }
}

/// A float good enough for sparkles — deliberately not anything cryptographic.
fn rand_f32() -> f32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(500_000_000);
    let x = (n as u64).wrapping_mul(2654435761) >> 8;
    (x as f32 / 16777216.0).fract()
}

fn hsv(h: f32, s: f32, v: f32) -> Color32 {
    let i = (h.rem_euclid(1.0) * 6.0) as usize % 6;
    let c = v * s;
    let x = c * (1.0 - ((i as f32) % 2.0 - 1.0).abs().min(1.0));
    let m = v - c;
    let (r, g, b) = match i {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgb(f(r + m), f(g + m), f(b + m))
}
