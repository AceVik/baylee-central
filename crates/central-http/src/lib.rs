//! Local HTTP foundation, reusable as a library by integration tests and the CLI.
//!
//! Supports the optional native account protocol with encrypted-document storage,
//! and the website's browser listener for registration and sign-in.
//! Human-data intake and readiness stay disabled. The listener and database
//! provisioning remain development-only; this is not a production launch path.
#![forbid(unsafe_code)]

mod addresses;
mod advent;
mod badges;
mod boundary;
mod browser;
mod countries;
mod in_flight;
mod mcp;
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
