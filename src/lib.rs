//! Autocontest-Harness core. The `ach` binary in `main.rs` is a thin CLI over these modules.
//! Contract: `docs/CONTRACT.md`. Every command keeps the JSON shapes that agents and prompts rely on.

pub mod amend;
pub mod approval;
pub mod assets;
pub mod board;
pub mod budget;
pub mod clean;
pub mod collect;
pub mod config;
pub mod dedupe;
pub mod doctor;
pub mod error;
pub mod evaluation;
pub mod evidence;
pub mod guard;
pub mod handoff;
pub mod http;
pub mod init;
pub mod install;
pub mod launch;
pub mod ledger;
pub mod lifecycle;
pub mod paths;
pub mod process;
pub mod profile;
pub mod readiness;
pub mod registry;
pub mod route;
pub mod rubric;
pub mod rules;
pub mod runners;
pub mod runtime;
pub mod schedule;
pub mod sources;
pub mod store;
pub mod submission;
pub mod text;
pub mod workspaces;

/// Contract shared with the managed controller package; checked before any controller side effect.
pub const CONTROL_PROTOCOL: u32 = 2;
