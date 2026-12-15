//! Fake conversations and the AI chat behind them: state, its JSON file, and the
//! three providers' request shapes.
//!
//! Two things live here, and they share one idea — a conversation that exists
//! only on this PC:
//!
//! * **FakeConvos** (Settings → Larp → FakeConvos): a DM with someone who isn't
//!   there. It can be invented, or seeded from a real Discord user so its name,
//!   picture and badges are theirs, and it answers from a list of lines you write.
//! * **RustyAI** (the button under Shop): the same mechanism, but the other side
//!   of the conversation is a model you bring a key for.
//!
//! A fake DM is *installed into the store* as a real `Channel`, `User` and
//! `Message`, so the existing chat view draws it like any other conversation —
//! that is the whole point of it looking real. Nothing about it is sent to
//! Discord: the ids are reserved ones (see [`fake_id`]), and the request that
//! would fetch or send them is skipped (see `RustCord::send_message` and the
//! fetch guards), so from the network's side these conversations do not exist.
//!
//! The API key never goes to Discord and Discord's token never goes to a
//! provider: an AI request is made through `Command::External`, which carries
//! its own headers and talks to one https host you chose.

use discord::model::{channel_kind, Channel, Id, Message, ProfileBadge, ProfileMember, ProfileMeta, User, UserProfile};
use serde::{Deserialize, Serialize};

const FILE: &str = "fake.json";
/// Every answer Reply For Me gives ends with this, so nobody reading a direct
/// message thinks they are talking to a person.
pub const ROHIE_TAG: &str = "I am Rohie ai developed by Arena.ai and Foxxy.";

/// The last list that had anything in it. A conversation takes minutes to write and
/// is worth a second copy: if `fake.json` is ever lost, unreadable, or left empty by
/// a save that raced a shutdown, the conversations come back from here.
const BACKUP: &str = "fake.bak.json";

/// How many fake conversations a profile holds. The ids have room for far more;
/// this is a sanity limit on the list, not a technical one.
pub const MAX_FAKE: usize = 40;

/// Reserved ids for fake conversations. Discord's snowflakes hold the
/// milliseconds since its epoch (2015-01-01) in the top 41 bits, so an id this
/// high was made around the year 2153. Larp accounts take the twelve just below
/// `u64::MAX` (see `larp::larp_id`); fakes start under those, so a fake id can
/// never collide with a larp one, a real account's, or a real channel's.
pub fn fake_id(i: usize) -> Id {
    Id(u64::MAX - 10_000 - i as u64)
}

/// The same trick for the messages inside a fake conversation: ids that a real
/// message could never have, so the store's ordering and de-duplication still
/// work when a fake DM is open beside real ones.
///
/// Ascending with the turn, because that is what a real snowflake does. The store
/// sorts a transcript by id, oldest first, so ids that went *down* with each turn
/// put your newest message at the top of the chat and the very first one at the
/// bottom, which is what made a new message look like it had started a new chat.
pub fn fake_msg_id(turn: u64) -> Id {
    Id(u64::MAX - 1_000_000 + turn)
}

/// "Member Since" as the editor takes it: `2021-04-08`, `2021/04/08`, `8 Apr 2021`,
/// `April 8, 2021`, or a bare year (`1899`). None when it isn't a date.
///
/// Any year works, from 1 to 9999 — chrono's `NaiveDate` covers them all, and the
/// profile card is told the date outright rather than made to read it out of an id.
fn since_date(text: &str) -> Option<chrono::NaiveDate> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if t.len() == 4 && t.chars().all(|c| c.is_ascii_digit()) {
        let y = t.parse::<i32>().ok()?;
        return chrono::NaiveDate::from_ymd_opt(y, 1, 1);
    }
    for fmt in ["%Y-%m-%d", "%Y/%m/%d", "%d/%m/%Y", "%d %b %Y", "%d %B %Y", "%b %d, %Y", "%B %d, %Y", "%d-%m-%Y", "%Y.%m.%d"] {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(t, fmt) {
            return Some(d);
        }
    }
    None
}

/// The same date as milliseconds since the epoch, for building a snowflake. None
/// before Discord's own epoch, because an id cannot carry a date older than the
/// platform — those people get their joining date from their profile instead.
fn since_ms(text: &str) -> Option<u64> {
    let d = since_date(text)?;
    let secs = d.and_hms_opt(12, 0, 0)?.and_utc().timestamp();
    u64::try_from(secs).ok().filter(|s| *s > 1_420_070_400).map(|s| s * 1000)
}

