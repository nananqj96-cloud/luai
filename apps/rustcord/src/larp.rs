//! BadgeForge, LocalNitro and Account Larp: RustCord's client-side cosmetics.
//!
//! None of this writes to Discord. A badge toggled on here, a Nitro feature
//! unlocked here and a larp account worn here change only what *this* copy of
//! RustCord draws; the server never hears about it and nobody else can see it.
//! That is the whole point of a larp, and it is also the limit of it: a badge
//! you forged is not on your profile when someone opens Discord in a browser,
//! and a 4000-character message is still refused by the API when your account
//! has no Nitro (LocalNitro lets RustCord *let you type it*; Discord still
//! decides whether to take it).
//!
//! The state lives in `larp.json` beside `accounts.json` in the config folder.
//! Tokens are never part of it: a larp account is not a login, so it has no
//! entry in the OS credential store and never appears in `accounts::all_logins`.
//!
//! Every effect here is behind the Terms of Service gate ([`Larp::ready`]):
//! using a client that is not Discord's breaks their own rules, and RustCord
//! says so before any of it does anything.

use discord::model::{Id, ProfileBadge, User};
use serde::{Deserialize, Serialize};

const FILE: &str = "larp.json";

/// Ids for larp accounts. Discord's snowflakes have the milliseconds since its
/// epoch (2015-01-01) in the top 41 bits, so an id this high would have been
/// made around the year 2153 and cannot belong to a real account. The switcher
/// needs *an* id per entry; it never talks to the API with one.
const LARP_ID_TOP: u64 = u64::MAX;

/// The id of the `index`th larp account.
pub fn larp_id(index: usize) -> Id {
    Id(LARP_ID_TOP.saturating_sub(index as u64))
}

/// Larp accounts count against nothing, but a switcher with 50 rows is useless.
pub const MAX_LARP: usize = 12;

/// A badge BadgeForge puts on the profile. Its name and icon come from
/// Discord's own badge API (`/users/@me/badges`), which is what the "Your
/// badges" window already reads, so the artwork is the real artwork and not a
/// guess made up here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ForgedBadge {
    /// Discord's badge id, e.g. `premium` or `premium_tenure_12_month_v2`.
    pub id: String,
    pub name: String,
    pub description: String,
    /// The badge icon hash: `https://cdn.discordapp.com/badge-icons/{icon}.png`.
    /// Empty for a hand-added badge with no artwork.
    pub icon: String,
    /// Tiers (`year_one`, `12_month`, …) when the badge has them.
    pub tier: Option<String>,
}

impl ForgedBadge {
    /// As one of the badges the profile row draws.
    pub fn profile(&self) -> ProfileBadge {
        ProfileBadge { id: self.id.clone(), description: self.name.clone(), icon: self.icon.clone(), link: None }
    }

    pub fn has_art(&self) -> bool {
        !self.icon.is_empty()
    }
}

/// What LocalNitro pretends you have. One switch per Nitro feature, so a
/// feature that annoys you can be put back down without losing the rest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NitroUnlocks {
    /// The master switch. Off, nothing in here does anything.
    pub enabled: bool,
    /// Animated emoji, stickers and avatar decorations play anywhere.
    pub animated: bool,
    /// Other servers' emoji are usable, and the picker shows them.
    pub external_emoji: bool,
    /// Stickers from every pack.
    pub stickers: bool,
    /// The 4000-character message box (Discord still refuses the send without
    /// a real subscription, but RustCord stops refusing the typing).
    pub long_messages: bool,
    /// The bigger upload limit, in megabytes (10 without Nitro).
    pub upload_mb: u32,
    /// Profile banners, colours and themes.
    pub banner: bool,
    /// Profile effects and frames.
    pub collectibles: bool,
    /// Display name styles: the font, the effect and the gradient colour.
    pub name_styles: bool,
    /// Animated avatars.
    pub animated_avatar: bool,
    /// HD Go Live and camera quality.
    pub hd_video: bool,
    /// Soundboard sounds from other servers.
    pub soundboard: bool,
    /// Client themes (Settings → Appearance's Nitro ones).
    pub client_themes: bool,
    /// Per-server profiles (server tag and member list cosmetics).
    pub server_profiles: bool,
}

