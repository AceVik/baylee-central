//! What the assistant's page holds as typed, and the checks by Central's own
//! rules (`Settings::check`, `ProviderKey::new`) that a save passes before
//! anything is sent: each failing field is named, so that the page says why
//! and puts the keyboard there.

use central_api::assistant::settings::{
    ApiKind, Effort, KeyChange, KeyState, MAX_DAILY_ALL, MAX_DAILY_PER_ACCOUNT, MAX_RUNNING,
    MAX_TIER_SECS, MAX_TOKENS, MIN_TOKENS, MIN_WITHIN_SECS, ProviderKey, Settings, TierSettings,
};

/// One tier's fields as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TierFields {
    pub(super) offered: bool,
    pub(super) effort: Option<Effort>,
    pub(super) tokens: String,
    pub(super) secs: String,
}

/// The form as typed. Not `Debug`: it holds the key while it is typed.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Fields {
    pub(super) enabled: bool,
    pub(super) api: ApiKind,
    pub(super) base_url: String,
    pub(super) model: String,
    pub(super) provider: String,
    /// A new key; empty keeps the stored one.
    pub(super) key: String,
    pub(super) remove_key: bool,
    pub(super) tiers: [TierFields; 3],
    pub(super) daily_per_account: String,
    pub(super) running: String,
    pub(super) daily_all: String,
}

/// Where a save stops before it is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wrong {
    Url,
    Model,
    Name,
    /// The key typed is not a key's shape.
    Key,
    /// On, and the stored key does not open: enter it again or remove it.
    KeyNeeded,
    /// The stored key belongs to another host than the address typed.
    KeyOtherHost,
    /// On, and no tier offered.
    Tiers,
    /// A number out of its range, in the field with this id.
    Number(&'static str),
}

/// The ids of a tier's fields.
pub(super) struct TierIds {
    pub(super) offered: &'static str,
    pub(super) effort: &'static str,
    pub(super) tokens: &'static str,
    pub(super) secs: &'static str,
}

/// Each tier's ids, low first.
pub(super) const TIER_IDS: [TierIds; 3] = [
    TierIds {
        offered: "assistant-low-offered",
        effort: "assistant-low-effort",
        tokens: "assistant-low-tokens",
        secs: "assistant-low-secs",
    },
    TierIds {
        offered: "assistant-medium-offered",
        effort: "assistant-medium-effort",
        tokens: "assistant-medium-tokens",
        secs: "assistant-medium-secs",
    },
    TierIds {
        offered: "assistant-high-offered",
        effort: "assistant-high-effort",
        tokens: "assistant-high-tokens",
        secs: "assistant-high-secs",
    },
];

fn number<T: std::str::FromStr + PartialOrd>(
    text: &str,
    range: std::ops::RangeInclusive<T>,
    id: &'static str,
) -> Result<T, Wrong> {
    match text.trim().parse::<T>() {
        Ok(value) if range.contains(&value) => Ok(value),
        _ => Err(Wrong::Number(id)),
    }
}

impl Fields {
    /// The settings as they are stored; no key typed.
    pub(super) fn of(settings: &Settings) -> Self {
        let tier = |tier: &TierSettings| TierFields {
            offered: tier.offered,
            effort: tier.effort,
            tokens: tier.max_tokens.to_string(),
            secs: tier.within_secs.to_string(),
        };
        Fields {
            enabled: settings.enabled,
            api: settings.api,
            base_url: settings.base_url.clone(),
            model: settings.model.clone(),
            provider: settings.provider.clone(),
            key: String::new(),
            remove_key: false,
            tiers: [
                tier(&settings.tiers[0]),
                tier(&settings.tiers[1]),
                tier(&settings.tiers[2]),
            ],
            daily_per_account: settings.daily_per_account.to_string(),
            running: settings.running.to_string(),
            daily_all: settings.daily_all.to_string(),
        }
    }