/// The date a card or an editor should get back, however it was written.
pub fn since_iso(text: &str) -> Option<String> {
    let d = since_date(text)?;
    Some(d.and_hms_opt(12, 0, 0)?.and_utc().to_rfc3339())
}

/// "Member Since" as the editor takes it: `2021-04-08`, `2021/04/08`, `8 Apr 2021`,

/// Which service answers. Every one of them speaks OpenAI's `/chat/completions`
/// except Gemini, which has its own shape, so both are implemented.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Provider {
    /// The default: it is the one this app's user has a key for.
    #[default]
    /// https://api.xkiro.com — OpenAI-compatible, plus `access_tier` on each
    /// model, which is how a free account is kept to the models it may call.
    Xkiro,
    /// https://openrouter.ai/api/v1
    OpenRouter,
    /// https://generativelanguage.googleapis.com/v1beta
    Gemini,
    /// Any other OpenAI-compatible server: the base URL is typed in.
    Custom,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Provider::Xkiro, Provider::OpenRouter, Provider::Gemini, Provider::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Provider::Xkiro => "xKiro",
            Provider::OpenRouter => "OpenRouter",
            Provider::Gemini => "Google Gemini",
            Provider::Custom => "Custom (OpenAI-compatible)",
        }
    }

    /// Where the key is pasted from, said plainly in the settings row.
    pub fn key_hint(self) -> &'static str {
        match self {
            Provider::Xkiro => "xkiro.com → Dashboard → API keys",
            Provider::OpenRouter => "openrouter.ai → Keys",
            Provider::Gemini => "aistudio.google.com → API key",
            Provider::Custom => "whatever that server calls it",
        }
    }

    /// The catalog endpoint, as a full URL. `custom` needs a base URL first.
    pub fn models_url(self, base: &str) -> Option<String> {
        match self {
            Provider::Xkiro => Some("https://api.xkiro.com/v1/models".into()),
            Provider::OpenRouter => Some("https://openrouter.ai/api/v1/models".into()),
            // Gemini lists its models with the key in the query, as Google's own
            // clients do; the https-only rule still holds.
            Provider::Gemini => Some("https://generativelanguage.googleapis.com/v1beta/models".into()),
            Provider::Custom => https(base).map(|b| format!("{}/models", b.trim_end_matches('/'))),
        }
    }

    /// The chat endpoint. xKiro, OpenRouter and Custom all take OpenAI's body;
    /// Gemini takes Google's, with the model named in the path.
    /// Where the plan's own answer is (xKiro: `GET /v1/usage`, which says what the
    /// key may call). Not every provider has one; without it the tier is said by
    /// hand in the picker, which then stays on the free models until you say
    /// otherwise.
    pub fn usage_url(self, base: &str) -> Option<String> {
        match self {
            Provider::Xkiro => Some("https://api.xkiro.com/v1/usage".to_string()),
            Provider::Custom => (!base.trim().is_empty()).then(|| format!("{}/usage", base.trim_end_matches('/'))),
            _ => None,
        }
    }

    pub fn chat_url(self, base: &str, model: &str) -> Option<String> {
        match self {
            Provider::Xkiro => Some("https://api.xkiro.com/v1/chat/completions".into()),
            Provider::OpenRouter => Some("https://openrouter.ai/api/v1/chat/completions".into()),
            Provider::Gemini => Some(format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent")),
            Provider::Custom => https(base).map(|b| format!("{}/chat/completions", b.trim_end_matches('/'))),
        }
    }

    /// `Authorization: Bearer` for the OpenAI-shaped ones; Gemini wants
    /// `x-goog-api-key`, which keeps the key out of the URL and out of logs.
    pub fn auth_header(self) -> (&'static str, &'static str) {
        match self {
            Provider::Gemini => ("x-goog-api-key", ""),
            _ => ("Authorization", "Bearer "),
        }
    }

    /// Whether a model from the catalog may be offered.
    ///
    /// xKiro's catalog is public and lists everything for everyone — presence in
    /// it does not mean the account may call it. Its docs say to read
    /// `access_tier` and filter instead of discovering a 403 per request, which is
    /// what this does: on the Free plan only `free` models are shown, on a paid
    /// plan `free` and `paid`, and `premium` needs a deposited balance.
    pub fn allows(self, tier: &str, plan_is_paid: bool, plan_is_premium: bool) -> bool {
        match tier {
            "free" => true,
            "paid" => plan_is_paid,
            "premium" => plan_is_premium,
            // A server that doesn't say: offer it, and show its error if refused.
            _ => self != Provider::Xkiro,
        }
    }
}

