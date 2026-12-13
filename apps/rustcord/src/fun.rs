//! Fun: ten visible, locally-applied effects (the Settings → Fun page).
//!
//! Two hook points only: the avatar funnel (`ui::paint_avatar`) and one overlay
//! painted above the chat panel. That is deliberate — an effect that reached into
//! the message list, the member list and the settings page would be ten chances to
//! break the layout, and these are none. With everything off, `any()` is false and
//! neither hook does anything at all.

use crate::paths;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};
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

pub const FEATURES: [Feature; 10] = [
    Feature { key: "sparkles", title: "Cursor sparkles", desc: "The pointer leaves a trail of stars behind it.", where_to: "Move the mouse around." },
    Feature { key: "rain", title: "Emoji rain", desc: "Emoji drift down the window, slowly, forever.", where_to: "Look at the middle of the screen." },
    Feature { key: "confetti", title: "Confetti on send", desc: "A burst every time you send a message.", where_to: "Say something in any chat." },
    Feature { key: "frame", title: "Frame wave", desc: "The window's edge runs through the colour wheel.", where_to: "Look at the edges of the window." },
    Feature { key: "bar", title: "Rainbow bar", desc: "A spectrum slides along the bottom of the window.", where_to: "Look at the bottom edge." },
    Feature { key: "vignette", title: "Corner glow", desc: "A soft light sits in the four corners.", where_to: "Look away from the middle." },
    Feature { key: "tint", title: "Colour wash", desc: "The whole app lies under a very light colour that changes.", where_to: "Watch a grey label." },
    Feature { key: "pulse", title: "Pulse avatars", desc: "Every picture breathes in and out.", where_to: "Look at anyone's face." },
    Feature { key: "bounce", title: "Bounce avatars", desc: "Every picture hops, each out of step with the others.", where_to: "Look at the DM list." },
    Feature { key: "ring", title: "Rainbow rings", desc: "A hue-cycling ring is drawn around every picture.", where_to: "Look at the member list." },
];

#[derive(Clone, Debug)]
struct P {
    pos: Pos2,
    vel: Vec2,
    life: f32,
    hue: f32,
    glyph: Option<&'static str>,
    size: f32,
}