    /// Another kind of API: its address and name take the place of what the
    /// kind before filled in, never of what was typed.
    pub(super) fn choose(&mut self, api: ApiKind) {
        let before = self.api;
        let filled = |now: &str, preset: Option<&str>| {
            now.trim().is_empty() || now == "https://" || Some(now) == preset
        };
        if filled(&self.base_url, before.preset_url()) {
            api.preset_url()
                .unwrap_or("https://")
                .clone_into(&mut self.base_url);
        }
        if filled(&self.provider, before.preset_name()) {
            api.preset_name()
                .unwrap_or_default()
                .clone_into(&mut self.provider);
        }
        self.api = api;
    }

    /// The tiers and the limits as Central's defaults have them; the
    /// switch, the provider and a key typed stay as they are.
    pub(super) fn defaults(&mut self) {
        let Fields {
            tiers,
            daily_per_account,
            running,
            daily_all,
            ..
        } = Fields::of(&Settings::default());
        self.tiers = tiers;
        self.daily_per_account = daily_per_account;
        self.running = running;
        self.daily_all = daily_all;
    }

    /// The most tokens the model writes in a day under what is typed: the
    /// day's requests times the largest offered tier's tokens. None while
    /// a number is not one, or no tier is offered.
    pub(super) fn ceiling(&self) -> Option<u64> {
        let daily: u64 = self.daily_all.trim().parse().ok()?;
        let mut most = None::<u64>;
        for tier in self.tiers.iter().filter(|tier| tier.offered) {
            let tokens: u64 = tier.tokens.trim().parse().ok()?;
            most = Some(most.map_or(tokens, |held| held.max(tokens)));
        }
        daily.checked_mul(most?)
    }

