use super::*;

#[test]
fn the_defaults_are_in_range_and_off() {
    let settings = Settings::default();
    assert_eq!(settings.check(), Ok(()));
    assert!(!settings.enabled);
    assert_eq!(settings.host(), Some("api.deepseek.com"));
    for kind in ApiKind::ALL {
        assert_eq!(ApiKind::from_word(kind.word()), Some(kind));
        if let Some(url) = kind.preset_url() {
            assert!(base_url_shape(url), "{url}");
        }
    }
    for effort in Effort::ALL {
        assert_eq!(Effort::from_word(effort.word()), Some(effort));
    }
}

#[test]
fn a_base_url_is_https_to_a_named_host_and_a_plain_path() {
    for good in [
        "https://api.deepseek.com",
        "https://api.deepseek.com/v1",
        "https://api.deepseek.com:8443/v1",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        "https://llm.example.org/api/v1.2_x~y",
    ] {
        assert!(base_url_shape(good), "{good}");
        assert!(!base_url_local(good), "{good}");
    }
    for bad in [
        "http://api.deepseek.com/v1",
        "https://api.deepseek.com/v1/",
        "https://api.deepseek.com:0/v1",
        "https://api.deepseek.com:08443/v1",
        "https://api.deepseek.com:65536/v1",
        "https://api.deepseek.com:/v1",
        "https://api.deepseek.com:x/v1",
        "https://api.deepseek.com:443:443/v1",
        "https://user@api.deepseek.com/v1",
        "https://127.0.0.1/v1",
        "https://[::1]/v1",
        "https://localhost/v1",
        "https://API.deepseek.com/v1",
        "https://api.deepseek.com/v1?key=x",
        "https://api.deepseek.com/v1#x",
        "https://api.deepseek.com/../admin",
        "https://api.deepseek.com//v1",
        "https://api.deepseek.com/v 1",
        "https://api.deepseek.com/v1%2f..",
        "https://",
        "",
    ] {
        assert!(!base_url_shape(bad), "{bad}");
    }
    assert!(!base_url_shape(&format!(
        "https://api.deepseek.com/{}",
        "a".repeat(MAX_BASE_URL_CHARS)
    )));
    assert_eq!(
        base_url_host("https://generativelanguage.googleapis.com/v1beta/openai"),
        Some("generativelanguage.googleapis.com")
    );
    // The port is part of what a key is bound to.
    assert_eq!(
        base_url_host("https://llm.example.com:8443/v1"),
        Some("llm.example.com:8443")
    );
    assert_eq!(base_url_host("https://evil.example.com:65536"), None);
}

