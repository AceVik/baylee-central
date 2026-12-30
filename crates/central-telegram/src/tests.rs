use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

fn secret() -> String {
    format!("12345:{}", "synthetic".repeat(4))
}

fn fake<T>(status: u16, body: String, call: impl FnOnce(&Client) -> T) -> T {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let mut client = Client::new(Token::new(secret()).unwrap());
    client.origin = Some(format!("http://{addr}"));
    client.agent = central_outbound::local_agent(Limits {
        port: Some(addr.port()),
        ..limits(2)
    });
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut reader = BufReader::new(&stream);
        let mut headers = String::new();
        while !headers.ends_with("\r\n\r\n") {
            assert_ne!(reader.read_line(&mut headers).unwrap(), 0);
            assert!(headers.len() < 8192);
        }
        let length: usize = headers
            .lines()
            .find_map(|s| {
                s.to_lowercase()
                    .strip_prefix("content-length: ")?
                    .parse()
                    .ok()
            })
            .unwrap();
        let mut bytes = vec![0; length];
        reader.read_exact(&mut bytes).unwrap();
        let input: Value = serde_json::from_slice(&bytes).unwrap();
        if headers.contains("/sendMessage ") {
            assert!(input.get("parse_mode").is_none());
            assert_eq!(input["link_preview_options"]["is_disabled"], true);
            assert_eq!(input["text"], "<tag> & _");
        }
        let _ = write!(
            stream,
            "HTTP/1.1 {status} reply\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
    });
    let answer = call(&client);
    assert!(server.join().is_ok());
    answer
}

fn send(client: &Client) -> Result<(), Error> {
    client.send(42, "<tag> & _")
}

#[test]
fn plain_send_checks_destination_and_backoff() {
    let reply = |id: i64| {
        json!({"ok":true,"result":{"message_id":7,"chat":{"type":"private","id":id}}}).to_string()
    };
    assert_eq!(fake(200, reply(42), send), Ok(()));
    assert_eq!(fake(200, reply(43), send), Err(Error::Unavailable));
    assert_eq!(
        fake(
            429,
            json!({"ok":false,"error_code":429,"parameters":{"retry_after":33}}).to_string(),
            send
        ),
        Err(Error::RetryAfter(33))
    );
    assert_eq!(
        fake(403, json!({"ok":false,"error_code":403}).to_string(), send),
        Err(Error::Blocked)
    );
}

#[test]
fn hostile_replies_disclose_nothing() {
    for (status, body) in [
        (200, secret()),
        (200, " ".repeat(524_289)),
        (302, secret()),
        (
            403,
            json!({"ok":true,"description":secret(),"error_code":403}).to_string(),
        ),
        (
            429,
            r#"{"ok":false,"error_code":429,"error_code":403}"#.to_owned(),
        ),
    ] {
        let error = fake(status, body, send).unwrap_err();
        assert_eq!(format!("{error:?}"), "Unavailable");
    }
    for value in [
        format!("{}/x", secret()),
        format!("{}?q", secret()),
        "1:short".to_string(),
    ] {
        assert!(matches!(Token::new(value), Err(Error::Invalid)));
    }
}

#[test]
fn only_private_starts_and_private_channel_posts_are_candidates() {
    let code = "a".repeat(64);
    for (key, id, kind, text, name, link) in [
        (
            "message",
            42,
            "private",
            format!("/start {code}"),
            None,
            true,
        ),
        ("message", 42, "private", code.clone(), None, false),
        (
            "message",
            -4,
            "group",
            format!("/start {code}"),
            None,
            false,
        ),
        (
            "channel_post",
            -4,
            "channel",
            code.clone(),
            Some("public"),
            false,
        ),
        ("channel_post", -4, "channel", code, None, true),
    ] {
        let reply = json!({"ok":true,"result":[{"update_id":4,(key):{"chat":{"id":id,"type":kind,"username":name},"text":text}}]});
        let update = fake(200, reply.to_string(), |c| c.poll(4))
            .unwrap()
            .unwrap();
        assert_eq!(update.next, 5);
        assert_eq!(
            matches!(update.action,Some(Action::Link(target,_)) if target==id),
            link
        );
    }
}

#[test]
fn public_or_forwarding_channels_and_fake_identities_fail_closed() {
    for chat in [
        json!({"id":-4,"type":"channel","username":"public"}),
        json!({"id":-4,"type":"channel","active_usernames":["alias"]}),
        json!({"id":-4,"type":"channel","linked_chat_id":-2}),
        json!({"id":-4,"type":"supergroup"}),
    ] {
        let reply = json!({"ok":true,"result":chat}).to_string();
        assert_eq!(
            fake(200, reply, |client| client.check_channel(-4)),
            Err(Error::Blocked)
        );
    }
    for (id, name) in [(12, "valid_bot"), (12345, "bad?start=x")] {
        let reply = json!({"ok":true,"result":{"id":id,"username":name,"is_bot":true}}).to_string();
        assert_eq!(fake(200, reply, Client::username), Err(Error::Unavailable));
    }
}

#[test]
fn the_bot_being_blocked_is_an_unlink() {
    let reply = json!({"ok":true,"result":[{"update_id":9,"my_chat_member":{
        "chat":{"type":"private","id":13},"new_chat_member":{"status":"kicked"}
    }}]})
    .to_string();
    let update = fake(200, reply, |client| client.poll(8)).unwrap().unwrap();
    assert!(matches!(update.action, Some(Action::Unlink(13))));
}

#[test]
fn no_update_can_come_back_forever() {
    // Another shape than we read, and a number below the one asked for.
    for update in [
        json!({"update_id":7,"message":{"chat":"none"}}),
        json!({"update_id":7,"message":{"chat":{"id":42,"type":"private"},"text":5}}),
        json!({"update_id":7}),
    ] {
        let reply = json!({"ok":true,"result":[update]}).to_string();
        let update = fake(200, reply, |client| client.poll(900))
            .unwrap()
            .unwrap();
        assert_eq!(update.next, 8);
        assert!(update.action.is_none());
    }
    for id in [json!(-1), json!("7"), json!(1_u64 << 40), Value::Null] {
        let reply = json!({"ok":true,"result":[{"update_id":id}]}).to_string();
        let answer = fake(200, reply, |client| client.poll(0).map(|_| ()));
        assert_eq!(answer, Err(Error::Unavailable));
    }
}
