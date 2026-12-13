//! ClientFlood: filling the chat on this PC only.
//!
//! One switch in Settings → ClientFlood puts a **Flood** button beside the message
//! box. It asks for a line, then inserts it over and over as fast as the chosen
//! speed allows. Every message is made here, in the store, and never handed to the
//! network — Discord is told nothing, nobody else sees a thing, and the account
//! cannot be flagged for it. The counter at the top right counts what this run
//! inserted; Stop ends the run and *leaves the messages on screen*, because wiping
//! them without being asked is its own kind of surprise. Clearing is a deliberate
//! button in the same settings tab.
//!
//! The state lives in `flood.json` beside `fun.json` and `larp.json`: per-PC, and
//! gone with the folder.

use discord::model::Id;
use std::path::PathBuf;

/// How hard it floods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Speed {
    /// One every 700 ms: readable, like someone typing fast.
    Slow,
    /// Eight a second: a wall of text that still animates.
    #[default]
    Mid,
    /// As many as a frame can take, capped so the app stays responsive.
    Fast,
}

impl Speed {
    pub const ALL: [Speed; 3] = [Speed::Slow, Speed::Mid, Speed::Fast];

    pub fn label(self) -> &'static str {
        match self {
            Speed::Slow => "Slow",
            Speed::Mid => "Mid",
            Speed::Fast => "Really fast",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Speed::Slow => "One message every 0.7 s — readable, like someone typing fast.",
            Speed::Mid => "Eight a second — a wall of text, and the app still scrolls.",
            Speed::Fast => "Up to 40 per frame — hundreds a second. Leave the room soon.",
        }
    }

    /// Messages per second, and how many one frame may insert.
    fn pace(self) -> (f32, usize) {
        match self {
            Speed::Slow => (1.43, 1),
            Speed::Mid => (8.0, 3),
            Speed::Fast => (600.0, 40),
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Flood {
    /// The switch in Settings → ClientFlood: off, and no button appears anywhere.
    pub on: bool,
    pub speed: Speed,
    /// This run's line, kept so reopening the ask box offers what you typed.
    pub last_text: String,
    /// Not stored: the run itself.
    #[serde(skip)]
    pub ask: bool,
    /// The box has only just been opened, so it must take the keyboard.
    #[serde(skip)]
    pub ask_focus: bool,
    #[serde(skip)]
    pub draft: String,
    #[serde(skip)]
    pub running: bool,
    #[serde(skip)]
    pub channel: Option<Id>,
    #[serde(skip)]
    pub ids: Vec<(Id, u64)>,
    #[serde(skip)]
    pub sent: u64,
    #[serde(skip)]
    pub total: u64,
    /// The id the next inserted message gets.
    #[serde(skip)]
    pub next_id: u64,
    /// Seconds accumulated since the last inserted message.
    #[serde(skip)]
    pub acc: f32,
    #[serde(skip)]
    pub clock: Option<std::time::Instant>,
}

impl Default for Flood {
    fn default() -> Self {
        Self {
            on: false,
            speed: Speed::Mid,
            last_text: String::new(),
            ask: false,
            ask_focus: false,
            draft: String::new(),
            running: false,
            channel: None,
            ids: Vec::new(),
            sent: 0,
            total: 0,
            next_id: 0,
            acc: 0.0,
            clock: None,
        }
    }
}

impl Flood {
    fn file() -> Option<PathBuf> {
        Some(crate::paths::config_dir()?.join("flood.json"))
    }

    pub fn load() -> Self {
        match Self::file().and_then(|f| std::fs::read(f).ok()) {
            Some(b) => serde_json::from_slice(&b).unwrap_or_default(),
            None => Self::default(),
        }
    }

    pub fn save(&self) {
        let Some(path) = Self::file() else { return };
        let keep = Flood { on: self.on, speed: self.speed, last_text: self.last_text.clone(), ..Default::default() };
        if let Ok(b) = serde_json::to_vec_pretty(&keep) {
            let _ = std::fs::create_dir_all(path.parent().expect("a config dir"));
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(&tmp, path);
            }
        }
    }

    /// Begin a run in `channel`. `first` is the id after the newest message there,
    /// so the flood lands at the bottom and keeps going down, as a chat does.
    pub fn start(&mut self, channel: Id, text: &str, first: u64) {
        self.channel = Some(channel);
        self.running = true;
        self.ask = false;
        self.sent = 0;
        self.draft = text.to_string();
        self.last_text = text.to_string();
        self.next_id = first;
        self.acc = 0.0;
        self.clock = Some(std::time::Instant::now());
        self.save();
    }

    pub fn stop(&mut self) {
        self.running = false;
        self.clock = None;
    }

    /// The id of the next message to insert, and the pointer moved on.
    pub fn take_id(&mut self) -> Id {
        self.next_id = self.next_id.wrapping_add(1);
        Id(self.next_id.wrapping_sub(1))
    }

    /// How many messages this frame asks for. Called every pump; 0 when idle.
    pub fn due(&mut self) -> usize {
        if !self.running {
            self.clock = None;
            return 0;
        }
        let now = std::time::Instant::now();
        let dt = self.clock.map(|c| now.duration_since(c).as_secs_f32()).unwrap_or(0.016);
        self.clock = Some(now);
        let (per_second, cap) = self.speed.pace();
        let period = 1.0 / per_second;
        self.acc += dt.min(0.25);
        let mut n = 0;
        while self.acc >= period && n < cap {
            self.acc -= period;
            n += 1;
        }
        if n == 0 {
            // Keep the accumulator from growing without bound while waiting.
            self.acc = self.acc.min(period * 4.0);
        }
        n
    }

    /// One message inserted.
    pub fn counted(&mut self, channel: Id, id: u64) {
        self.ids.push((channel, id));
        self.sent += 1;
        self.total += 1;
    }

    /// This run's messages, so they can be taken back out.
    pub fn forget(&mut self) -> Vec<(Id, u64)> {
        self.running = false;
        self.clock = None;
        self.ask = false;
        self.ask_focus = false;
        self.sent = 0;
        std::mem::take(&mut self.ids)
    }
}