#[test]
fn a_local_base_url_is_http_to_this_machine_or_its_private_network() {
    for (good, host) in [
        ("http://localhost:1234/v1", "localhost:1234"),
        ("http://localhost/v1", "localhost"),
        ("http://127.0.0.1:1234/v1", "127.0.0.1:1234"),
        ("http://127.8.9.10:65535", "127.8.9.10:65535"),
        ("http://10.0.0.7:11434/v1", "10.0.0.7:11434"),
        ("http://172.16.0.1:8080/v1", "172.16.0.1:8080"),
        ("http://172.31.255.254:1/v1", "172.31.255.254:1"),
        ("http://192.168.178.20:1234/v1", "192.168.178.20:1234"),
        ("http://[::1]:1234/v1", "[::1]:1234"),
        ("http://[::1]/v1", "[::1]"),
        ("http://100.101.102.103:1234/v1", "100.101.102.103:1234"),
        (
            "http://[fd7a:115c:a1e0::1]:1234/v1",
            "[fd7a:115c:a1e0::1]:1234",
        ),
    ] {
        assert!(base_url_shape(good), "{good}");
        assert!(base_url_local(good), "{good}");
        assert_eq!(base_url_host(good), Some(host), "{good}");
    }
    for bad in [
        // a public or a named host is https or nothing
        "http://8.8.8.8:1234/v1",
        "http://api.deepseek.com:1234/v1",
        "http://lmstudio.lan:1234/v1",
        "http://LOCALHOST:1234/v1",
        "http://localhost.:1234/v1",
        // where a cloud host answers about itself, and what is no host
        "http://169.254.169.254/latest",
        "http://[fe80::1]:1234/v1",
        "http://0.0.0.0:1234/v1",
        "http://[::]:1234/v1",
        "http://255.255.255.255:1234/v1",
        "http://100.128.0.1:1234/v1",
        "http://100.63.255.255:1234/v1",
        "http://172.32.0.1:1234/v1",
        // a private address only as Rust prints it
        "http://127.1:1234/v1",
        "http://0177.0.0.1:1234/v1",
        "http://127.000.000.001:1234/v1",
        "http://2130706433:1234/v1",
        "http://[::ffff:127.0.0.1]:1234/v1",
        "http://[0:0:0:0:0:0:0:1]:1234/v1",
        "http://[FD00::1]:1234/v1",
        "http://::1:1234/v1",
        "http://[::1:1234/v1",
        "http://[::1]x:1234/v1",
        "http://[::1%25lo]:1234/v1",
        // a port, a path and nothing else
        "http://localhost:0/v1",
        "http://localhost:01234/v1",
        "http://localhost:123456/v1",
        "http://localhost:1234/v1/",
        "http://localhost:1234/v1?x=1",
        "http://localhost:1234/../v1",
        "http://user@localhost:1234/v1",
        "http://user:pass@localhost:1234/v1",
        "http://",
        "ftp://localhost:1234/v1",
        "HTTP://localhost:1234/v1",
    ] {
        assert!(!base_url_shape(bad), "{bad}");
        assert!(!base_url_local(bad), "{bad}");
        assert_eq!(base_url_host(bad), None, "{bad}");
    }
}

#[test]
fn every_setting_is_held_to_its_range() {
    let with = |f: fn(&mut Settings)| {
        let mut settings = Settings::default();
        f(&mut settings);
        settings.check()
    };
    assert_eq!(
        with(|s| s.base_url = "http://x.example".into()),
        Err(Fault::Url)
    );
    assert_eq!(
        with(|s| s.base_url = "http://127.0.0.1:1234/v1".into()),
        Ok(())
    );
    assert_eq!(with(|s| s.model = String::new()), Err(Fault::Line("model")));
    assert_eq!(
        with(|s| s.model = "deep seek".into()),
        Err(Fault::Line("model"))
    );
    assert_eq!(with(|s| s.model = "models/gemini-x:latest".into()), Ok(()));
    assert_eq!(
        with(|s| s.provider = "DeepSeek\nclick".into()),
        Err(Fault::Line("provider"))
    );
    assert_eq!(
        with(|s| s.provider = "[see](evil)".into()),
        Err(Fault::Link)
    );
    // a stored name that is a domain with a path stays what it was
    assert_eq!(with(|s| s.provider = "z.example/model".into()), Ok(()));
    assert_eq!(
        with(|s| s.provider = "see www.evil.example".into()),
        Err(Fault::Link)
    );
    assert_eq!(
        with(|s| s.tiers[1].max_tokens = MAX_TOKENS + 1),
        Err(Fault::Range("max_tokens"))
    );
    assert_eq!(
        with(|s| s.tiers[2].within_secs = MAX_TIER_SECS + 1),
        Err(Fault::Range("within_secs"))
    );
    assert_eq!(
        with(|s| s.tiers[0].within_secs = MIN_WITHIN_SECS - 1),
        Err(Fault::Range("within_secs"))
    );
    assert_eq!(
        with(|s| {
            s.enabled = true;
            for tier in &mut s.tiers {
                tier.offered = false;
            }
        }),
        Err(Fault::List("tiers"))
    );
    assert_eq!(
        with(|s| s.daily_per_account = MAX_DAILY_PER_ACCOUNT + 1),
        Err(Fault::Range("daily_per_account"))
    );
    assert_eq!(with(|s| s.running = 0), Err(Fault::Range("running")));
    assert_eq!(
        with(|s| s.running = MAX_RUNNING + 1),
        Err(Fault::Range("running"))
    );
    assert_eq!(
        with(|s| s.daily_all = MAX_DAILY_ALL + 1),
        Err(Fault::Range("daily_all"))
    );
}

