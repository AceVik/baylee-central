//! The same deployed public service answers native and MCP readers. This
//! checks parity on real TCP and PostgreSQL and charges the same IP budget.
use super::Http;
use central_api::{PROTOCOL_HEADER, PROTOCOL_VERSION};
use serde_json::{Value, json};
pub(crate) fn check(http: &Http) {
    // A distinct fixture address keeps the 60-read window independent of
    // other SDK scenarios. Public identity-service budgets remain in force.
    let hop = ("X-Forwarded-For", "198.18.221.82");
    let native = [
        ("content-type", "application/json"),
        (PROTOCOL_HEADER, PROTOCOL_VERSION),
        hop,
    ];
    let mcp = [
        ("content-type", "application/json"),
        ("accept", "application/json, text/event-stream"),
        ("mcp-protocol-version", "2026-07-28"),
        ("mcp-method", "tools/call"),
        ("mcp-name", "central_population"),
        hop,
    ];
    let body = json!({"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"central_population","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"central-test","version":"1"},"io.modelcontextprotocol/clientCapabilities":{}}}});
    let call = serde_json::to_vec(&body).unwrap();
    let native_population = || {
        http.raw(
            "POST /v1/native",
            &native,
            br#"{"operation":"public_population"}"#,
        )
    };
    let (status, _, bytes) = native_population();
    assert_eq!(status, 200);
    let original: Value = serde_json::from_slice(&bytes).unwrap();
    let (status, _, bytes) = http.raw("POST /mcp", &mcp, &call);
    assert_eq!(status, 200);
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        result["result"]["structuredContent"],
        original["population"]
    );
    assert!(result["result"]["structuredContent"]["ai_accounts"].is_number());
    // Alternate APIs. A fresh route budget would leave room on both after 60.
    for i in 2..60 {
        if i % 2 == 0 {
            let (status, _, _) = native_population();
            assert_eq!(status, 200);
        } else {
            let (status, _, bytes) = http.raw("POST /mcp", &mcp, &call);
            assert_eq!(status, 200);
            let result: Value = serde_json::from_slice(&bytes).unwrap();
            assert!(result["result"]["structuredContent"].is_object());
        }
    }
    assert_eq!(native_population().0, 429);
    let (status, _, bytes) = http.raw("POST /mcp", &mcp, &call);
    assert_eq!(status, 200);
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result["result"]["isError"], true);
}
