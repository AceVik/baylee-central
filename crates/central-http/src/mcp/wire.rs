//! The two revisions share dispatch but negotiate differently. No caller
//! supplied text, apart from the protocol's request ID, enters an error.
use axum::http::{HeaderMap, StatusCode};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};

pub(super) const MODERN: &str = "2026-07-28";
pub(super) const LEGACY: &str = "2025-11-25";
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
pub(super) const VERSIONS: [&str; 2] = [MODERN, LEGACY];
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rpc {
    pub jsonrpc: String,
    #[serde(default, deserialize_with = "id")]
    pub id: Value,
    pub method: String,
    #[serde(default, deserialize_with = "super::object::parameters")]
    pub params: serde_json::Map<String, Value>,
}

pub(super) fn single<'a>(headers: &'a HeaderMap, key: &str) -> Option<&'a str> {
    let mut values = headers.get_all(key).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

fn id<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Value, D::Error> {
    let value = Value::deserialize(input)?;
    if value.as_i64().is_some() || value.as_str().is_some_and(|s| s.len() <= 128) {
        Ok(value)
    } else {
        Err(serde::de::Error::custom("invalid request ID"))
    }
}

pub(super) struct Fault(pub StatusCode, pub Value);
pub(super) fn error(status: StatusCode, code: i32, message: &'static str, id: &Value) -> Fault {
    Fault(
        status,
        json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}),
    )
}

impl Rpc {
    pub(super) fn era(&self, headers: &HeaderMap) -> Result<bool, Fault> {
        let version = single(headers, "mcp-protocol-version");
        let body_version = self.params.get("_meta").and_then(|m| m.get(VERSION));
        let mismatch = || self.fault(-32020, "Header mismatch");
        if self.jsonrpc != "2.0" {
            return Err(error(
                StatusCode::BAD_REQUEST,
                -32600,
                "Invalid request",
                &Value::Null,
            ));
        }
        if body_version.is_none()
            && !headers.contains_key("mcp-method")
            && !headers.contains_key("mcp-name")
            && (version == Some(LEGACY)
                || (self.method == "initialize" && !headers.contains_key("mcp-protocol-version")))
        {
            if self.method == "initialize"
                && !(self
                    .params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .is_some()
                    && self
                        .params
                        .get("capabilities")
                        .is_some_and(Value::is_object)
                    && client_info(self.params.get("clientInfo")))
            {
                return Err(self.fault(-32602, "Invalid initialization parameters"));
            }
            return Ok(false);
        }
        let version = version.ok_or_else(mismatch)?;
        if Some(version) != body_version.and_then(Value::as_str) {
            return Err(mismatch());
        }
        if version != MODERN {
            let mut err = self.fault(-32022, "Unsupported protocol version");
            err.1["error"]["data"] = json!({"supported":VERSIONS,"requested":version});
            return Err(err);
        }
        if single(headers, "mcp-method") != Some(self.method.as_str()) {
            return Err(mismatch());
        }
        let meta = &self.params["_meta"];
        if meta
            .get("io.modelcontextprotocol/clientInfo")
            .is_some_and(|info| !client_info(Some(info)))
            || !meta
                .get("io.modelcontextprotocol/clientCapabilities")
                .is_some_and(Value::is_object)
        {
            return Err(self.fault(-32602, "Invalid request metadata"));
        }
        let name_key = match self.method.as_str() {
            "tools/call" | "prompts/get" => Some("name"),
            "resources/read" => Some("uri"),
            _ => None,
        };
        if let Some(key) = name_key {
            let name = single(headers, "mcp-name").ok_or_else(mismatch)?;
            let expected = self
                .params
                .get(key)
                .and_then(Value::as_str)
                .ok_or_else(mismatch)?;
            let same = if let Some(encoded) = name
                .strip_prefix("=?base64?")
                .and_then(|n| n.strip_suffix("?="))
            {
                STANDARD
                    .decode(encoded)
                    .is_ok_and(|bytes| bytes == expected.as_bytes())
            } else {
                name == expected
            };
            if !same {
                return Err(mismatch());
            }
        }
        Ok(true)
    }

    pub(super) fn fault(&self, code: i32, message: &'static str) -> Fault {
        error(StatusCode::BAD_REQUEST, code, message, &self.id)
    }

    pub(super) fn complete(&self, modern: bool, mut result: Value) -> Value {
        if modern {
            result["resultType"] = json!("complete");
            result["_meta"]["io.modelcontextprotocol/serverInfo"] = info();
        }
        json!({"jsonrpc":"2.0","id":self.id,"result":result})
    }
}

fn client_info(v: Option<&Value>) -> bool {
    v.is_some_and(|v| {
        ["name", "version"]
            .iter()
            .all(|key| v.get(key).is_some_and(Value::is_string))
    })
}

pub(super) fn info() -> Value {
    json!({"name":"baylee-central","version":env!("CARGO_PKG_VERSION")})
}