impl Default for NitroUnlocks {
    /// The tab's name is LocalNitro, so it starts with everything unlocked;
    /// `enabled` is off until the Terms of Service notice has been accepted.
    fn default() -> Self {
        Self {
            enabled: true,
            animated: true,
            external_emoji: true,
            stickers: true,
            long_messages: true,
            upload_mb: 500,
            banner: true,
            collectibles: true,
            name_styles: true,
            animated_avatar: true,
            hd_video: true,
            soundboard: true,
            client_themes: true,
            server_profiles: true,
        }
    }
}

impl NitroUnlocks {
    /// The Nitro tier these unlocks stand in for: 2 (full Nitro), or 0 when the
    /// master switch is off. Gates that compare `premium_type` read this.
    pub fn premium_type(&self) -> u8 {
        if self.enabled {
            2
        } else {
            0
        }
    }
}

/// A made-up account: what the switcher shows and what wearing it draws.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LarpAccount {
    /// Stable key (`larp-<counter>`), so deleting one doesn't rename the rest.
    pub key: String,
    /// The username under the display name (`name` in Discord's terms).
    pub username: String,
    /// The display name; empty falls back to `username`.
    pub display: String,
    pub pronouns: String,
    pub bio: String,
    /// The profile icon: an `https://` link used as it is, or a picked file's
    /// bytes as base64 (so it keeps working when the file is gone). Empty, and
    /// Discord's own default avatar is drawn, as for an account with no picture.
    pub avatar_url: String,
    /// Where `avatar_url`'s bytes came from, kept only to name the picture.
    pub avatar_file: String,
    /// The profile banner, as a link or as base64.
    pub banner_url: String,
    pub accent: Option<u32>,
    pub badges: Vec<ForgedBadge>,
    /// Wears Nitro too (`premium_type` 2 while this one is on).
    pub nitro: bool,
}

impl LarpAccount {
    /// The name to show: the display name, or the username without one.
    pub fn shown(&self) -> &str {
        if self.display.trim().is_empty() {
            &self.username
        } else {
            &self.display
        }
    }

    /// As a `User`, for the switcher's rows and the shared avatar helpers. The
    /// id is a reserved one (see [`larp_id`]), never a real account's.
    pub fn user(&self, id: Id) -> User {
        User {
            id,
            username: if self.username.trim().is_empty() { "larp".to_string() } else { self.username.clone() },
            global_name: (!self.display.trim().is_empty()).then(|| self.display.clone()),
            avatar: None,
            premium_type: self.nitro.then_some(2),
            banner: self.banner_url.as_str().strip_prefix("https://").map(|_| self.banner_url.clone()),
            accent_color: self.accent,
            bio: (!self.bio.trim().is_empty()).then(|| self.bio.clone()),
            ..Default::default()
        }
    }

    /// Its picture, when it's a link an image loader can reach (a picked file
    /// is base64, which only `ui::larp::paint_avatar` can draw).
    pub fn avatar_link(&self) -> Option<&str> {
        (self.avatar_url.starts_with("http://") || self.avatar_url.starts_with("https://")).then_some(self.avatar_url.as_str())
    }

    /// Its banner, when it's a link an image loader can reach.
    pub fn banner_link(&self) -> Option<&str> {
        (self.banner_url.starts_with("https://") || self.banner_url.starts_with("http://")).then_some(self.banner_url.as_str())
    }
}

/// Everything this file is about, in one place.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Larp {
    /// BadgeForge: the badges on the real profile.
    pub badges: Vec<ForgedBadge>,
    /// LocalNitro.
    pub nitro: NitroUnlocks,
    /// Account Larp: the made-up accounts, in switcher order.
    pub accounts: Vec<LarpAccount>,
    /// Which one is being worn (its `key`); None wears the real account.
    pub active: Option<String>,
    /// The Terms of Service notice has been read (see [`Larp::ready`]).
    pub tos_accepted: bool,
    /// A counter for `larp-<n>` keys, so a deleted account's key is not reused.
    pub next: u32,
    /// Not saved: `store.me` as it was before a larp account was worn, so
    /// taking it off can put the real one back.
    #[serde(skip, default)]
    real: Option<User>,
    /// Not saved either: what the pages have open.
    #[serde(skip, default)]
    pub ui_edit: Option<String>,
    #[serde(skip, default)]
    pub ui_search: String,
    #[serde(skip, default)]
    pub ui_new_id: String,
    #[serde(skip, default)]
    pub ui_new_icon: String,
    #[serde(skip, default)]
    pub ui_ack: bool,
    /// The Terms of Service notice is on screen.
    #[serde(skip, default)]
    pub notice_open: bool,
}

