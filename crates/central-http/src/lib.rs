//! HTTP and WebSocket listeners for the account service.
//!
//! The native, browser and game page interfaces share the identity service.
//! The executable configures the listeners for local or deployed operation.
#![forbid(unsafe_code)]

mod addresses;
mod advent;
mod badges;
mod boundary;
mod browser;
mod call_relay;
mod countries;
mod in_flight;
mod mcp;
mod media;
mod native;
mod page;
mod pictures;
mod ranked_socket;
mod relay;
mod release;
mod reports;
mod seen;
mod server;
mod slots;
mod unplaced;
mod uploads;
mod ws;

pub use browser::{BrowserOrigin, REQUEST_BYTES as BROWSER_REQUEST_BYTES};
pub use countries::{Countries, Unread as CountriesUnread};
pub use mcp::McpConfig;
pub use server::DevelopmentServer;
