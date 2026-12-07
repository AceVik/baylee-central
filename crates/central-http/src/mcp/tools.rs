//! The allowlist is shared by discovery and execution. All data operations
//! construct a public native request and explicitly select its public answer.
use central_api::{ranked, wire};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Directory,
    Figures,
    Population,
    Seasons,
    Board,
    Stats,
    Account,
}

impl Tool {
    const PUBLIC: [Self; 5] = [
        Self::Directory,
        Self::Figures,
        Self::Population,
        Self::Seasons,
        Self::Board,
    ];

    pub(super) fn allowed(operator: bool) -> &'static [Self] {
        if operator {
            &[Self::Stats]
        } else {
            &Self::PUBLIC
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Directory => "central_gateway_directory",
            Self::Figures => "central_gateway_figures",
            Self::Population => "central_population",
            Self::Seasons => "central_ranked_seasons",
            Self::Board => "central_ranked_board",
            Self::Stats => "central_mcp_statistics",
            Self::Account => "central_account_self",
        }
    }

    pub(super) fn definition(self) -> Value {
        let bytes = |count: usize| json!({"type":"array","minItems":count,"maxItems":count,"items":{"type":"integer","minimum":0,"maximum":255}});
        let id = bytes(16);
        let (description, properties, required) = match self {
            Self::Directory => (
                "Read a page of approved public gateways. Use the final gateway ID to continue.",
                json!({"after": id}),
                vec![],
            ),
            Self::Figures => (
                "Read enrolled account count and a page of gateway-reported activity. Missing gateway reports are unknown.",
                json!({"after": id}),
                vec![],
            ),
            Self::Population => (
                "Read Central's public totals for people, AI accounts and online AI accounts.",
                json!({}),
                vec![],
            ),
            Self::Seasons => (
                "Read a page of ranked seasons, newest first.",
                json!({"before": id}),
                vec![],
            ),
            Self::Board => (
                "Read a page of the public ranked ladder, retaining the AI badge. Omit season for the current season.",
                json!({
                    "season":id, "format":{"enum":ranked::Format::ALL}, "track":{"enum":["player","deck"]},
                    "league":{"enum":ranked::League::PLACED}, "division":{"type":"integer","minimum":1,"maximum":4},
                    "players":{"enum":["everyone","people","ai"]},
                    "after":{"type":"object","properties":{"elo":{"type":"integer"},"account":id,"deck":{"anyOf":[bytes(32),{"type":"null"}]}},"required":["elo","account"],"additionalProperties":false}
                }),
                vec!["format", "track", "league"],
            ),
            Self::Account => (
                "Read your display name, player tag and the date your display name was set (Unix seconds).",
                json!({}),
                vec![],
            ),
            Self::Stats => (
                "Read the process's completed MCP request counts, outcomes, bytes and latency histogram since startup.",
                json!({}),
                vec![],
            ),
        };
        json!({"name":self.name(),"description":description,
               "inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false},
               "annotations":{"readOnlyHint":true,"openWorldHint":false}})
    }

    pub(super) fn read(self, args: Value) -> Option<wire::Request> {
        let ranked = |request| wire::Request::Ranked { request };
        Some(match self {
            Self::Directory | Self::Figures => {
                let After { after } = serde_json::from_value(args).ok()?;
                if after.is_some_and(|id| !v7(id)) {
                    return None;
                }
                if self == Self::Directory {
                    wire::Request::GatewayDirectory { after }
                } else {
                    wire::Request::PublicFigures { after }
                }
            }
            Self::Population => {
                empty(&args)?;
                wire::Request::PublicPopulation {}
            }
            Self::Seasons => {
                let Before { before } = serde_json::from_value(args).ok()?;
                if before.is_some_and(|id| !v7(id)) {
                    return None;
                }
                ranked(ranked::Request::Seasons { before })
            }
            Self::Board => {
                let Board {
                    season,
                    format,
                    track,
                    league,
                    division,
                    after,
                    players,
                } = serde_json::from_value(args).ok()?;
                if !ranked::League::PLACED.contains(&league)
                    || season.is_some_and(|id| !v7(id))
                    || after.is_some_and(|c| !v7(c.account))
                    || division.is_some_and(|d| !(1..=4).contains(&d))
                {
                    return None;
                }
                ranked(ranked::Request::Board {
                    season,
                    format,
                    track,
                    league,
                    division,
                    after,
                    players,
                })
            }
            Self::Stats | Self::Account => return None,
        })
    }

    pub(super) fn project(self, response: wire::Response) -> Option<Value> {
        match (self, response) {
            (Self::Directory, wire::Response::GatewayDirectory { gateways }) => {
                Some(json!({"gateways":gateways}))
            }
            (Self::Figures, wire::Response::PublicFigures { accounts, gateways }) => {
                Some(json!({"accounts":accounts,"gateways":gateways}))
            }
            (Self::Population, wire::Response::PublicPopulation { population }) => {
                Some(json!(population))
            }
            (
                Self::Seasons,
                wire::Response::Ranked {
                    response: ranked::Response::Seasons { items, next },
                },
            ) => Some(json!({"items":items,"next":next})),
            (
                Self::Board,
                wire::Response::Ranked {
                    response:
                        ranked::Response::Board {
                            season,
                            entries,
                            next,
                        },
                },
            ) => Some(json!({"season":season,"entries":entries,"next":next})),
            _ => None,
        }
    }
}

fn v7(id: ranked::Id) -> bool {
    id[6] >> 4 == 7 && id[8] >> 6 == 2
}
pub(super) fn empty(args: &Value) -> Option<()> {
    args.as_object()?.is_empty().then_some(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    after: Option<ranked::Id>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    before: Option<ranked::Id>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Board {
    season: Option<ranked::Id>,
    format: ranked::Format,
    track: ranked::Track,
    league: ranked::League,
    division: Option<u8>,
    after: Option<ranked::Cursor>,
    #[serde(default)]
    players: ranked::ai::BoardPlayers,
}
