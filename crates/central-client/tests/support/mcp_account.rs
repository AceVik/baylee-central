//! OPAQUE browser session -> explicit consent -> PKCE -> protected resource.
//! All HTTP calls use the two real listeners; PostgreSQL alters the clock in
//! the expiry case only. Replayed and wrong-audience credentials fail closed.
use super::{Http, browser::Browser};
use central_api::Token;
use sea_orm::{ConnectionTrait, DatabaseConnection};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    time::Duration,
};
use tokio::runtime::Runtime;

const SITE: &str = "https://baylee.app";
const CALLBACK: &str = "http://127.0.0.1:8899/callback";
const FORM: (&str, &str) = ("content-type", "application/x-www-form-urlencoded");
const PROOF: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

fn call(http: &Http, token: &str, modern: bool, tool: &str, args: Value) -> (u16, Value) {
    let version = if modern { "2026-07-28" } else { "2025-11-25" };
    let authorization = format!("Bearer {token}");
    let mut headers = vec![
        ("content-type", "application/json"),
        ("accept", "application/json, text/event-stream"),
        ("mcp-protocol-version", version),
        ("authorization", authorization.as_str()),
    ];
    let mut params = json!({"name":tool});
    params["arguments"] = args;
    if modern {
        headers.extend([("mcp-method", "tools/call"), ("mcp-name", tool)]);
        params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion":version,"io.modelcontextprotocol/clientInfo":{"name":"fixture","version":"1"},"io.modelcontextprotocol/clientCapabilities":{}});
    }
    let body = json!({"jsonrpc":"2.0","id":11,"method":"tools/call","params":params}).to_string();
    let (status, _, bytes) = http.raw("POST /mcp/account", &headers, body.as_bytes());
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
pub(super) fn after_logout(http: &Http, token: &str) {
    assert_eq!(
        call(http, token, false, "central_account_self", json!({})).0,
        401
    );
}
struct Flow<'a> {
    http: &'a Http,
    browser: &'a Browser,
    resource: String,
    query: String,
    owner: String,
}
impl Flow<'_> {
    fn prompt(&self, q: &str, cookie: &str) -> (u16, String, Vec<u8>) {
        Http::raw_at(
            self.browser.address,
            "baylee.app",
            &format!("GET /api/oauth/authorize?{q}"),
            &[("cookie", cookie)],
            b"",
        )
    }
    fn issue_prompt(&self) -> String {
        let (status, _, html) = self.prompt(&self.query, &self.owner);
        assert_eq!(status, 200);
        let html = String::from_utf8(html).unwrap();
        assert!(html.contains("Fixture Reader") && html.contains("Allow read access"));
        html.split("name=prompt value='")
            .nth(1)
            .and_then(|v| v.split_once('\''))
            .unwrap()
            .0
            .to_owned()
    }
    fn decide(
        &self,
        prompt: &str,
        decision: &str,
        origin: &str,
        cookie: &str,
    ) -> (u16, String, Vec<u8>) {
        Http::raw_at(
            self.browser.address,
            "baylee.app",
            "POST /api/oauth/authorize",
            &[FORM, ("cookie", cookie), ("origin", origin)],
            format!("prompt={prompt}&decision={decision}").as_bytes(),
        )
    }
    fn exchange(&self, code: &str, proof: &str, target: &str) -> (u16, String, Vec<u8>) {
        self.http.raw("POST /oauth/token",&[FORM],format!("grant_type=authorization_code&client_id=test-app&redirect_uri={CALLBACK}&resource={target}&code={code}&code_verifier={proof}").as_bytes())
    }
    fn redeem(&self) -> (String, String) {
        let p = self.issue_prompt();
        assert_eq!(
            self.decide(&p, "allow", "https://unrelated.invalid", &self.owner)
                .0,
            403
        );
        let (status, _, _) = self.decide(&p, "allow", SITE, "");
        assert_eq!(status, 403);
        let (status, head, _) = self.decide(&p, "allow", SITE, &self.owner);
        assert_eq!(status, 303);
        let location = head
            .lines()
            .find(|line| line.starts_with("location: "))
            .unwrap();
        assert!(
            location.starts_with(&format!("location: {CALLBACK}?"))
                && location.contains("state=round-trip")
                && location.contains("iss=")
        );
        let code = location.split("&code=").nth(1).unwrap();
        assert_eq!(self.decide(&p, "allow", SITE, &self.owner).0, 400);
        assert_eq!(self.exchange(code, &"a".repeat(43), &self.resource).0, 400);
        assert_eq!(
            self.exchange(code, PROOF, "https://other.invalid/mcp").0,
            400
        );
        let (status, head, bytes) = self.exchange(code, PROOF, &self.resource);
        assert_eq!(status, 200);
        assert!(head.contains("no-store"));
        let answer: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(answer["scope"], "account.self.read");
        assert_eq!(answer["token_type"], "Bearer");
        assert!((1..=600).contains(&answer["expires_in"].as_i64().unwrap()));
        assert!(answer.get("refresh_token").is_none());
        (
            code.to_owned(),
            answer["access_token"].as_str().unwrap().to_owned(),
        )
    }

    fn checks(&self) {
        let (status, head, _) = self.http.raw("POST /mcp/account", &[], b"");
        assert_eq!(status, 401);
        assert!(
            head.contains("oauth-protected-resource/mcp/account")
                && head.contains("account.self.read")
        );
        for (url, key, value) in [
            (
                "/.well-known/oauth-protected-resource/mcp/account",
                "resource",
                self.resource.as_str(),
            ),
            (
                "/.well-known/oauth-authorization-server",
                "authorization_endpoint",
                "https://baylee.app/api/oauth/authorize",
            ),
        ] {
            let (status, _, bytes) = self.http.raw(&format!("GET {url}"), &[], b"");
            assert_eq!(status, 200);
            assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap()[key], value);
        }
        assert_eq!(
            self.prompt(
                &self
                    .query
                    .replace(CALLBACK, "https://elsewhere.invalid/callback"),
                &self.owner
            )
            .0,
            400
        );
        assert_eq!(
            self.prompt(&self.query.replace("S256", "plain"), &self.owner)
                .0,
            400
        );
        assert_eq!(
            self.prompt(&format!("{}&client_id=test-app", self.query), &self.owner)
                .0,
            400
        );
        assert!(
            !String::from_utf8(self.prompt(&self.query, "").2)
                .unwrap()
                .contains("name=prompt")
        );
        let p = self.issue_prompt();
        let (status, head, _) = self.decide(&p, "deny", SITE, &self.owner);
        assert_eq!(status, 303);
        assert!(head.contains("error=access_denied") && !head.contains("code="));
    }
}
fn projection(http: &Http, token: &str, cookie: &Token) {
    for modern in [false, true] {
        let (status, result) = call(http, token, modern, "central_account_self", json!({}));
        assert_eq!(status, 200);
        let view = &result["result"]["structuredContent"];
        assert_eq!(view.as_object().unwrap().len(), 3);
        assert_eq!(view["display_name"], "Web_Player");
        assert!(view["tag"].is_number() && view["display_name_set_at"].is_number());
        assert_eq!(
            call(
                http,
                token,
                modern,
                "central_account_self",
                json!({"account":"someone else"})
            )
            .1["result"]["isError"],
            true
        );
        assert_eq!(
            call(http, token, modern, "central_mcp_statistics", json!({})).1["error"]["code"],
            -32602
        );
    }
    assert_eq!(
        call(
            http,
            &format!("bcu_{}", cookie.hex().as_str()),
            false,
            "central_account_self",
            json!({})
        )
        .0,
        401
    );
}
pub(super) fn run(
    http: &Http,
    browser: &Browser,
    cookie: &Token,
    runtime: &Runtime,
    db: &DatabaseConnection,
) -> String {
    let resource = format!("{}/mcp/account", http.endpoint.origin());
    let owner = format!("__Host-central={}", cookie.hex().as_str());
    let query = format!(
        "response_type=code&client_id=test-app&redirect_uri={CALLBACK}&scope=account.self.read&resource={resource}&code_challenge_method=S256&code_challenge={CHALLENGE}&state=round-trip"
    );
    let f = Flow {
        http,
        browser,
        resource,
        query,
        owner,
    };
    f.checks();
    // The private endpoint can answer from headers alone. An authorized slow
    // body must still see withdrawal after its access was initially checked.
    let partial = |bearer: Option<&str>| {
        let mut socket = TcpStream::connect(http.address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        write!(socket, "POST /mcp/account HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nMCP-Protocol-Version: 2025-11-25\r\n",http.address).unwrap();
        if let Some(bearer) = bearer {
            write!(socket, "Authorization: Bearer {bearer}\r\n").unwrap();
        }
        write!(socket, "Content-Length: 2\r\n\r\n{{").unwrap();
        socket
    };
    let denied = |socket| {
        let mut status = String::new();
        BufReader::new(socket).read_line(&mut status).unwrap();
        assert!(status.starts_with("HTTP/1.1 401 "));
    };
    denied(partial(None));
    let (code, token) = f.redeem();
    assert_eq!(f.exchange(&code, &"a".repeat(43), &f.resource).0, 400);
    projection(http, &token, cookie);
    assert_eq!(f.exchange(&code, PROOF, &f.resource).0, 400);
    after_logout(http, &token);
    let (_, token) = f.redeem();
    let withdraw = |site: &str| {
        Http::raw_at(
            browser.address,
            "baylee.app",
            "POST /api/oauth/grants",
            &[FORM, ("origin", site), ("cookie", &f.owner)],
            b"decision=withdraw",
        )
        .0
    };
    assert_eq!(withdraw("https://elsewhere.invalid"), 403);
    let mut reading = partial(Some(&token));
    assert_eq!(withdraw(SITE), 200);
    reading.write_all(b"}").unwrap();
    denied(reading);
    after_logout(http, &token);
    let (_, token) = f.redeem();
    for _ in 0..2 {
        assert_eq!(
            http.raw(
                "POST /oauth/revoke",
                &[FORM],
                format!("client_id=test-app&token={token}").as_bytes()
            )
            .0,
            200
        );
    }
    after_logout(http, &token);
    let (_, token) = f.redeem();
    runtime.block_on(db.execute_unprepared("UPDATE central_identity.mcp_account_grants SET created_at=statement_timestamp()-interval '11 minutes',expires_at=statement_timestamp()-interval '1 minute' WHERE phase='access'")).unwrap();
    after_logout(http, &token);
    f.redeem().1
}
