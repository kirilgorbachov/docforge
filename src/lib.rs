//! docforge — a Rust-native documentation framework and static compiler.
//! Diagnostics are intentionally rich values; passing Vec<Diagnostic> keeps
//! call sites readable, so the large-error style lint is allowed.
#![allow(
    clippy::result_large_err,
    clippy::type_complexity,
    clippy::too_many_arguments,
    clippy::only_used_in_recursion
)]

pub mod assets;
pub mod build;
pub mod cli;
pub mod config;
pub mod content;
pub mod diagnostics;
pub mod directives;
pub mod frontmatter;
pub mod highlight;
pub mod init;
pub mod markdown;
pub mod model;
pub mod search;
pub mod server;
pub mod slug;
pub mod template;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NAME: &str = "docforge";