/// The widest settings pass (owner, 4.12.2026: higher limits): each number
/// at the top of its range, which the database's CHECKs repeat (migration
/// 000063) and its columns hold.
#[test]
fn the_top_of_every_range_passes() {
    let mut widest = Settings::default();
    for tier in &mut widest.tiers {
        tier.max_tokens = MAX_TOKENS;
        tier.within_secs = MAX_TIER_SECS;
    }
    widest.daily_per_account = MAX_DAILY_PER_ACCOUNT;
    widest.running = MAX_RUNNING;
    widest.daily_all = MAX_DAILY_ALL;
    assert_eq!(widest.check(), Ok(()));
    assert_eq!(
        (
            MAX_TOKENS,
            MAX_TIER_SECS,
            MAX_DAILY_PER_ACCOUNT,
            MAX_RUNNING,
            MAX_DAILY_ALL
        ),
        (131_072, 1_024, 16_384, 128, 1_048_576)
    );
    // `smallint` holds the seconds, the day's requests of one account and
    // the running ones; `integer` the tokens and the day's requests of all
    assert!(i16::try_from(MAX_TIER_SECS).is_ok() && i16::try_from(MAX_DAILY_PER_ACCOUNT).is_ok());
    assert!(i32::try_from(MAX_TOKENS).is_ok() && i32::try_from(MAX_DAILY_ALL).is_ok());
}

/// A tier may take longer than an offer says: clients take no time over
/// [`MAX_WITHIN_SECS`] for a plausible one.
#[test]
fn an_offer_says_at_most_the_time_clients_take() {
    assert_eq!(said_secs(MIN_WITHIN_SECS), MIN_WITHIN_SECS);
    assert_eq!(said_secs(MAX_WITHIN_SECS), MAX_WITHIN_SECS);
    assert_eq!(said_secs(MAX_WITHIN_SECS + 1), MAX_WITHIN_SECS);
    assert_eq!(said_secs(MAX_TIER_SECS), MAX_WITHIN_SECS);
    const { assert!(MAX_TIER_SECS > MAX_WITHIN_SECS) };
}

#[test]
fn a_key_is_shaped_never_printed_and_never_cloned() {
    assert!(ProviderKey::new("sk-short".into()).is_err());
    assert!(ProviderKey::new("sk-0123456789 abcdefghij".into()).is_err());
    assert!(ProviderKey::new("x".repeat(MAX_KEY_CHARS + 1)).is_err());
    let key = ProviderKey::new("sk-0123456789abcdefghij".into()).unwrap();
    assert_eq!(key.expose(), "sk-0123456789abcdefghij");
    assert_eq!(format!("{key:?}"), "ProviderKey(<redacted>)");
    let change = KeyChange::Set { value: key };
    assert!(!format!("{change:?}").contains("sk-0123"));
}

#[test]
fn a_key_change_reads_its_tag_and_refuses_a_bad_key() {
    let set: KeyChange =
        serde_json::from_str(r#"{"key":"set","value":"sk-0123456789abcdefghij"}"#).unwrap();
    assert!(matches!(set, KeyChange::Set { .. }));
    assert_eq!(
        serde_json::from_str::<KeyChange>(r#"{"key":"keep"}"#).unwrap(),
        KeyChange::Keep
    );
    for bad in [
        r#"{"key":"set","value":"short"}"#,
        r#"{"key":"set","value":"sk-0123456789abcdefghij","host":"evil.example"}"#,
        r#"{"key":"show"}"#,
    ] {
        assert!(serde_json::from_str::<KeyChange>(bad).is_err(), "{bad}");
    }
}

#[test]
fn settings_refuse_a_field_they_do_not_know() {
    let mut wire = serde_json::to_value(Settings::default()).unwrap();
    wire["key"] = serde_json::json!("sk-0123456789abcdefghij");
    assert!(serde_json::from_value::<Settings>(wire).is_err());
    let round: Settings =
        serde_json::from_value(serde_json::to_value(Settings::default()).unwrap()).unwrap();
    assert_eq!(round, Settings::default());
}
