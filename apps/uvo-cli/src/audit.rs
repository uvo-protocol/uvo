//! `uvo audit` — verify an audit log written by this CLI.
//!
//! `uvo genesis --audit-log <path> --unsafe-admin` writes the log through
//! `uvo_storage::audit_log`; `uvo audit verify <path>` walks the same chain
//! from the file and prints the verdict: the number of entries that verified
//! and the head hash to anchor, or the FIRST break with its sequence number
//! and reason. A break exits non-zero; an unreadable file is an error.
//!
//! Verification is read-only and needs no flag: safe mode gates actions that
//! write or run something, never inspection.

use clap::{Args, Subcommand};
use uvo_storage::audit_log::verify_bytes;

/// Arguments of the `audit` subcommand group.
#[derive(Args)]
pub struct AuditArgs {
    /// What to do with the log.
    #[command(subcommand)]
    pub what: AuditCommand,
}

/// The actions of `uvo audit`.
#[derive(Subcommand)]
pub enum AuditCommand {
    /// Verify an audit log's hash chain: on success the number of entries and
    /// the head hash; on a break the first broken entry and why it broke.
    Verify {
        /// Path to the audit log.
        file: String,
    },
}

/// The verdict of a verification: the report to print, and whether the chain
/// held end to end (a break is a verdict, not an execution error).
pub struct Verdict {
    /// What to print.
    pub report: String,
    /// True when every entry verified.
    pub passed: bool,
}

/// Run `uvo audit verify <file>`.
pub fn run_audit(args: &AuditArgs) -> Result<Verdict, String> {
    match &args.what {
        AuditCommand::Verify { file } => {
            let bytes = std::fs::read(file).map_err(|error| format!("read {file}: {error}"))?;
            Ok(match verify_bytes(&bytes) {
                Ok(verified) => Verdict {
                    report: format!(
                        "audit verify: ok\nentries = {}\nhead = {}\n",
                        verified.entries, verified.head
                    ),
                    passed: true,
                },
                Err(broken) => Verdict {
                    report: format!(
                        "audit verify: broken\nentry = {}\nreason = {}\n",
                        broken.seq, broken.reason
                    ),
                    passed: false,
                },
            })
        }
    }
}