/// Only https, as everywhere else in this app that sends a key somewhere.
/// A fake person's stored picture as something egui can draw: a link, one of the
/// app's own `bytes://` assets, or a file picked from the PC kept as base64 in
/// fake.json (see `crate::pictures`, which is what makes a picked GIF animate).
pub fn https(url: &str) -> Option<String> {
    crate::pictures::uri_of(url)
}

/// One fake conversation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FakeDm {
    /// Position in the list, which is what the reserved id is made from.
    pub slot: usize,
    /// What the DM list calls them.
    pub name: String,
    /// The handle underneath it (`@name`).
    pub username: String,
    /// Their picture, as an https link: a real user's avatar URL, a pasted link,
    /// or nothing (Discord's blurple default).
    pub avatar: String,
    /// How this one talks, when it is an AI conversation: sent as the system line
    /// ahead of the global personality, so two fake people can have two voices.
    pub personality: String,
    /// Their banner and accent, for when the profile is opened.
    pub banner: String,
    pub accent: Option<u32>,
    pub bio: String,
    pub pronouns: String,
    /// Badge icon links, shown on their profile row.
    pub badges: Vec<String>,
    /// Online dot: true green, false grey.
    pub online: bool,
    /// The lines they answer with, in order, cycling. Empty means they never
    /// answer, which is how a one-sided conversation is faked.
    pub replies: Vec<String>,
    /// Which reply is next.
    pub next: usize,
    /// Answered by the AI instead of the list above.
    pub ai: bool,
    /// "Member Since", typed however they like (2016-01-04, 4 March 2016, ...).
    /// It decides the person's id, which is where Discord's profile card reads
    /// that date from, and it is what makes an account look old or new.
    pub since: String,
    /// The transcript, oldest first. Rebuilt into the store on load and on open.
    pub log: Vec<FakeMsg>,
}

impl Default for FakeDm {
    fn default() -> Self {
        Self {
            slot: 0,
            name: "Someone".into(),
            username: "someone".into(),
            personality: String::new(),
            avatar: String::new(),
            banner: String::new(),
            accent: None,
            bio: String::new(),
            pronouns: String::new(),
            badges: Vec::new(),
            online: true,
            replies: Vec::new(),
            next: 0,
            ai: false,
            since: String::new(),
            log: Vec::new(),
        }
    }
}

impl FakeDm {
    /// Its reserved channel id.
    pub fn id(&self) -> Id {
        fake_id(self.slot)
    }

    /// The person on the other side, as the store wants it. `avatar` is a whole
    /// link, which `User::avatar_url` passes through rather than wrapping twice.
    pub fn user(&self, id: Id) -> User {
        User {
            id,
            username: if self.username.trim().is_empty() { self.name.clone() } else { self.username.clone() },
            global_name: (!self.name.trim().is_empty()).then(|| self.name.clone()),
            avatar: https(&self.avatar),
            banner: https(&self.banner),
            accent_color: self.accent,
            bio: (!self.bio.trim().is_empty()).then(|| self.bio.clone()),
            // The blurple default when there is no picture of theirs to show.
            discriminator: Some("5".to_string()),
            ..Default::default()
        }
    }

    /// The conversation, as a DM channel: the shape `dm_list()` selects on, and
    /// the one the chat header, the title bar and the members rail read.
    pub fn channel(&self) -> Channel {
        let id = self.id();
        Channel {
            id,
            kind: channel_kind::DM,
            guild_id: None,
            name: None,
            // The person, under the id their profile card will open them by.
            recipients: vec![self.user(self.person_id())],
            last_message_id: self.log.last().map(|m| fake_msg_id(m.turn)),
            is_message_request: false,
            ..Default::default()
        }
    }

    /// The other side's id. Discord's profile card reads "Member Since" out of the
    /// snowflake, so a person made to have joined in 2021 needs an id that says
    /// 2021 rather than a reserved one, which would read as the year 2153.
    pub fn person_id(&self) -> Id {
        match since_ms(&self.since) {
            Some(ms) => Id(Id::from_timestamp_ms(ms).0 | ((self.slot as u64) & 0x3FF) | 1),
            None => fake_id(self.slot),
        }
    }

