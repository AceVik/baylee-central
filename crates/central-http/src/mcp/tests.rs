use super::*;
use axum::{body::Body, http::HeaderValue};
use central_api::Token;
use central_api::gateway::PublicPopulation;
use http_body_util::BodyExt as _;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use tower::ServiceExt;

#[derive(Default)]
struct Fixture {
    calls: AtomicUsize,
}
impl PublicRead for Arc<Fixture> {
    fn read(
        &self,
        request: NativeRequest,
        _: Option<crate::in_flight::Client>,
    ) -> impl Future<Output = Result<NativeResponse, Error>> + Send {
        self.calls.fetch_add(1, Ordering::Relaxed);
        std::future::ready(match request {
            NativeRequest::PublicPopulation {} => Ok(NativeResponse::PublicPopulation {
                population: PublicPopulation {
                    human_accounts: 17,
                    ai_accounts: 3,
                    ai_online: 1,
                },
            }),
            NativeRequest::GatewayDirectory { .. } => {
                Ok(NativeResponse::GatewayDirectory { gateways: vec![] })
            }
            NativeRequest::PublicFigures { .. } => Ok(NativeResponse::PublicFigures {
                accounts: 17,
                gateways: vec![],
            }),
            NativeRequest::Ranked {
                request: central_api::ranked::Request::Seasons { .. },
            } => Ok(NativeResponse::Ranked {
                response: central_api::ranked::Response::Seasons {
                    items: vec![],
                    next: None,
                },
            }),
            NativeRequest::Ranked {
                request: central_api::ranked::Request::Board { .. },
            } => Err(Error::Busy),
            _ => panic!("a non-public query reached the fixture"),
        })
    }
}
const HOST: &str = "127.0.0.1:49391";
fn guarded(app: Router) -> Router {
    crate::boundary::with_routes(
        HeaderValue::from_static(HOST),
        central_api::MAX_WIRE_BYTES,
        16,
        app,
    )
}
fn request(path: &str, modern: bool, method: &str, mut params: Value) -> Request {
    let mut builder = Request::post(path)
        .header("host", HOST)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream");
    if modern {
        params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion":wire::MODERN,"io.modelcontextprotocol/clientInfo":{"name":"tester","version":"1"},"io.modelcontextprotocol/clientCapabilities":{}});
        builder = builder
            .header("mcp-protocol-version", wire::MODERN)
            .header("mcp-method", method);
        if let Some(name) = params.get("name").and_then(Value::as_str) {
            builder = builder.header("mcp-name", name);
        }
    } else if method != "initialize" {
        builder = builder.header("mcp-protocol-version", wire::LEGACY);
    }
    let mut body = json!({"jsonrpc":"2.0","method":method,"params":params,"id":1});
    if method == "notifications/initialized" {
        body.as_object_mut().unwrap().remove("id");
    }
    builder.body(Body::from(body.to_string())).unwrap()
}
async fn ask(app: &Router, req: Request) -> (StatusCode, Value) {
    let response = app.clone().oneshot(req).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), RESPONSE_BYTES + 1)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
fn params(name: &str, args: Value) -> Value {
    let mut result = json!({"name":name});
    result["arguments"] = args;
    result
}

