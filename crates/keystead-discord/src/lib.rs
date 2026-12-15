//! Keystead Discord bot.
//!
//! Reads the sealed bot file the desktop app writes (see
//! `keystead_core::discord`) and lets the owners search, show and share
//! the items in it through Discord slash commands; `/neu` writes a new
//! item into the inbox the desktop app takes over. Everything except
//! [`bot`] works without Discord and is unit-tested.

pub mod bot;
pub mod botfile;
pub mod config;
pub mod format;
pub mod newitem;
pub mod search;
pub mod shares;
