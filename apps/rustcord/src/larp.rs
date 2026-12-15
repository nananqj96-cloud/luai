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

use crate::ui::badges::BadgeInfo;
use discord::model::{DisplayNameStyle, Id, ProfileBadge, User, UserProfile};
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

/// The legacy-discriminator value that puts a larp account on one of Discord's
/// five default avatars: from its key, never 0 (which Discord reads as a brand-new
/// username system account and hashes out of the id instead), and different for
/// different keys so accounts without a picture of their own can be told apart.
pub fn default_avatar_seed(key: &str) -> u64 {
    let mut h: u64 = 5381;
    for b in key.as_bytes() {
        h = h.wrapping_mul(33).wrapping_add(*b as u64);
    }
    1 + h % 5
}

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
    /// The profile icon: a link used as it is, or a picked file's bytes as base64
    /// (so it keeps working when the file is gone). Empty, and Discord's own default
    /// avatar is drawn, as for an account with no picture. Either form reaches egui
    /// through [`LarpAccount::avatar_uri`].
    pub avatar_url: String,
    /// Where `avatar_url`'s bytes came from, kept only to name the picture.
    pub avatar_file: String,
    /// The profile banner, as a link or as base64.
    pub banner_url: String,
    pub accent: Option<u32>,
    pub badges: Vec<ForgedBadge>,
    /// Wears Nitro too (`premium_type` 2 while this one is on).
    pub nitro: bool,
    /// The cosmetics THIS account wears, as its own set: a name style, a banner, an
    /// effect, a frame, a join date. A profile that never got one wears nothing —
    /// the global [`Larp::look`] is only ever the real account's, so dressing one
    /// profile up cannot dress up the others.
    pub look: Option<Look>,
    /// Which Nitro perks this account wears. `None`: the global switches.
    pub unlocks: Option<NitroUnlocks>,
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
            // Its own picture when it has one that is a link; a picked file is
            // base64, which only ui::larp's painter can draw.
            avatar: self.avatar_uri(),
            // Discord picks its default avatar from the legacy discriminator
            // (`d % 5`). Every account used to ask for the same one, so two larp
            // accounts with no picture of their own were the same blurple face —
            // each now gets its own, chosen from its key and stable across runs.
            discriminator: Some(default_avatar_seed(&self.key).to_string()),
            premium_type: self.nitro.then_some(2),
            banner: crate::pictures::uri_of(&self.banner_url),
            accent_color: self.accent,
            bio: (!self.bio.trim().is_empty()).then(|| self.bio.clone()),
            ..Default::default()
        }
    }

    /// Its picture as something egui can draw: a link as it is, or, for a picked
    /// file, the `bytes://` address its stored base64 was registered under.
    pub fn avatar_uri(&self) -> Option<String> {
        crate::pictures::uri_of(&self.avatar_url)
    }

    /// Its banner, the same way. A picked GIF works here too, because the bytes go
    /// through egui's own decoders rather than a URL that has to end in `.png`.
    pub fn banner_uri(&self) -> Option<String> {
        crate::pictures::uri_of(&self.banner_url)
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
    /// LocalNitro's own copy of the cosmetics Discord won't save for a free
    /// account (see [`Look`]).
    pub look: Look,
    /// Not saved: `store.me` as it was before a larp account was worn, so
    /// taking it off can put the real one back.
    #[serde(skip, default)]
    real: Option<User>,
    /// Not saved: the same for the cached "my profile" reply. The profile card
    /// is drawn from Discord's `/users/{id}` answer rather than from the session
    /// user, so without this a larp shows the real bio and pronouns.
    #[serde(skip, default)]
    real_profile: Option<UserProfile>,
    /// Not saved: where you were looking when a larp account was put on, so
    /// taking it off can put the open channel back. Wearing one hides the
    /// conversations that belong to the real account, so nothing may stay on
    /// screen from them.
    #[serde(skip, default)]
    pub view: Option<(Option<Id>, Option<Id>, bool)>,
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
    /// The accent colour box's own text, and which account it belongs to. Kept
    /// here because the editor rebuilds its copy of the account each frame: a
    /// box that re-derived its text from `accent` emptied itself on every
    /// keystroke, since `#586` is not a colour yet.
    #[serde(skip, default)]
    pub ui_hex: String,
    #[serde(skip, default)]
    pub ui_hex_key: Option<String>,
    /// The Terms of Service notice is on screen.
    #[serde(skip, default)]
    pub notice_open: bool,
}

