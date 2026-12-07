use super::{Endpoint, Outcome, PublicRead, Reply, Rpc, Tool, tools, wire};
use axum::http::StatusCode;
use central_api::Error;
use serde_json::json;

impl<R: PublicRead> Endpoint<R> {
    pub(super) async fn dispatch(
        &self,
        mut rpc: Rpc,
        modern: bool,
        from: Option<crate::in_flight::Client>,
        view: Option<central_identity::mcp_oauth::SelfView>,
    ) -> Reply {
        let allowed = if self.account.is_some() {
            &[Tool::Account][..]
        } else {
            Tool::allowed(self.operator.is_some())
        };
        let mut outcome = Outcome::Success;
        let mut observed = None;
        rpc.params.remove("_meta");
        let value = match rpc.method.as_str() {
            "server/discover" if modern && rpc.params.is_empty() => {
                json!({"supportedVersions":wire::VERSIONS,"capabilities":{"tools":{}}})
            }
            "initialize" if !modern => {
                json!({"protocolVersion":wire::LEGACY,"capabilities":{"tools":{}},"serverInfo":wire::info()})
            }
            "ping" if rpc.params.is_empty() => json!({}),
            "tools/list" if rpc.params.is_empty() => {
                json!({"tools":allowed.iter().map(|t|t.definition()).collect::<Vec<_>>()})
            }
            "tools/call" => {
                let Some(name) = rpc.params.remove("name") else {
                    return Reply::fault(rpc.fault(-32602, "Missing tool name"));
                };
                let Some(tool) = allowed
                    .iter()
                    .find(|t| name.as_str() == Some(t.name()))
                    .copied()
                else {
                    return Reply::fault(rpc.fault(-32602, "Unknown tool"));
                };
                let args = rpc.params.remove("arguments").unwrap_or_else(|| json!({}));
                if !rpc.params.is_empty() || !args.is_object() {
                    return Reply::fault(rpc.fault(-32602, "Invalid tool parameters"));
                }
                observed = Some(tool);
                let value = if tool == Tool::Stats {
                    tools::empty(&args)
                        .map(|()| self.telemetry.0.snapshot())
                        .ok_or(Error::Rejected)
                } else if tool == Tool::Account {
                    view.filter(|_|tools::empty(&args).is_some()).map(|v|json!({"display_name":v.display_name,"tag":v.tag,"display_name_set_at":v.display_name_set_at})).ok_or(Error::Rejected)
                } else if let (Some(reads), Some(request)) = (&self.public, tool.read(args)) {
                    reads
                        .read(request, from)
                        .await
                        .and_then(|r| tool.project(r).ok_or(Error::Unavailable))
                } else {
                    Err(Error::Rejected)
                };
                match value {
                    Ok(value) => {
                        json!({"content":[{"type":"text","text":value.to_string()}],"structuredContent":value})
                    }
                    Err(error) => {
                        let text = match error {
                            Error::Busy => {
                                outcome = Outcome::Busy;
                                "Read budget exhausted"
                            }
                            Error::Rejected => {
                                outcome = Outcome::Invalid;
                                "Invalid read arguments"
                            }
                            _ => {
                                outcome = Outcome::Unavailable;
                                "Public read unavailable"
                            }
                        };
                        json!({"isError":true,"content":[{"type":"text","text":text}]})
                    }
                }
            }
            "server/discover" | "ping" | "tools/list" if !rpc.params.is_empty() => {
                return Reply::fault(rpc.fault(-32602, "Invalid parameters"));
            }
            _ => {
                return Reply::fault(wire::error(
                    if modern {
                        StatusCode::NOT_FOUND
                    } else {
                        StatusCode::OK
                    },
                    -32601,
                    "Method not found",
                    &rpc.id,
                ));
            }
        };
        Reply::json(
            StatusCode::OK,
            &rpc.complete(modern, value),
            outcome,
            observed,
        )
    }
}