#[tokio::test]
async fn both_eras_discover_and_call_all_public_tools() {
    let f = Arc::new(Fixture::default());
    let app = guarded(public(f.clone(), Telemetry::default(), None));
    let init = json!({"protocolVersion":wire::LEGACY,"clientInfo":{"name":"client","version":"1"},"capabilities":{}});
    assert_eq!(
        ask(&app, request("/mcp", false, "initialize", init))
            .await
            .1["result"]["protocolVersion"],
        wire::LEGACY
    );
    assert_eq!(
        ask(
            &app,
            request("/mcp", false, "notifications/initialized", json!({}))
        )
        .await,
        (StatusCode::ACCEPTED, Value::Null)
    );
    let (_, discovery) = ask(&app, request("/mcp", true, "server/discover", json!({}))).await;
    assert_eq!(
        discovery["result"]["supportedVersions"],
        json!(wire::VERSIONS)
    );
    for modern in [false, true] {
        let (_, v) = ask(&app, request("/mcp", modern, "tools/list", json!({}))).await;
        assert_eq!(v["result"]["tools"].as_array().unwrap().len(), 5);
        assert_eq!(v["result"].get("resultType").is_some(), modern);
        for &tool in &Tool::PUBLIC {
            let args = if tool == Tool::Board {
                json!({"format":"standard","track":"player","league":"gold","players":"people"})
            } else {
                json!({})
            };
            let (status, v) = ask(
                &app,
                request("/mcp", modern, "tools/call", params(tool.name(), args)),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            if tool == Tool::Board {
                assert_eq!(v["result"]["isError"], true);
            } else {
                assert!(v["result"]["structuredContent"].is_object());
            }
            if tool == Tool::Population {
                assert_eq!(
                    v["result"]["structuredContent"],
                    json!({"human_accounts":17,"ai_accounts":3,"ai_online":1})
                );
            }
        }
    }
    assert_eq!(f.calls.load(Ordering::Relaxed), 10);
}

#[tokio::test]
async fn origin_scope_protocol_and_boundaries_fail_before_public_reads() {
    let f = Arc::new(Fixture::default());
    let app = guarded(public(f.clone(), Telemetry::default(), None));
    let call = || {
        request(
            "/mcp",
            true,
            "tools/call",
            params(Tool::Population.name(), json!({})),
        )
    };
    for (header, value, status) in [
        (
            "authorization",
            "Bearer PRIVATE_CANARY",
            StatusCode::FORBIDDEN,
        ),
        ("cookie", "sid=PRIVATE_CANARY", StatusCode::FORBIDDEN),
        ("origin", "http://elsewhere.invalid", StatusCode::FORBIDDEN),
        ("mcp-method", "tools/list", StatusCode::BAD_REQUEST),
        (
            "mcp-name",
            "central_gateway_directory",
            StatusCode::BAD_REQUEST,
        ),
        (
            "mcp-protocol-version",
            wire::LEGACY,
            StatusCode::BAD_REQUEST,
        ),
        (
            "content-type",
            "text/plain",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        ("accept", "text/html", StatusCode::NOT_ACCEPTABLE),
    ] {
        let mut req = call();
        req.headers_mut()
            .insert(header, HeaderValue::from_static(value));
        let (seen, v) = ask(&app, req).await;
        assert_eq!(seen, status, "{header}");
        assert!(!v.to_string().contains("PRIVATE_CANARY"));
    }
    let mut req = call();
    req.headers_mut()
        .append("mcp-name", HeaderValue::from_static("central_population"));
    assert_eq!(ask(&app, req).await.1["error"]["code"], -32020);
    let req = request(
        "/mcp",
        true,
        "tools/call",
        params("central_mcp_statistics", json!({})),
    );
    assert_eq!(ask(&app, req).await.1["error"]["code"], -32602);
    let req = request(
        "/mcp",
        true,
        "tools/call",
        params(Tool::Population.name(), json!({"target":"PRIVATE_CANARY"})),
    );
    let (_, bad) = ask(&app, req).await;
    assert_eq!(bad["result"]["isError"], true);
    assert!(!bad.to_string().contains("PRIVATE_CANARY"));
    let req = request("/mcp", true, "unrecognized", json!({}));
    let (status, v) = ask(&app, req).await;
    assert_eq!(
        (status, v["error"]["code"].as_i64()),
        (StatusCode::NOT_FOUND, Some(-32601))
    );
    let req = Request::post("/mcp")
        .header("host", HOST)
        .body(Body::from(vec![b'x'; REQUEST_BYTES + 1]))
        .unwrap();
    assert_eq!(ask(&app, req).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(f.calls.load(Ordering::Relaxed), 0);
    let mut req = call();
    let encoded = format!("=?base64?{}?=", wire_encode(Tool::Population.name()));
    req.headers_mut()
        .insert("mcp-name", HeaderValue::from_str(&encoded).unwrap());
    assert_eq!(ask(&app, req).await.0, StatusCode::OK);
}
fn wire_encode(s: &str) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(s)
}

#[tokio::test]
async fn discovery_spends_the_protocol_budget_without_a_backend_read() {
    let reads = Arc::new(Fixture::default());
    let app = guarded(public(reads.clone(), Telemetry::default(), None));
    for _ in 0..REQUESTS_PER_MINUTE {
        assert_eq!(
            ask(&app, request("/mcp", true, "server/discover", json!({})))
                .await
                .0,
            StatusCode::OK
        );
    }
    assert_eq!(
        ask(&app, request("/mcp", true, "tools/list", json!({})))
            .await
            .0,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(reads.calls.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn malformed_objects_version_and_optional_client_identity() {
    let app = guarded(public(
        Arc::new(Fixture::default()),
        Telemetry::default(),
        None,
    ));
    let body = |text: &str, version: &str| {
        Request::post("/mcp")
            .header("host", HOST)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json,text/event-stream")
            .header("mcp-method", "tools/list")
            .header("mcp-protocol-version", version)
            .body(Body::from(text.to_owned()))
            .unwrap()
    };
    let text = r#"{"jsonrpc":"2.0","id":9,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}"#;
    let (status, v) = ask(&app, body(text, wire::MODERN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        v["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "baylee-central"
    );
    let next = text.replace(wire::MODERN, "2099-01-01");
    let (status, v) = ask(&app, body(&next, "2099-01-01")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(v["error"]["code"], -32022);
    assert_eq!(v["error"]["data"]["supported"], json!(wire::VERSIONS));
    for invalid in [
        text.replace(r#""id":9"#, r#""id":null"#),
        text.replace(r#""_meta":{"#, r#""_meta":{},"_meta":{"#),
        text.replace(r#""id":9"#, r#""id":8,"id":9"#),
        r#"["2.0",9,"tools/list",{}]"#.into(),
    ] {
        assert_eq!(
            ask(&app, body(&invalid, wire::MODERN)).await.0,
            StatusCode::BAD_REQUEST
        );
    }
}

#[tokio::test]
async fn simultaneous_work_is_bounded_and_cancelled_slots_are_reusable() {
    struct Paused {
        entered: Arc<Semaphore>,
        resume: Arc<Semaphore>,
    }
    impl PublicRead for Paused {
        async fn read(
            &self,
            _: NativeRequest,
            _: Option<crate::in_flight::Client>,
        ) -> Result<NativeResponse, Error> {
            self.entered.add_permits(1);
            self.resume.acquire().await.unwrap().forget();
            Ok(NativeResponse::GatewayDirectory { gateways: vec![] })
        }
    }
    let entered = Arc::new(Semaphore::new(0));
    let resume = Arc::new(Semaphore::new(0));
    let app = guarded(public(
        Paused {
            entered: entered.clone(),
            resume: resume.clone(),
        },
        Telemetry::default(),
        None,
    ));
    let call = || {
        request(
            "/mcp",
            true,
            "tools/call",
            params(Tool::Directory.name(), json!({})),
        )
    };
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..CONCURRENT {
        tasks.spawn(app.clone().oneshot(call()));
    }
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        entered.acquire_many(u32::try_from(CONCURRENT).unwrap()),
    )
    .await
    .unwrap()
    .unwrap()
    .forget();
    assert_eq!(ask(&app, call()).await.0, StatusCode::TOO_MANY_REQUESTS);
    tasks.shutdown().await;
    resume.add_permits(1);
    assert_eq!(ask(&app, call()).await.0, StatusCode::OK);
}

#[tokio::test]
async fn operator_credentials_expiry_rotation_and_statistics_are_separate() {
    let token = Token::generate().unwrap();
    let stats = Telemetry::default();
    let public = guarded(public(Arc::new(Fixture::default()), stats.clone(), None));
    let call = || {
        request(
            "/mcp/operator",
            true,
            "tools/call",
            params(Tool::Stats.name(), json!({})),
        )
    };
    let op = |digest, expiry| {
        guarded(operator(
            Operator {
                listen: HOST.into(),
                token_sha256: digest,
                expires_at: expiry,
            },
            stats.clone(),
        ))
    };
    let service = op(token.digest(), None);
    let mut private = call();
    let bearer = format!("Bearer bcm_{}", token.hex().as_str());
    let set = |r: &mut Request, header: &str| {
        r.headers_mut()
            .insert("authorization", HeaderValue::from_str(header).unwrap());
    };
    // The boundary must reject the missing operator credential at headers.
    // The body panics deterministically if any layer polls it.
    *private.body_mut() = Body::new(
        http_body_util::Full::new(Bytes::from_static(b"synthetic")).map_frame(
            |_| -> hyper::body::Frame<Bytes> { panic!("read body before credential check") },
        ),
    );
    assert_eq!(ask(&service, private).await.0, StatusCode::UNAUTHORIZED);
    for credential in [
        token.bearer().to_string(),
        format!("Bearer bat_{}", token.hex().as_str()),
        format!("Bearer brt_{}", token.hex().as_str()),
    ] {
        private = call();
        set(&mut private, &credential);
        assert_eq!(ask(&service, private).await.0, StatusCode::UNAUTHORIZED);
    }
    for _ in 0..3 {
        let _ = ask(
            &public,
            request(
                "/mcp",
                true,
                "tools/call",
                params(Tool::Population.name(), json!({})),
            ),
        )
        .await;
    }
    private = call();
    set(&mut private, &bearer);
    let (_, v) = ask(&service, private).await;
    let snapshot = &v["result"]["structuredContent"];
    assert_eq!(snapshot["public"]["requests"], 3);
    assert_eq!(snapshot["public"]["outcomes"]["success"], 3);
    assert_eq!(snapshot["operator"]["outcomes"]["denied"], 4);
    assert_eq!(
        snapshot["public"]["latency_us_buckets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap())
            .sum::<u64>(),
        3
    );
    assert!(snapshot["public"]["output_bytes"].as_u64().unwrap() > 0);
    assert!(!v.to_string().contains(token.hex().as_str()));
    for revoked in [
        op(token.digest(), Some(1)),
        op(Token::generate().unwrap().digest(), None),
    ] {
        private = call();
        set(&mut private, &bearer);
        assert_eq!(ask(&revoked, private).await.0, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(ask(&public, call()).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        ask(&service, request("/mcp", true, "tools/list", json!({})))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
}
#[test]
fn operator_handoff_measurements_are_four_process_lifetime_counts() {
    let stats = Telemetry::default();
    for event in [
        super::HandoffEvent::Request,
        super::HandoffEvent::Request,
        super::HandoffEvent::Issued,
        super::HandoffEvent::Opened,
        super::HandoffEvent::AuthorizationEnded,
    ] {
        stats.handoff(event);
    }
    assert_eq!(
        stats.0.snapshot()["model_handoffs"],
        json!({"requests":2,"tickets_issued":1,"sockets_opened":1,"authorization_ended":1})
    );
}