    /// The person as the profile card wants them, built here. Asking Discord would
    /// answer 404 for an id it never issued, and the card would say
    /// "Couldn't load the full profile" under a face that looks perfectly real.
    pub fn profile(&self, me: &User) -> UserProfile {
        let id = self.person_id();
        let badges: Vec<ProfileBadge> = self
            .badges
            .iter()
            .map(|b| b.trim())
            .filter(|b| !b.is_empty())
            .map(|b| ProfileBadge {
                id: b.rsplit('/').next().unwrap_or(b).trim_end_matches(".png").to_string(),
                description: String::new(),
                icon: b.to_string(),
                link: None,
            })
            .collect();
        let joined = since_iso(&self.since);
        let mut meta = ProfileMeta {
            bio: (!self.bio.trim().is_empty()).then(|| self.bio.clone()),
            pronouns: (!self.pronouns.trim().is_empty()).then(|| self.pronouns.clone()),
            banner: https(&self.banner),
            accent_color: self.accent,
            theme_colors: self.accent.map(|a| vec![a, a]),
            ..Default::default()
        };
        let _ = &mut meta;
        UserProfile {
            user: self.user(id),
            user_profile: Some(meta),
            guild_member: Some(ProfileMember { joined_at: joined, ..Default::default() }),
            badges,
            premium_since: Some(String::new()),
            mutual_friends: vec![me.clone()],
            mutual_friends_count: Some(1),
            ..Default::default()
        }
    }

    /// The next canned line, and where the pointer moved to.
    pub fn take_reply(&mut self) -> Option<String> {
        if self.replies.is_empty() {
            return None;
        }
        let i = self.next % self.replies.len();
        self.next = self.next.wrapping_add(1);
        self.replies.get(i).cloned().filter(|s| !s.trim().is_empty())
    }
}

/// One message in a fake transcript.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FakeMsg {
    /// Whose turn it is: also what the reserved id is made from.
    pub turn: u64,
    /// false = you, true = them.
    pub them: bool,
    pub text: String,
    /// Shown as the message's time, exactly as Discord writes it (RFC 3339).
    pub at: String,
}

impl FakeMsg {
    /// As the store's message. Discord sends the author whole, so the two
    /// `User`s come in from the caller (the session account and this fake).
    pub fn message(&self, channel: Id, me: &User, them: &User) -> Message {
        Message {
            id: fake_msg_id(self.turn),
            channel_id: channel,
            author: if self.them { them.clone() } else { me.clone() },
            content: self.text.clone(),
            timestamp: self.at.clone(),
            ..Default::default()
        }
    }
}

/// A chat in the AI dock: the same transcript idea, kept apart from the fake DMs
/// so a conversation can be an AI chat without being a DM, until OntoDMS mounts
/// it as one (which copies it into a `FakeDm`'s log).
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiChat {
    pub id: u32,
    pub title: String,
    pub personality: String,
    pub model: String,
    pub log: Vec<FakeMsg>,
    /// Which DM this chat was mounted as, once it has been.
    pub mounted: Option<usize>,
}