    /// The save these fields ask for, given what is known of the stored
    /// key; else the first field that stops it.
    pub(super) fn request(&self, stored: &KeyState) -> Result<(Settings, KeyChange), Wrong> {
        let mut tiers = [TierSettings {
            offered: false,
            effort: None,
            max_tokens: MIN_TOKENS,
            within_secs: MIN_WITHIN_SECS,
        }; 3];
        for ((tier, typed), ids) in tiers.iter_mut().zip(&self.tiers).zip(&TIER_IDS) {
            *tier = TierSettings {
                offered: typed.offered,
                effort: typed.effort,
                max_tokens: number(&typed.tokens, MIN_TOKENS..=MAX_TOKENS, ids.tokens)?,
                within_secs: number(&typed.secs, MIN_WITHIN_SECS..=MAX_TIER_SECS, ids.secs)?,
            };
        }
        let settings = Settings {
            enabled: self.enabled,
            api: self.api,
            base_url: self.base_url.trim().to_owned(),
            model: self.model.trim().to_owned(),
            provider: self.provider.trim().to_owned(),
            tiers,
            daily_per_account: number(
                &self.daily_per_account,
                0..=MAX_DAILY_PER_ACCOUNT,
                "assistant-daily-account",
            )?,
            running: number(&self.running, 1..=MAX_RUNNING, "assistant-running")?,
            daily_all: number(&self.daily_all, 0..=MAX_DAILY_ALL, "assistant-daily-all")?,
        };
        settings.check().map_err(|fault| {
            use central_api::assistant::Fault;
            match fault {
                Fault::Url => Wrong::Url,
                Fault::Line("model") => Wrong::Model,
                Fault::List(_) => Wrong::Tiers,
                // the numbers were held to their ranges above
                _ => Wrong::Name,
            }
        })?;
        let host = settings.host().ok_or(Wrong::Url)?;
        let typed = self.key.trim();
        let key = if !typed.is_empty() {
            KeyChange::Set {
                value: ProviderKey::new(typed.to_owned()).map_err(|_| Wrong::Key)?,
            }
        } else if self.remove_key {
            KeyChange::Remove
        } else {
            // The key is optional (owner, 4.12.2026): none at all asks the
            // server without one; a stored one that does not open is entered
            // again or removed, since Central offers nothing with it.
            match stored.host.as_deref() {
                Some(held) if held != host => return Err(Wrong::KeyOtherHost),
                Some(_) if stored.unreadable && self.enabled => return Err(Wrong::KeyNeeded),
                _ => KeyChange::Keep,
            }
        };
        Ok((settings, key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "fake-key-for-tests-only";

    fn none() -> KeyState {
        KeyState::default()
    }

    fn held(host: &str) -> KeyState {
        KeyState {
            host: Some(host.to_owned()),
            set_at: Some(1_796_000_000),
            unreadable: false,
        }
    }

    #[test]
    fn the_defaults_save_as_they_are_and_keep_no_key() {
        let fields = Fields::of(&Settings::default());
        let (settings, key) = fields.request(&none()).unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(key, KeyChange::Keep);
    }

    #[test]
    fn a_kind_fills_in_only_what_the_kind_before_filled_in() {
        let mut fields = Fields::of(&Settings::default());
        fields.choose(ApiKind::Gemini);
        assert_eq!(
            fields.base_url,
            "https://generativelanguage.googleapis.com/v1beta/openai"
        );
        assert_eq!(fields.provider, "Google Gemini");
        fields.choose(ApiKind::Compatible);
        assert_eq!(fields.base_url, "https://");
        assert_eq!(fields.provider, "");
        fields.base_url = "https://llm.example.org/v1".into();
        fields.provider = "Example".into();
        fields.choose(ApiKind::OpenAi);
        assert_eq!(fields.base_url, "https://llm.example.org/v1");
        assert_eq!(fields.provider, "Example");
        assert_eq!(fields.api, ApiKind::OpenAi);
    }

    #[test]
    fn the_key_is_optional_but_never_another_host_s() {
        let mut fields = Fields::of(&Settings::default());
        fields.enabled = true;
        // On without a key: the server is asked without one.
        assert!(matches!(fields.request(&none()), Ok((_, KeyChange::Keep))));
        assert!(matches!(
            fields.request(&held("api.deepseek.com")),
            Ok((_, KeyChange::Keep))
        ));
        let unreadable = KeyState {
            unreadable: true,
            ..held("api.deepseek.com")
        };
        assert_eq!(fields.request(&unreadable).err(), Some(Wrong::KeyNeeded));
        assert_eq!(
            fields.request(&held("api.openai.com")).err(),
            Some(Wrong::KeyOtherHost)
        );
        fields.key = format!("  {KEY}\n");
        let (_, key) = fields.request(&held("api.openai.com")).unwrap();
        assert!(matches!(key, KeyChange::Set { value } if value.expose() == KEY));
        fields.key = "short".into();
        assert_eq!(fields.request(&none()).err(), Some(Wrong::Key));
        fields.key.clear();
        fields.remove_key = true;
        // Removed while on: asked without one from then on.
        assert!(matches!(
            fields.request(&held("api.deepseek.com")),
            Ok((_, KeyChange::Remove))
        ));
        fields.enabled = false;
        assert!(matches!(
            fields.request(&held("api.openai.com")),
            Ok((_, KeyChange::Remove))
        ));
    }

    /// The widest numbers Central takes are saved as typed.
    #[test]
    fn the_top_of_every_range_is_saved() {
        let mut fields = Fields::of(&Settings::default());
        for tier in &mut fields.tiers {
            tier.tokens = "131072".into();
            tier.secs = "1024".into();
        }
        fields.daily_per_account = "16384".into();
        fields.running = "128".into();
        fields.daily_all = "1048576".into();
        let (settings, _) = fields.request(&none()).unwrap();
        assert_eq!(settings.tiers[2].max_tokens, MAX_TOKENS);
        assert_eq!(settings.tiers[0].within_secs, MAX_TIER_SECS);
        assert_eq!(settings.daily_per_account, MAX_DAILY_PER_ACCOUNT);
        assert_eq!(settings.running, MAX_RUNNING);
        assert_eq!(settings.daily_all, MAX_DAILY_ALL);
        assert_eq!(fields.ceiling(), Some(1_048_576 * 131_072));
    }

    /// The defaults replace the tiers and the limits, and nothing else.
    #[test]
    fn the_defaults_leave_the_provider_the_switch_and_the_key() {
        let mut fields = Fields::of(&Settings::default());
        fields.enabled = true;
        fields.choose(ApiKind::Compatible);
        fields.base_url = "https://llm.example.org/v1".into();
        fields.model = "example-1".into();
        fields.provider = "Example".into();
        fields.key = KEY.into();
        fields.tiers[0].offered = false;
        fields.tiers[1].tokens = "999".into();
        fields.tiers[2].effort = None;
        fields.running = "64".into();
        fields.daily_all = "x".into();
        let typed = fields.clone();
        fields.defaults();
        let fresh = Fields::of(&Settings::default());
        assert_eq!(fields.tiers, fresh.tiers);
        assert_eq!(fields.running, fresh.running);
        assert_eq!(fields.daily_all, fresh.daily_all);
        assert_eq!(fields.daily_per_account, fresh.daily_per_account);
        assert!(fields.enabled && fields.api == ApiKind::Compatible);
        assert_eq!(fields.base_url, typed.base_url);
        assert_eq!(fields.model, typed.model);
        assert_eq!(fields.provider, typed.provider);
        assert_eq!(fields.key, KEY);
    }

    /// The day's ceiling is the day's requests times the largest offered
    /// tier; a number that is none, or no tier, gives none.
    #[test]
    fn the_ceiling_is_the_day_s_requests_times_the_largest_offered_tier() {
        let mut fields = Fields::of(&Settings::default());
        assert_eq!(fields.ceiling(), Some(2000 * 8192));
        fields.tiers[2].offered = false;
        assert_eq!(fields.ceiling(), Some(2000 * 4096));
        // a tier not offered may hold anything
        fields.tiers[2].tokens = "x".into();
        assert_eq!(fields.ceiling(), Some(2000 * 4096));
        fields.tiers[1].tokens = String::new();
        assert_eq!(fields.ceiling(), None);
        fields.tiers[1].tokens = "4096".into();
        fields.daily_all = "many".into();
        assert_eq!(fields.ceiling(), None);
        fields.daily_all = "0".into();
        assert_eq!(fields.ceiling(), Some(0));
        for tier in &mut fields.tiers {
            tier.offered = false;
        }
        assert_eq!(fields.ceiling(), None);
    }

    #[test]
    fn each_field_out_of_range_is_named() {
        let with = |change: fn(&mut Fields)| {
            let mut fields = Fields::of(&Settings::default());
            change(&mut fields);
            fields.request(&held("api.deepseek.com")).err()
        };
        assert_eq!(
            with(|f| f.base_url = "http://api.deepseek.com".into()),
            Some(Wrong::Url)
        );
        // A model server on Central's machine or its private network is
        // plain HTTP with a port; its key is another host's than DeepSeek's.
        assert_eq!(
            with(|f| f.base_url = "http://127.0.0.1:1234/v1".into()),
            Some(Wrong::KeyOtherHost)
        );
        assert_eq!(with(|f| f.model = "a b".into()), Some(Wrong::Model));
        assert_eq!(
            with(|f| f.provider = "see www.example.com".into()),
            Some(Wrong::Name)
        );
        assert_eq!(
            with(|f| f.tiers[1].tokens = "131073".into()),
            Some(Wrong::Number("assistant-medium-tokens"))
        );
        assert_eq!(
            with(|f| f.tiers[2].secs = "4".into()),
            Some(Wrong::Number("assistant-high-secs"))
        );
        assert_eq!(
            with(|f| f.tiers[0].secs = "1025".into()),
            Some(Wrong::Number("assistant-low-secs"))
        );
        assert_eq!(
            with(|f| f.running = "0".into()),
            Some(Wrong::Number("assistant-running"))
        );
        assert_eq!(
            with(|f| f.daily_all = "x".into()),
            Some(Wrong::Number("assistant-daily-all"))
        );
        assert_eq!(
            with(|f| {
                f.enabled = true;
                for tier in &mut f.tiers {
                    tier.offered = false;
                }
            }),
            Some(Wrong::Tiers)
        );
    }
}