impl Larp {
    pub fn load() -> Self {
        let Some(dir) = crate::paths::config_dir() else { return Self::default() };
        match std::fs::read(dir.join(FILE)) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let Some(dir) = crate::paths::config_dir() else { return };
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let tmp = dir.join(format!("{FILE}.tmp"));
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join(FILE));
            }
        }
    }

    /// Whether any of it may do anything: nothing here works before the
    /// Terms of Service notice has been accepted.
    pub fn ready(&self) -> bool {
        self.tos_accepted
    }

    // ---- BadgeForge -----------------------------------------------------------

    /// The badges to add to a profile row: the ones BadgeForge has switched on
    /// that the account doesn't already really have (an earned badge keeps its
    /// own artwork and isn't drawn twice).
    pub fn forged_for(&self, real: &[ProfileBadge]) -> Vec<ProfileBadge> {
        if !self.ready() {
            return Vec::new();
        }
        self.badges.iter().filter(|b| !b.id.is_empty() && !real.iter().any(|r| r.id == b.id)).map(|b| b.profile()).collect()
    }

    /// What to put on your profile's badge row: your real badges in Discord's
    /// order with the forged ones after them, or (while a larp account is being
    /// worn) that account's list on its own — a larp is a different person, so
    /// yours aren't theirs to wear.
    pub fn row_badges(&self, real: &[ProfileBadge]) -> Vec<ProfileBadge> {
        if !self.ready() {
            return real.to_vec();
        }
        match self.active_account() {
            Some(a) => a.badges.iter().filter(|b| !b.id.is_empty()).map(|b| b.profile()).collect(),
            None => {
                let mut row = real.to_vec();
                row.extend(self.forged_for(real));
                row
            }
        }
    }

    /// The badges to add to Discord's own badge list for your profile: the
    /// forged ones, or the worn account's instead of yours.
    pub fn extra_infos(&self) -> Vec<ForgedBadge> {
        if !self.ready() {
            return Vec::new();
        }
        match self.active_account() {
            Some(a) => a.badges.clone(),
            None => self.badges.clone(),
        }
    }

    // ---- LocalNitro -----------------------------------------------------------

    /// The Nitro tier to act as: `premium_type` for the gates that read it
    /// straight off the account.
    pub fn premium_type(&self, real: Option<u8>) -> u8 {
        if self.ready() && self.nitro.enabled {
            self.nitro.premium_type()
        } else {
            real.unwrap_or(0)
        }
    }

    /// Whether LocalNitro is standing in for one named feature: the master
    /// switch on, and that one's own switch on too. `real` is what the account
    /// actually has, which always counts.
    pub fn unlocks(&self, real: u8, f: impl Fn(&NitroUnlocks) -> bool) -> bool {
        real > 0 || (self.nitro_on() && f(&self.nitro))
    }

    /// Whether LocalNitro is doing anything at all.
    pub fn nitro_on(&self) -> bool {
        self.ready() && self.nitro.enabled
    }

    /// The upload limit to use, in bytes (Discord: 10 MiB without Nitro).
    pub fn upload_bytes(&self) -> u64 {
        if self.nitro_on() && self.nitro.upload_mb > 10 {
            self.nitro.upload_mb as u64 * 1024 * 1024
        } else {
            10 * 1024 * 1024
        }
    }

    // ---- Account Larp ---------------------------------------------------------

    /// The account being worn, if any.
    pub fn active_account(&self) -> Option<&LarpAccount> {
        if !self.ready() {
            return None;
        }
        self.active.as_deref().and_then(|k| self.accounts.iter().find(|a| a.key == k))
    }

    /// Whether `id` belongs to a larp account (so a switch is never taken for
    /// a login and no token is ever looked up for it).
    pub fn is_larp(&self, id: Id) -> bool {
        self.index_of(id).is_some()
    }

    /// Which entry a switcher id stands for.
    pub fn index_of(&self, id: Id) -> Option<usize> {
        (0..self.accounts.len()).find(|i| larp_id(*i) == id)
    }

    /// The account a switcher id stands for.
    pub fn account(&self, id: Id) -> Option<&LarpAccount> {
        self.index_of(id).map(|i| &self.accounts[i])
    }

    /// The account being worn, by switcher id (None: the real one).
    pub fn worn_id(&self) -> Option<Id> {
        self.active.as_deref().and_then(|k| self.id_of(k))
    }

    pub fn id_of(&self, key: &str) -> Option<Id> {
        self.accounts.iter().position(|a| a.key == key).map(larp_id)
    }

    /// A new, plainly-named account to edit.
    pub fn create(&mut self) -> Option<&mut LarpAccount> {
        if self.accounts.len() >= MAX_LARP {
            return None;
        }
        self.next += 1;
        self.accounts.push(LarpAccount { key: format!("larp-{}", self.next), username: format!("larp{}", self.next), display: String::new(), nitro: true, ..Default::default() });
        self.save();
        self.accounts.last_mut()
    }

    /// A new, plainly-named account, and its key.
    pub fn create_account(&mut self) -> String {
        self.next += 1;
        let key = format!("larp-{}", self.next);
        self.accounts.push(LarpAccount { key: key.clone(), username: key.replace('-', ""), display: String::new(), nitro: true, ..Default::default() });
        self.save();
        key
    }

    /// Save an edit back over the account it came from.
    pub fn update(&mut self, account: &LarpAccount) {
        let Some(i) = self.accounts.iter().position(|a| a.key == account.key) else { return };
        if &self.accounts[i] != account {
            self.accounts[i] = account.clone();
            self.save();
        }
    }

    pub fn remove(&mut self, key: &str) {
        self.accounts.retain(|a| a.key != key);
        if self.active.as_deref() == Some(key) {
            self.active = None;
        }
        self.save();
    }


    /// Put a larp account on: remember the real one, and draw this instead.
    /// Returns false when there is no such account.
    pub fn wear(&mut self, key: &str, me: &mut Option<User>) -> bool {
        let Some(account) = self.accounts.iter().find(|a| a.key == key).cloned() else { return false };
        if self.active.as_deref() != Some(key) {
            self.real = me.clone();
        }
        self.active = Some(key.to_string());
        if let Some(me) = me.as_mut() {
            // The id stays yours: messages you sent, your unread counts and
            // every store lookup are keyed by it, and inventing one would
            // untie all of that. The name, the picture and the cosmetics are
            // what a larp is about, so those change.
            me.username = if account.username.trim().is_empty() { "larp".to_string() } else { account.username.clone() };
            me.global_name = (!account.display.trim().is_empty()).then(|| account.display.clone());
            // A picked file isn't a URL, so the picture the app draws comes
            // from ui::larp's own avatar painter, not from this field.
            me.avatar = None;
            me.bio = (!account.bio.trim().is_empty()).then(|| account.bio.clone());
            me.banner = account.banner_link().map(str::to_string);
            me.accent_color = account.accent;
            me.premium_type = account.nitro.then_some(2).or_else(|| self.nitro.enabled.then_some(2));
        }
        self.save();
        true
    }

    /// Take it off: the real account comes back. `me` is the account READY
    /// gave, which the caller has.
    pub fn unwear(&mut self, me: &mut Option<User>) {
        if self.active.take().is_some() {
            if let Some(real) = self.real.take() {
                *me = Some(real);
            }
            self.save();
        }
    }

    /// Put the worn account's name and picture back after READY, which brings
    /// the real ones with it.
    pub fn refresh(&self, me: &mut Option<User>) {
        let Some(account) = self.active_account() else { return };
        let Some(me) = me.as_mut() else { return };
        me.username = if account.username.trim().is_empty() { "larp".to_string() } else { account.username.clone() };
        me.global_name = (!account.display.trim().is_empty()).then(|| account.display.clone());
        me.avatar = None;
        me.banner = account.banner_link().map(str::to_string);
        me.accent_color = account.accent;
        me.premium_type = account.nitro.then_some(2).or_else(|| self.nitro_on().then_some(2));
    }
}