/// Everything this file holds, in one file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Fake {
    pub list: Vec<FakeDm>,
    pub chats: Vec<AiChat>,
    pub active_chat: Option<u32>,
    /// The dock in the AI page: shown or folded away.
    pub dock: bool,
    pub next_chat: u32,
    /// Keys, one per provider. Never written to Discord's servers, and read only
    /// to build a request to that provider.
    pub keys: Vec<Key>,
    pub provider: Provider,
    /// Only used by `Provider::Custom`.
    pub base: String,
    pub model: String,
    /// Reply For Me (really beta): answer the newest direct message with the model,
    /// in the words you tell it to use. Off unless switched on in Settings.
    pub rfm_on: bool,
    /// How it should talk.
    pub rfm_personality: String,
    /// What it should get across. The signature under this one is always added.
    pub rfm_say: String,
    /// Which messages this has already answered, so one message gets one reply.
    pub rfm_answered: Vec<u64>,
    pub personality: String,
    /// What the last catalog call said, cached so the picker opens instantly:
    /// (provider label, id, display name, tier).
    #[serde(skip, default)]
    pub catalog: Vec<(String, String, String)>,
    /// A catalog or chat request is on its way.
    #[serde(skip, default)]
    pub busy: bool,
    /// The last thing that went wrong, said once under the picker.
    #[serde(skip, default)]
    pub notice: String,
    /// The FakeConvos editor is open on this slot.
    #[serde(skip, default)]
    pub ui_edit: Option<usize>,
    #[serde(skip, default)]
    pub ui_new_name: String,
    /// What is typed into the AI box.
    #[serde(skip, default)]
    pub ui_draft: String,
    /// The model dropdown is open.
    #[serde(skip, default)]
    pub ui_models: bool,
    /// Whether this account may call the paid tiers. The provider's catalog is the
    /// same list for everyone, so this is what keeps a free plan from being shown
    /// a model it will be refused.
    pub paid: bool,
    /// A profile lookup asked for from the FakeConvos editor: (slot, user id).
    #[serde(skip, default)]
    pub pending_fetch: Option<(usize, Id)>,
    /// Kept between frames so the fields actually take what is typed. A local
    /// `String` made in the layout is thrown away every frame, so a character
    /// appeared for one frame and vanished: the field looked untypeable.
    #[serde(skip, default)]
    pub ui_line: String,
    #[serde(skip, default)]
    pub ui_query: String,
    #[serde(skip, default)]
    pub ui_badge: String,
    /// Which side the next transcript line is from (true: them).
    #[serde(skip, default)]
    pub ui_them: bool,
}

/// One provider's key.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Key {
    pub provider: Provider,
    pub value: String,
}

impl Fake {
    /// A saved list read back, whatever state the file is in.
    fn read(path: &std::path::Path) -> Option<Self> {
        let b = std::fs::read(path).ok()?;
        serde_json::from_slice(&b).ok()
    }

    pub fn load() -> Self {
        let Some(dir) = crate::paths::config_dir() else { return Self::default() };
        match Self::read(&dir.join(FILE)) {
            // What the file says, even when it says nothing: an emptied list is what
            // deleting every conversation writes, and it must stay deleted.
            Some(f) => f,
            // No file, or one that won't parse. The backup is the last list that had
            // something in it, which is the difference between a bad save and losing
            // an afternoon of work.
            None => match Self::read(&dir.join(BACKUP)) {
                Some(f) => {
                    let out = f.clone();
                    out.save();
                    f
                }
                None => Self::default(),
            },
        }
    }

