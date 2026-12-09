//! All git logic. Every call goes through the installed `git` executable.

pub mod changes;
pub mod diff;
pub mod init;
pub mod inspect;
pub mod log;
pub mod network;
pub mod publish;
pub mod redact;
pub mod remote;
pub mod rewrite;
pub mod runner;
pub mod status;