/// What LocalNitro keeps for itself because the API answers for the account
/// you really have: a name style, a banner, a decoration. Discord refuses to
/// save these for a free account, so they are stored here and RustCord draws
/// them — on this PC, for you, and for nobody else.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub style: Option<DisplayNameStyle>,
    pub banner: Option<String>,
    pub accent: Option<u32>,
    pub decoration: Option<String>,
    pub effect: Option<String>,
    pub nameplate: Option<String>,
    pub theme: Option<Vec<u32>>,
    /// The day this profile says it joined Discord, typed by hand (`2014`,
    /// `8 Apr 2014`): the card prints it instead of the date baked into the id,
    /// which cannot carry anything before 2015.
    pub since: Option<String>,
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

    /// Put this program's forgeries on Discord's own badge list, the way the
    /// "Your badges" page and a profile row read it.
    ///
    /// A forged badge whose id the API already listed is *promoted* to earned
    /// there rather than added a second time: that keeps Discord's real name,
    /// description and artwork and moves it into the page's earned column, which
    /// is the whole point. Only a badge the list doesn't have (a retired one, a
    /// hand-typed key) is appended as an invention of ours.
    pub fn apply_to_list(&self, all: &mut Vec<BadgeInfo>) {
        if !self.ready() {
            return;
        }
        for b in self.extra_infos() {
            if b.id.is_empty() {
                continue;
            }
            let hit = all.iter_mut().find(|x| x.id.to_string() == b.id || x.tiers.iter().any(|t| t.key == b.id) || x.name.eq_ignore_ascii_case(&b.name));
            match hit {
                Some(x) => {
                    x.owned = true;
                    x.hidden = false;
                    if x.icon.is_none() {
                        x.icon = b.has_art().then(|| b.icon.clone());
                    }
                }
                None => all.push(BadgeInfo::forged(&b)),
            }
        }
    }

    /// The cosmetics LocalNitro stands in for, onto a user (the session one, or
    /// the one a profile reply carries). Only what has been chosen is written, so
    /// an account's own real values survive.
    fn apply_look(&self, u: &mut User) {
        if !self.nitro_on() {
            return;
        }
        let l = self.worn_look();
        if l.style.is_some() {
            u.display_name_styles = l.style.clone();
        }
        if l.banner.is_some() {
            u.banner = l.banner.clone();
        }
        if l.accent.is_some() {
            u.accent_color = l.accent;
        }
        if l.decoration.as_deref().is_some_and(|a| !a.trim().is_empty()) {
            u.avatar_decoration_data = l.decoration.as_ref().map(|asset| discord::model::AvatarDecoration { asset: asset.clone(), sku_id: Some(Id(0)) });
        }
        // The nameplate: the profile editor keeps it as an asset name, and the card
        // paints a nameplate out of `collectibles`, so that is where it goes. Nothing
        // read this before, which is why a chosen nameplate never appeared anywhere.
        if let Some(plate) = l.nameplate.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
            u.collectibles = Some(discord::model::Collectibles {
                nameplate: Some(discord::model::Nameplate { asset: plate.to_string(), palette: None, label: None, sku_id: plate.parse::<u64>().ok().map(Id) }),
            });
        }
    }

    /// Keep the cached "my profile" reply in step with what is being worn.
    ///
    /// The profile card is drawn from Discord's `/users/{id}` answer, not from
    /// the session user, so a larp account put on with [`Larp::wear`] would leave
    /// the real name, bio and pronouns on screen when you clicked your own
    /// picture. This writes the persona over that reply, keeps the real one to
    /// put back, and runs every frame because a reply that lands after the switch
    /// (READY re-fetches the profile) would otherwise restore the real account.
    pub fn sync_profile(&mut self, own: Option<&mut UserProfile>) {
        let account = self.active_account().cloned();
        let Some(p) = own else {
            // No reply cached (yet): drop the stashed one so the next reply is
            // dressed up when it arrives rather than left as it came from Discord.
            if account.is_none() {
                self.real_profile = None;
            }
            return;
        };
        let Some(a) = account.filter(|_| self.ready()) else {
            if let Some(real) = self.real_profile.take() {
                *p = real;
            }
            self.apply_nitro(p);
            return;
        };
        if self.real_profile.is_none() {
            self.real_profile = Some(p.clone());
        }
        // What the persona says, onto the reply's own user: its id stays, so
        // unread counts and every store lookup still resolve.
        let mut dressed = a.user(Id(0));
        self.apply_look(&mut dressed);
        let u = &mut p.user;
        u.username.clone_from(&dressed.username);
        u.global_name.clone_from(&dressed.global_name);
        u.avatar.clone_from(&dressed.avatar);
        u.discriminator.clone_from(&dressed.discriminator);
        u.bio.clone_from(&dressed.bio);
        u.banner.clone_from(&dressed.banner);
        u.accent_color = dressed.accent_color;
        u.premium_type = dressed.premium_type;
        u.display_name_styles.clone_from(&dressed.display_name_styles);
        u.avatar_decoration_data.clone_from(&dressed.avatar_decoration_data);
        let meta = p.user_profile.get_or_insert_with(Default::default);
        meta.bio.clone_from(&u.bio);
        meta.accent_color = u.accent_color;
        meta.banner = None;
        if !a.pronouns.trim().is_empty() {
            meta.pronouns = Some(a.pronouns.clone());
        }
        // A larp is a different person: its own badges, not yours.
        p.badges = a.badges.iter().filter(|b| !b.id.is_empty()).map(|b| b.profile()).collect();
        p.guild_badges = Vec::new();
        p.premium_since = u.premium_type.map(|_| String::new());
        self.apply_nitro(p);
    }

    /// LocalNitro: what the profile is made to show, whether or not one of the
    /// larp accounts is worn. Discord keeps its own answer on everybody else's
    /// card, and none of this is sent anywhere.
    ///
    /// This is where the theme, the banner and the collectibles are worn. Saving
    /// them is not enough on its own: `PATCH /users/@me/profile` refuses a theme
    /// or a banner for an account that doesn't pay for one, so the editor closed,
    /// the reply came back unchanged, and the profile went straight back to plain
    /// — which is why the picker looked empty rather than unlocked.
    fn apply_nitro(&self, p: &mut UserProfile) {
        if !self.nitro_on() {
            return;
        }
        let l = self.worn_look();
        let n = self.worn_unlocks();
        // The join date this profile says it has, which the card prints rather than
        // the one baked into its id: an id carries nothing before Discord's own epoch
        // (2015), so a profile claiming 1998 was shown a date it never claimed.
        if let Some(iso) = l.since.as_deref().map(str::trim).filter(|t| !t.is_empty()).and_then(crate::fake::since_iso) {
            match p.guild_member.as_mut() {
                Some(m) => m.joined_at = Some(iso),
                None => p.guild_member = Some(discord::model::ProfileMember { joined_at: Some(iso), ..Default::default() }),
            }
        }
        let meta = p.user_profile.get_or_insert_with(Default::default);
        // Chosen means worn. These are drawn locally, so the per-feature switches
        // don't get to un-decide something the profile already says it wears — that
        // was the "the second I save it disappears": the write landed, the card
        // then asked a switch that was off and printed nothing. The master switch
        // above still turns the whole thing off.
        if let Some(b) = l.banner.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
            p.user.banner = Some(b.to_string());
            meta.banner = Some(b.to_string());
        }
        if let Some(t) = l.theme.clone().filter(|t| t.len() >= 2) {
            meta.theme_colors = Some(t);
        }
        if let Some(a) = l.accent {
            p.user.accent_color = Some(a);
            meta.accent_color = Some(a);
        }
        let _ = n;
        {
            // An effect named by its shop id is worn as Discord wears one (its
            // picture is looked up by that id); one named by its asset is worn as
            // a decoration, which needs nothing but the name.
            if let Some(e) = l.effect.as_deref().map(str::trim).filter(|e| !e.is_empty()) {
                let sku = e.parse::<u64>().ok().map(Id);
                meta.profile_effect = Some(discord::model::ProfileEffectRef { id: sku.unwrap_or(Id(0)), sku_id: sku });
                if let Some(s) = sku {
                    meta.collectibles.get_or_insert_with(Vec::new).retain(|c| c.kind != 1);
                    meta.collectibles.get_or_insert_with(Vec::new).push(discord::model::ProfileCollectible { sku_id: s, kind: 1 });
                }
            }
            if let Some(d) = l.decoration.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
                p.user.avatar_decoration_data = Some(discord::model::AvatarDecoration { asset: d.to_string(), sku_id: Some(Id(0)) });
            }
            if let Some(plate) = l.nameplate.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
                p.user.collectibles = Some(discord::model::Collectibles {
                    nameplate: Some(discord::model::Nameplate { asset: plate.to_string(), palette: None, label: None, sku_id: plate.parse::<u64>().ok().map(Id) }),
                });
            }
        }
    }

    /// LocalNitro's cosmetics onto the session user, so the account menu, the
    /// member list and the title bar wear them too.
    pub fn dress(&self, me: &mut Option<User>) {
        if let Some(u) = me.as_mut() {
            self.apply_look(u);
            if let Some(a) = self.active_account() {
                // Re-asserted every frame: READY writes the real user back, and
                // its snowflake would otherwise decide the default avatar again.
                u.avatar = None;
                u.discriminator = Some(default_avatar_seed(&a.key).to_string());
            }
        }
    }

    // ---- LocalNitro -----------------------------------------------------------

    /// Whether LocalNitro is standing in for one named feature: the master
    /// switch on, and that one's own switch on too. `real` is what the account
    /// actually has, which always counts.
    pub fn unlocks(&self, real: u8, f: impl Fn(&NitroUnlocks) -> bool) -> bool {
        real > 0 || (self.ready() && f(&self.worn_unlocks()))
    }

    /// The account being worn, if one is.
    fn worn(&self) -> Option<&LarpAccount> {
        let key = self.active.as_deref()?;
        self.accounts.iter().find(|a| a.key == key)
    }

    /// The cosmetics in force right now. A worn account wears its OWN set and
    /// nothing else — a profile starts with no accessories, so one you dressed up
    /// cannot leak into the next one — and only the real account wears the global
    /// set written in Settings → LocalNitro.
    pub fn worn_look(&self) -> std::borrow::Cow<'_, Look> {
        match self.worn() {
            Some(a) => std::borrow::Cow::Owned(a.look.clone().unwrap_or_default()),
            None => std::borrow::Cow::Borrowed(&self.look),
        }
    }

    /// The Nitro switches in force right now, the same way.
    pub fn worn_unlocks(&self) -> std::borrow::Cow<'_, NitroUnlocks> {
        match self.worn().and_then(|a| a.unlocks.as_ref()) {
            Some(n) => std::borrow::Cow::Owned(n.clone()),
            None => std::borrow::Cow::Borrowed(&self.nitro),
        }
    }

    /// Where a cosmetic edit belongs: the account being worn keeps its own set, and a
    /// fresh one starts with NOTHING on. An accessory put on one profile used to land
    /// on every profile, because there was only one global set; each account now
    /// carries its own, and only the real account wears the global one.
    pub fn look_mut(&mut self) -> &mut Look {
        if let Some(key) = self.active.clone() {
            if let Some(a) = self.accounts.iter_mut().find(|a| a.key == key) {
                if a.look.is_none() {
                    a.look = Some(Look::default());
                }
                return a.look.as_mut().expect("filled in just above");
            }
        }
        &mut self.look
    }

    /// The same, for the Nitro switches.
    pub fn unlocks_mut(&mut self) -> &mut NitroUnlocks {
        if let Some(key) = self.active.clone() {
            if let Some(a) = self.accounts.iter_mut().find(|a| a.key == key) {
                if a.unlocks.is_none() {
                    a.unlocks = Some(self.nitro.clone());
                }
                return a.unlocks.as_mut().expect("filled in just above");
            }
        }
        &mut self.nitro
    }

    /// A number that changes when what is being worn changes. The app re-dresses the
    /// messages already in memory when it moves, rather than walking every transcript
    /// on every frame.
    pub fn cosmetic_fp(&self) -> u64 {
        let l = self.worn_look();
        let s = format!("{l:?}|{}", self.active.as_deref().unwrap_or_default());
        let mut h: u64 = 14695981039346656037;
        for b in s.as_bytes() {
            h = (h ^ *b as u64).wrapping_mul(1099511628211);
        }
        h
    }

    /// Whether LocalNitro is doing anything at all.
    pub fn nitro_on(&self) -> bool {
        self.ready() && self.worn_unlocks().enabled
    }

    /// The upload limit to use, in bytes (Discord: 10 MiB without Nitro).
    pub fn upload_bytes(&self) -> u64 {
        if self.nitro_on() && self.worn_unlocks().upload_mb > 10 {
            self.worn_unlocks().upload_mb as u64 * 1024 * 1024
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

    /// Which entry a switcher id stands for.
    pub fn index_of(&self, id: Id) -> Option<usize> {
        (0..self.accounts.len()).find(|i| larp_id(*i) == id)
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
            // Discord picks the default avatar from the legacy discriminator
            // (`d % 5`), and index 0 is its blurple one. The id stays the real
            // one — unread counts and every store lookup need it — so without
            // this the switcher and the bottom-left panel hashed a colour out
            // of that snowflake and came up red or yellow while the profile
            // card, which asks the persona, stayed blurple.
            me.discriminator = Some("5".to_string());
            me.bio = (!account.bio.trim().is_empty()).then(|| account.bio.clone());
            me.banner = account.banner_uri();
            me.accent_color = account.accent;
            me.premium_type = account.nitro.then_some(2).or_else(|| self.worn_unlocks().enabled.then_some(2));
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
        me.banner = account.banner_uri();
        me.accent_color = account.accent;
        me.premium_type = account.nitro.then_some(2).or_else(|| self.nitro_on().then_some(2));
    }
}