    pub fn save(&self) {
        let Some(dir) = crate::paths::config_dir() else { return };
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let tmp = dir.join(format!("{FILE}.tmp"));
            if std::fs::write(&tmp, &json).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join(FILE));
            }
            // Only ever a list with something in it, so the copy can't be wiped by a
            // save that ran while everything was being deleted.
            if !self.list.is_empty() {
                let btmp = dir.join(format!("{BACKUP}.tmp"));
                if std::fs::write(&btmp, json).is_ok() {
                    let _ = std::fs::rename(&btmp, dir.join(BACKUP));
                }
            }
        }
    }

    /// Whether this channel id is one of ours: the fetch and send guards ask, so
    /// nothing about a fake conversation ever reaches Discord.
    pub fn is_fake(&self, id: Id) -> bool {
        self.list.iter().any(|f| f.id() == id || f.person_id() == id)
    }

    /// Which conversation a person's id belongs to, so their profile can be served
    /// from fake.json instead of asked of Discord.
    pub fn slot_of_user(&self, id: Id) -> Option<usize> {
        self.list.iter().find(|f| f.person_id() == id || f.id() == id).map(|f| f.slot)
    }

    pub fn get(&self, slot: usize) -> Option<&FakeDm> {
        self.list.iter().find(|f| f.slot == slot)
    }

    pub fn get_mut(&mut self, slot: usize) -> Option<&mut FakeDm> {
        self.list.iter_mut().find(|f| f.slot == slot)
    }

    /// Add a conversation in the first free slot.
    pub fn add(&mut self, mut dm: FakeDm) -> Option<usize> {
        if self.list.len() >= MAX_FAKE {
            self.notice = format!("{} fake conversations is the limit.", MAX_FAKE);
            return None;
        }
        let taken: Vec<usize> = self.list.iter().map(|f| f.slot).collect();
        dm.slot = (0..MAX_FAKE).find(|i| !taken.contains(i))?;
        let slot = dm.slot;
        self.list.push(dm);
        self.save();
        Some(slot)
    }

    pub fn remove(&mut self, slot: usize) {
        self.list.retain(|f| f.slot != slot);
        if self.ui_edit == Some(slot) {
            self.ui_edit = None;
        }
        self.save();
    }

    pub fn key(&self, p: Provider) -> &str {
        self.keys.iter().find(|k| k.provider == p).map(|k| k.value.as_str()).unwrap_or("")
    }

    pub fn set_key(&mut self, p: Provider, value: &str) {
        let v = value.trim().to_string();
        match self.keys.iter_mut().find(|k| k.provider == p) {
            Some(k) => k.value = v,
            None => self.keys.push(Key { provider: p, value: v }),
        }
        self.save();
    }

    /// The conversation the AI dock is on, or the first one.
    pub fn chat_mut(&mut self) -> Option<&mut AiChat> {
        let id = self.active_chat.or_else(|| self.chats.first().map(|c| c.id))?;
        self.chats.iter_mut().find(|c| c.id == id)
    }

    pub fn new_chat(&mut self) -> u32 {
        let id = self.next_chat;
        self.next_chat = self.next_chat.wrapping_add(1);
        self.chats.push(AiChat { id, title: format!("Chat {}", self.chats.len() + 1), personality: self.personality.clone(), model: self.model.clone(), log: Vec::new(), mounted: None });
        self.active_chat = Some(id);
        self.save();
        id
    }

    /// The history a model needs: the persona first, then the turns in order.
    /// xKiro's docs are explicit that the API is stateless — the whole history is
    /// resent each turn — and that a long conversation therefore costs more per
    /// turn, so this stops at the last `MAX_TURNS` exchanges.
    /// Ask the model to answer a fake conversation, from that conversation's own
    /// transcript. This is what makes the DM carry on as a conversation: a stale
    /// snapshot of the chat meant the provider was handed the same short history
    /// every single turn and greeted you again each time.
    /// The system line Reply For Me sends: what to say, how to say it, and the
    /// signature that tells the other person they are talking to a program.
    pub fn rfm_chat(&self, who: &str, latest: &str) -> AiChat {
        let mut system = String::new();
        if !self.rfm_personality.trim().is_empty() {
            system.push_str("How to talk: ");
            system.push_str(self.rfm_personality.trim());
            system.push('\n');
        }
        if !self.rfm_say.trim().is_empty() {
            system.push_str("What to get across: ");
            system.push_str(self.rfm_say.trim());
            system.push('\n');
        }
        system.push_str(&format!("You are answering a direct message to {who} on Discord. Keep it short and human, and end every answer with this line exactly, because the person on the other side must know they are talking to a program: {ROHIE_TAG}"));
        AiChat {
            id: 0,
            title: who.to_string(),
            personality: system,
            model: self.model.clone(),
            log: vec![FakeMsg { turn: 0, them: true, text: latest.to_string(), at: String::new() }],
            mounted: None,
        }
    }

    pub fn request_dm(&mut self, dm: &FakeDm) -> Option<(String, Vec<(String, String)>, serde_json::Value)> {
        let chat = AiChat {
            id: 0,
            title: dm.name.clone(),
            personality: if dm.personality.trim().is_empty() { self.personality.clone() } else { format!("{}\n{}", self.personality.trim(), dm.personality.trim()) },
            model: self.model.clone(),
            log: dm.log.clone(),
            mounted: Some(dm.slot),
        };
        self.request(&chat)
    }

    pub fn history(chat: &AiChat, max_turns: usize) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if !chat.personality.trim().is_empty() {
            out.push(("system".to_string(), chat.personality.trim().to_string()));
        }
        let skip = chat.log.len().saturating_sub(max_turns);
        for m in chat.log.iter().skip(skip) {
            out.push((if m.them { "assistant".to_string() } else { "user".to_string() }, m.text.clone()));
        }
        out
    }

    /// The body to send, and the URL it goes to. None when the model or the key
    /// is missing, with the reason in `notice`.
    pub fn request(&mut self, chat: &AiChat) -> Option<(String, Vec<(String, String)>, serde_json::Value)> {
        let model = if chat.model.trim().is_empty() { self.model.clone() } else { chat.model.clone() };
        if model.trim().is_empty() {
            self.notice = "Pick a model first (the gear).".to_string();
            return None;
        }
        let Some(url) = self.provider.chat_url(&self.base, model.trim()) else {
            self.notice = "A custom server needs its https:// base URL.".to_string();
            return None;
        };
        let key = self.key(self.provider).to_string();
        if key.is_empty() {
            self.notice = format!("{} needs an API key.", self.provider.label());
            return None;
        }
        let (name, prefix) = self.provider.auth_header();
        let mut headers = vec![(name.to_string(), format!("{prefix}{key}")), ("Content-Type".to_string(), "application/json".to_string())];
        if self.provider == Provider::OpenRouter {
            // OpenRouter asks for these on every request; they say what is
            // calling, and cost nothing to send.
            headers.push(("HTTP-Referer".to_string(), "https://github.com/nananqj96-cloud/luai".to_string()));
            headers.push(("X-Title".to_string(), "Discord Rohie".to_string()));
        }
        let history = Self::history(chat, 40);
        let body = match self.provider {
            Provider::Gemini => {
                let mut contents: Vec<serde_json::Value> = Vec::new();
                let mut system = String::new();
                for (role, text) in history {
                    if role == "system" {
                        system = text;
                        continue;
                    }
                    contents.push(serde_json::json!({ "role": if role == "assistant" { "model" } else { "user" }, "parts": [{ "text": text }] }));
                }
                let mut root = serde_json::json!({ "contents": contents });
                if !system.is_empty() {
                    root["systemInstruction"] = serde_json::json!({ "parts": [{ "text": system }] });
                }
                root
            }
            _ => serde_json::json!({ "model": model, "messages": history.iter().map(|(r, c)| serde_json::json!({ "role": r, "content": c })).collect::<Vec<_>>() }),
        };
        Some((url, headers, body))
    }

    /// Pull the answer out of whatever came back. Tolerant on purpose: all four
    /// shapes are tried, since a proxy in front of a custom server may answer in
    /// either dialect, and unknown fields are ignored (as xKiro's docs advise).
    pub fn parse_reply(provider: Provider, v: &serde_json::Value) -> Option<String> {
        let text = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
        match provider {
            Provider::Gemini => {
                let part = v["candidates"].get(0)?["content"]["parts"].as_array()?.iter().find_map(|p| p["text"].as_str()).unwrap_or("");
                text(part).or_else(|| text(v["error"]["message"].as_str().unwrap_or("")))
            }
            _ => {
                let openai = v["choices"].get(0)?["message"]["content"].as_str().unwrap_or("");
                if let Some(t) = text(openai) {
                    return Some(t);
                }
                // Anthropic's `/v1/messages` shape, which xKiro also answers in.
                let anthropic = v["content"].as_array()?.iter().find_map(|b| b["text"].as_str()).unwrap_or("");
                text(anthropic).or_else(|| text(v["error"]["message"].as_str().unwrap_or("")))
            }
        }
    }

    /// The catalog that came back, filtered to what this account may call.
    ///
    /// `GET /v1/models` is public and identical for everyone, so the tier field
    /// is the only thing that says what a Free plan may use — filtering here is
    /// what keeps a free account's picker to free models instead of a 403 later.
    pub fn parse_models(provider: Provider, v: &serde_json::Value, paid: bool, premium: bool) -> Vec<(String, String, String)> {
        // Gemini nests its list differently (`{ "models": [...] }`, with `name`
        // prefixed by "models/"); the OpenAI-shaped ones use `{ "data": [...] }`.
        let list = match provider {
            Provider::Gemini => v["models"].as_array().cloned().unwrap_or_default(),
            _ => v["data"].as_array().cloned().unwrap_or_else(|| v["models"].as_array().cloned().unwrap_or_default()),
        };
        let mut out = Vec::new();
        for m in list {
            let raw_id = m["id"].as_str().or_else(|| m["name"].as_str()).unwrap_or("").to_string();
            if raw_id.is_empty() {
                continue;
            }
            let id = raw_id.strip_prefix("models/").unwrap_or(&raw_id).to_string();
            let name = m["display_name"]
                .as_str()
                .or_else(|| m["name"].as_str().filter(|_| provider == Provider::Xkiro))
                .or_else(|| m["summary"].as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&id)
                .to_string();
            let tier = m["access_tier"].as_str().unwrap_or("").to_string();
            if !provider.allows(&tier, paid, premium) {
                continue;
            }
            out.push((id, name, tier));
        }
        out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        out.truncate(400);
        out
    }
}