const RAIN: [&str; 12] = ["✨", "🌈", "⭐", "💫", "🎉", "🔥", "🌟", "💜", "🫧", "🎈", "🍩", "🦄"];

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Fun {
    flags: Vec<String>,
    #[serde(skip)]
    parts: Vec<P>,
    #[serde(skip)]
    last: f64,
    #[serde(skip)]
    now: f32,
    #[serde(skip)]
    prev_mouse: Option<Pos2>,
    #[serde(skip)]
    burst: u32,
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
        // Only the switches are stored; the particles are a frame's business.
        let keep = Fun { flags: self.flags.clone(), parts: Vec::new(), last: 0.0, now: 0.0, prev_mouse: None, burst: 0 };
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
        self.save();
    }

    pub fn all_off(&mut self) {
        self.flags.clear();
        self.parts.clear();
        self.save();
    }

    /// Called when a message goes out.
    pub fn boom(&mut self) {
        if self.on("confetti") {
            self.burst = self.burst.wrapping_add(1);
        }
    }

    fn spawn(&mut self, pos: Pos2, n: usize, up: bool) {
        if self.parts.len() > 240 {
            return;
        }
        for _ in 0..n {
            let a = rand_f32() * std::f32::consts::TAU;
            let sp = 40.0 + rand_f32() * 190.0;
            self.parts.push(P {
                pos,
                vel: vec2(a.cos() * sp, if up { -(a.sin().abs() * sp + 120.0) } else { a.sin() * sp }),
                life: 1.0,
                hue: rand_f32(),
                glyph: Some(RAIN[(rand_f32() * 12.0) as usize % 12]),
                size: 10.0 + rand_f32() * 11.0,
            });
        }
    }

    /// The overlay pass: advances the particles and paints everything, in a
    /// hoverless layer above the app.
    pub fn paint(&mut self, ui: &Painter, ctx: &egui::Context) {
        if !self.any() {
            return;
        }
        let rect = ctx.screen_rect();
        let now = ctx.input(|i| i.time) as f32;
        let dt = if self.last == 0.0 { 0.016_f32 } else { (f64::from(now - self.last as f32)).clamp(0.0, 0.1) as f32 };
        self.last = f64::from(now);
        self.now = now;

        if self.on("sparkles") {
            // (egui's pointer state has no `position()`; the hover position is the
            // one that means "where the cursor is".)
            if let Some(mouse) = ctx.pointer_hover_pos() {
                if self.prev_mouse.is_some_and(|prev| (mouse - prev).length() > 14.0) {
                    self.spawn(mouse, 2, false);
                }
                self.prev_mouse = Some(mouse);
            } else {
                self.prev_mouse = None;
            }
        } else {
            self.prev_mouse = None;
        }

        if self.on("rain") && self.parts.len() < 90 && rand_f32() < 0.3 {
            self.parts.push(P {
                pos: Pos2::new(rect.left() + rand_f32() * rect.width(), rect.top() - 24.0),
                vel: vec2((rand_f32() - 0.5) * 12.0, 30.0 + rand_f32() * 50.0),
                life: 1.0,
                hue: rand_f32(),
                glyph: Some(RAIN[(rand_f32() * 12.0) as usize % 12]),
                size: 15.0 + rand_f32() * 12.0,
            });
        }

        if self.burst > 0 {
            self.burst = 0;
            self.spawn(Pos2::new(rect.center().x, rect.center().y - 60.0), 30, true);
        }

        // Read once, outside the loop: `self.on` borrows the app, and the loop
        // below has `self.parts` borrowed mutably.
        let raining = self.on("rain");
        for q in &mut self.parts {
            q.pos += q.vel * dt;
            let rain = raining && q.size > 14.0;
            q.vel.y += if rain { 6.0 } else { 260.0 } * dt;
            q.life -= dt * if rain { 0.05 } else { 0.85 };
        }
        self.parts.retain(|q| q.life > 0.0 && q.pos.y < rect.bottom() + 60.0 && q.pos.x > rect.left() - 60.0 && q.pos.x < rect.right() + 60.0);

        let p = ui;
        if self.on("vignette") {
            for (i, c) in [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()].iter().enumerate() {
                let col = self.hue(i as f32 * 0.25, 0.7);
                for r in (40..220).step_by(45) {
                    let a = ((220 - r) as f32 / 220.0 * 40.0) as u8;
                    p.circle_filled(*c, r as f32, Color32::from_rgba_premultiplied(col.r(), col.g(), col.b(), a));
                }
            }
        }
        if self.on("tint") {
            let c = self.hue(0.5, 0.5);
            p.rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(c.r(), c.g(), c.b(), 24));
        }
        if self.on("frame") {
            let steps = 40;
            for i in 0..steps {
                let f = i as f32 / steps as f32;
                let c = self.hue(f, 0.85);
                let a = edge_point(rect, f);
                let b = edge_point(rect, ((i + 1) as f32 / steps as f32).min(1.0));
                p.add(Shape::line(vec![a, b], Stroke::new(3.0_f32, c)));
            }
        }
        if self.on("bar") {
            let w = rect.width() / 24.0;
            for i in 0..24 {
                let c = self.hue(i as f32 / 24.0, 0.85);
                p.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + i as f32 * w, rect.bottom() - 4.0), vec2(w + 1.0, 4.0)), 0.0, c);
            }
        }
        for q in &self.parts {
            let a = (q.life.clamp(0.0, 1.0) * 255.0) as u8;
            let base = hsv(q.hue, 0.75, 1.0);
            let c = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), a);
            match q.glyph {
                Some(g) => {
                    p.text(q.pos, Align2::CENTER_CENTER, g, FontId::proportional(q.size), c);
                }
                None => {
                    p.circle_filled(q.pos, q.size / 4.0, c);
                }
            }
        }
    }

    /// A hue for this moment, `phase` apart, so nothing pulses in unison.
    fn hue(&self, phase: f32, sat: f32) -> Color32 {
        hsv((self.now * 0.11 + phase).rem_euclid(1.0), sat, 1.0)
    }

    /// Avatar effects: the rect to draw in, and a ring colour to draw round it.
    pub fn avatar(&self, rect: Rect, name: &str) -> (Rect, Option<Color32>) {
        if !self.any() {
            return (rect, None);
        }
        let h = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 100;
        let ph = h as f32 / 100.0;
        let mut r = rect;
        if self.on("pulse") {
            let k = 1.0 + 0.07 * (self.now * 2.6 + ph * 6.0).sin();
            r = Rect::from_center_size(rect.center(), rect.size() * k);
        }
        if self.on("bounce") {
            let k = (self.now * 3.2 + ph * 6.28).sin().max(0.0);
            r = r.translate(vec2(0.0, -k * rect.height() * 0.16));
        }
        (r, self.on("ring").then(|| self.hue(ph, 0.8)))
    }

    /// The title-bar flair, so it is obvious something is switched on.
    pub fn title_suffix(&self) -> String {
        match self.flags.len() {
            0 => String::new(),
            n => format!("  ✦ {n} fun"),
        }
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
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos() as f64).unwrap_or(500_000_000.0);
    ((n * 2654435761.0) % 1.0) as f32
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
