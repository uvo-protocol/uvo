//! `uvo escrow` — the escrow protocol (UVO-0012) driven end to end from the
//! CLI, with its digest frozen byte-exact by the tests.
//!
//! The command adds no protocol of its own: it builds one fixed world (four
//! identities — issuer, payer, payee, arbiter — one `TEST` class and one object
//! issued to the payer), opens a real [`Escrow`] over it with `uvo-escrow`,
//! applies every plan through [`uvo_execution::apply`], and resolves the escrow
//! by `release`, `refund`, `claim` or `expire`. It then prints a digest of the
//! whole run — SHA-256 over the canonical CBOR encoding of the run's trace
//! lines — the way `uvo net --simulate` prints its `trace_digest`.
//!
//! `uvo escrow refuse --case <name>` attempts a transition the protocol MUST
//! refuse (a non-arbiter releasing, an early claim, an arbiter acting at the
//! deadline, a closed escrow, an object that does not exist) and exits zero
//! only when the refusal actually happens; a protocol that accepted the
//! forbidden transition fails the command.
//!
//! Determinism: every identity, device, nonce and logical tick is a fixed
//! constant — no wall clock, no randomness, no float. Signatures are modelled,
//! as everywhere outside the HIDE path: the caller's [`AuthReport`] marks each
//! declared signer verified and the engine checks authorisation against it.
//! This is a local demonstration, not a network, and it issues nothing.

use clap::{Args, Subcommand};
use uvo_escrow::{Escrow, EscrowError, Params, Plan};
use uvo_execution::{apply, AuthReport};
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{SignerRef, Transaction, TxBody};
use uvo_types::{ChainId, DeviceId, DomainId, EntityId, Hash32, ObjectId, Quantity, TxId};
use uvo_value::{derive_object_id, AssetClass};

/// The domain byte of the fixed world.
const DOMAIN_BYTE: u8 = 9;
/// The amount issued to the payer, in the smallest unit.
const ISSUE_AMOUNT: u128 = 1000;
/// The nonce of the fixed issuance.
const ISSUE_NONCE: u64 = 1;
/// The escrow nonce: with the parties and the object it derives the escrow id.
const ESCROW_NONCE: u64 = 1;
/// The logical tick the escrow opens at (never a wall clock).
const OPENS_AT: u64 = 0;
/// The logical tick of the escrow deadline.
const DEADLINE: u64 = 100;
/// A logical tick strictly before the deadline.
const BEFORE_DEADLINE: u64 = 50;
/// A logical tick strictly after the deadline.
const AFTER_DEADLINE: u64 = 150;

/// Arguments of the `escrow` subcommand.
#[derive(Args)]
pub struct EscrowArgs {
    /// The escrow action: `simulate` (the default when omitted) or `refuse`.
    #[command(subcommand)]
    pub what: Option<EscrowCommand>,
}

/// The actions of `uvo escrow`.
#[derive(Subcommand)]
pub enum EscrowCommand {
    /// Run the fixed escrow scenario end to end and print its digest.
    Simulate {
        /// How the escrow resolves: `release` (the default), `refund`,
        /// `claim` or `expire`.
        #[arg(long, default_value = "release")]
        resolve: String,
    },
    /// Attempt a transition the protocol must refuse, and print the refusal.
    Refuse {
        /// The refusal case: `not-arbiter` (the default), `early-claim`,
        /// `after-deadline`, `closed` or `unknown-object`.
        #[arg(long, default_value = "not-arbiter")]
        case: String,
    },
}

/// Run the requested escrow action and return the report to print.
pub fn run_escrow(args: &EscrowArgs) -> Result<String, String> {
    match &args.what {
        None => simulate(Resolution::Release),
        Some(EscrowCommand::Simulate { resolve }) => simulate(Resolution::parse(resolve)?),
        Some(EscrowCommand::Refuse { case }) => refuse(RefusalCase::parse(case)?),
    }
}

/// How the fixed escrow resolves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Resolution {
    /// The arbiter releases to the payee before the deadline.
    Release,
    /// The arbiter refunds the payer before the deadline.
    Refund,
    /// The payee claims at or after the deadline.
    Claim,
    /// An unclaimed escrow is released back to the payer after the deadline.
    Expire,
}

impl Resolution {
    fn parse(text: &str) -> Result<Self, String> {
        match text {
            "release" => Ok(Self::Release),
            "refund" => Ok(Self::Refund),
            "claim" => Ok(Self::Claim),
            "expire" => Ok(Self::Expire),
            other => Err(format!(
                "unknown resolution `{other}` (use `release`, `refund`, `claim` or `expire`)"
            )),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Refund => "refund",
            Self::Claim => "claim",
            Self::Expire => "expire",
        }
    }

    /// The logical tick of the transition (strictly before the deadline where
    /// only the arbiter may act, at or after it where only the payee may).
    fn at(self) -> u64 {
        match self {
            Self::Release | Self::Refund => BEFORE_DEADLINE,
            Self::Claim => DEADLINE,
            Self::Expire => AFTER_DEADLINE,
        }
    }
}

/// A transition the protocol must refuse, attempted against the fixed world.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RefusalCase {
    /// The payer — not the arbiter — attempts a release before the deadline.
    NotArbiter,
    /// The payee attempts a claim before the deadline.
    EarlyClaim,
    /// The arbiter attempts a release at the deadline.
    AfterDeadline,
    /// A release is attempted on an escrow that already resolved.
    Closed,
    /// An escrow is opened over an object that does not exist.
    UnknownObject,
}

impl RefusalCase {
    fn parse(text: &str) -> Result<Self, String> {
        match text {
            "not-arbiter" => Ok(Self::NotArbiter),
            "early-claim" => Ok(Self::EarlyClaim),
            "after-deadline" => Ok(Self::AfterDeadline),
            "closed" => Ok(Self::Closed),
            "unknown-object" => Ok(Self::UnknownObject),
            other => Err(format!(
                "unknown refusal case `{other}` (use `not-arbiter`, `early-claim`, \
                 `after-deadline`, `closed` or `unknown-object`)"
            )),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::NotArbiter => "not-arbiter",
            Self::EarlyClaim => "early-claim",
            Self::AfterDeadline => "after-deadline",
            Self::Closed => "closed",
            Self::UnknownObject => "unknown-object",
        }
    }
}

fn eid(n: u8) -> EntityId {
    EntityId::from_bytes([n; 32])
}

fn did(n: u8) -> DeviceId {
    DeviceId::from_bytes([100 + n; 32])
}

fn domain() -> DomainId {
    DomainId::from_bytes([DOMAIN_BYTE; 32])
}

fn chain() -> ChainId {
    ChainId::from_bytes([1u8; 32])
}

/// The issuer of the fixed `TEST` class.
fn issuer() -> EntityId {
    eid(1)
}

/// The payer: the object's owner and the principal of the release mandate.
fn payer() -> EntityId {
    eid(2)
}

/// The payee: the party a release or a claim pays.
fn payee() -> EntityId {
    eid(3)
}

/// The arbiter: the party that may release or refund before the deadline.
fn arbiter() -> EntityId {
    eid(4)
}

/// An object id that is never created in the fixed world.
fn unknown_object() -> ObjectId {
    ObjectId::from_bytes([0xEE; 32])
}

/// The fixed world: a state with four identities and the `TEST` class, and the
/// object issued to the payer.
struct World {
    state: State,
    object: ObjectId,
}

fn world() -> Result<World, String> {
    let mut state = State::new(domain());
    for n in 1..=4u8 {
        state.identities.insert(
            eid(n),
            IdentitySnapshot {
                root: Hash32::from_bytes([n; 32]),
                devices: vec![did(n)],
                epoch: 0,
            },
        );
    }
    let class = AssetClass::new("TEST", 0, Some(issuer()), domain());
    let asset = class.id;
    state.register_asset(class);

    let issue = Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: OPENS_AT,
        nonce: ISSUE_NONCE,
        body: TxBody::Issue {
            asset,
            to: payer(),
            amount: Quantity::new(ISSUE_AMOUNT),
        },
        signers: vec![SignerRef {
            identity: issuer(),
            device: did(1),
        }],
    };
    let report = auth_for(&issue.signers);
    let state = apply(&state, &issue, &report)
        .map_err(|rejection| format!("the fixed issuance was refused: {rejection}"))?;
    let object = derive_object_id(asset, Quantity::new(ISSUE_AMOUNT), payer(), issue.id(), 0);
    Ok(World { state, object })
}

/// The fixed escrow parameters over `object`.
fn params(object: ObjectId) -> Params {
    Params {
        payer: payer(),
        payee: payee(),
        arbiter: arbiter(),
        payer_device: did(2),
        payee_device: did(3),
        arbiter_device: did(4),
        object,
        chain: chain(),
        nonce: ESCROW_NONCE,
        opens_at: OPENS_AT,
        deadline: DEADLINE,
    }
}

/// An [`AuthReport`] that marks every declared signer verified. The CLI is not
/// the signature verifier (that is HIDE's job); this stands in for "each
/// signer's hybrid signature was verified", as the engine's split requires.
fn auth_for(signers: &[SignerRef]) -> AuthReport {
    let mut report = AuthReport::new();
    for signer in signers {
        report.mark_verified(signer.identity, signer.device);
    }
    report
}

/// Append one trace line per accepted transaction, labelled by transition.
fn append_legs(trace: &mut Vec<String>, label: &str, ids: &[TxId]) {
    for (index, id) in ids.iter().enumerate() {
        trace.push(format!("{label}/{index}={id}"));
    }
}

/// The digest of a run: SHA-256 over the canonical CBOR encoding of its trace
/// lines (the `uvo-net` trace-digest construction).
fn trace_digest(trace: &[String]) -> Hash32 {
    uvo_crypto::sha256(&uvo_format::to_canonical(trace))
}

/// The stable name of an escrow error variant, for the refusal report.
fn error_name(error: &EscrowError) -> &'static str {
    match error {
        EscrowError::UnknownParty(_) => "UnknownParty",
        EscrowError::PartyDeviceNotTrusted { .. } => "PartyDeviceNotTrusted",
        EscrowError::PartiesNotDistinct => "PartiesNotDistinct",
        EscrowError::ObjectNotFound(_) => "ObjectNotFound",
        EscrowError::ObjectNotOwnedByPayer { .. } => "ObjectNotOwnedByPayer",
        EscrowError::ObjectDomainMismatch(_) => "ObjectDomainMismatch",
        EscrowError::ObjectUnavailable(_) => "ObjectUnavailable",
        EscrowError::EscrowHeld(_) => "EscrowHeld",
        EscrowError::ZeroAmount => "ZeroAmount",
        EscrowError::DeadlineNotFuture { .. } => "DeadlineNotFuture",
        EscrowError::EscrowClosed(_) => "EscrowClosed",
        EscrowError::NotArbiter(_) => "NotArbiter",
        EscrowError::EscrowExpired { .. } => "EscrowExpired",
        EscrowError::NotYetExpired { .. } => "NotYetExpired",
        EscrowError::PlanRefused { .. } => "PlanRefused",
    }
}

/// A refusal the protocol must produce. If the attempt was ACCEPTED instead,
/// the demonstration has failed and the command reports it as an error.
fn expected_refusal(
    attempt: Result<Plan, EscrowError>,
    case: RefusalCase,
) -> Result<EscrowError, String> {
    match attempt {
        Err(error) => Ok(error),
        Ok(plan) => Err(format!(
            "the protocol accepted the transition it must refuse for case `{}` \
             ({} transaction(s) planned)",
            case.name(),
            plan.transactions().len()
        )),
    }
}

/// Open the fixed escrow and apply the opening plan through the engine,
/// returning the escrow, the resulting state and the ids of the accepted
/// opening transactions.
fn open_and_apply(world: &World) -> Result<(Escrow, State, Vec<TxId>), String> {
    let opened = Escrow::open(&world.state, params(world.object))
        .map_err(|error| format!("the fixed escrow could not be opened: {error}"))?;
    let escrow = opened.escrow().clone();
    let (state, ids) = opened
        .apply(&world.state)
        .map_err(|error| format!("the opening plan was refused: {error}"))?;
    Ok((escrow, state, ids))
}

/// Run the fixed scenario with `resolution` and return the report to print.
fn simulate(resolution: Resolution) -> Result<String, String> {
    let world = world()?;
    let mut trace = vec![
        "uvo-escrow/v1".to_owned(),
        format!("resolve={}", resolution.name()),
    ];
    let (escrow, state, open_ids) = open_and_apply(&world)?;
    trace.push(format!("escrow_id={}", escrow.id()));
    trace.push(format!("identity={}", escrow.identity()));
    trace.push(format!("lock={}", escrow.lock()));
    trace.push(format!("mandate={}", escrow.mandate()));
    trace.push(format!("object={}", escrow.object()));
    append_legs(&mut trace, "open", &open_ids);

    let plan = match resolution {
        Resolution::Release => escrow.release(&state, arbiter(), resolution.at()),
        Resolution::Refund => escrow.refund(&state, arbiter(), resolution.at()),
        Resolution::Claim => escrow.claim(&state, resolution.at()),
        Resolution::Expire => escrow.expire(&state, resolution.at()),
    }
    .map_err(|error| format!("the {} plan was refused: {error}", resolution.name()))?;
    let (final_state, ids) = plan
        .apply(&state)
        .map_err(|error| format!("the {} plan was refused: {error}", resolution.name()))?;
    append_legs(&mut trace, resolution.name(), &ids);
    trace.push(format!("final_commitment={}", final_state.commitment()));

    let digest = trace_digest(&trace);
    let report = vec![
        format!("escrow-prototype: resolve={}", resolution.name()),
        format!("escrow_id = {}", escrow.id()),
        format!("identity = {}", escrow.identity()),
        format!("lock = {}", escrow.lock()),
        format!("mandate = {}", escrow.mandate()),
        format!("object = {}", escrow.object()),
        format!("final_commitment = {}", final_state.commitment()),
        format!("escrow_digest = {digest}"),
    ];
    Ok(report.join("\n") + "\n")
}

/// Attempt the forbidden transition `case` and return the report to print.
fn refuse(case: RefusalCase) -> Result<String, String> {
    let world = world()?;
    let mut trace = vec![
        "uvo-escrow/v1".to_owned(),
        format!("refuse={}", case.name()),
    ];

    let (refused, location) = if case == RefusalCase::UnknownObject {
        // No escrow is opened: the attempt to open over a missing object IS
        // the attempt under test.
        let object = unknown_object();
        let error = expected_refusal(Escrow::open(&world.state, params(object)), case)?;
        trace.push(format!("object={object}"));
        (error, format!("object = {object}"))
    } else {
        let (escrow, state, _open_ids) = open_and_apply(&world)?;
        trace.push(format!("escrow_id={}", escrow.id()));
        let error = refusal_from_open_escrow(case, &escrow, &state, &mut trace)?;
        (error, format!("escrow_id = {}", escrow.id()))
    };

    trace.push(format!("refused={}: {}", error_name(&refused), refused));
    let digest = trace_digest(&trace);
    let report = vec![
        format!("escrow-prototype: refuse={}", case.name()),
        location,
        format!("refused = {}: {}", error_name(&refused), refused),
        format!("escrow_digest = {digest}"),
    ];
    Ok(report.join("\n") + "\n")
}

/// The specific forbidden transition of `case`, attempted against an open
/// escrow. `UnknownObject` is handled before an escrow exists; it is refused
/// here as a caller error, never attempted.
fn refusal_from_open_escrow(
    case: RefusalCase,
    escrow: &Escrow,
    state: &State,
    trace: &mut Vec<String>,
) -> Result<EscrowError, String> {
    match case {
        RefusalCase::NotArbiter => {
            expected_refusal(escrow.release(state, payer(), BEFORE_DEADLINE), case)
        }
        RefusalCase::EarlyClaim => expected_refusal(escrow.claim(state, DEADLINE - 1), case),
        RefusalCase::AfterDeadline => {
            expected_refusal(escrow.release(state, arbiter(), DEADLINE), case)
        }
        RefusalCase::Closed => {
            // Resolve the escrow for real (the arbiter may release before the
            // deadline), then attempt a second transition on the closed
            // escrow.
            let release = escrow
                .release(state, arbiter(), BEFORE_DEADLINE)
                .map_err(|error| format!("the arbiter's release was refused: {error}"))?;
            let (closed, ids) = release
                .apply(state)
                .map_err(|error| format!("the release plan was refused: {error}"))?;
            append_legs(trace, "release", &ids);
            expected_refusal(escrow.release(&closed, arbiter(), BEFORE_DEADLINE), case)
        }
        RefusalCase::UnknownObject => {
            Err("the unknown-object case is decided before an escrow is opened".to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uvo_execution::RejectionCode;

    /// The digest the default (`release`) scenario must produce, and the full
    /// report it prints. Both were produced by a real run and are pinned here
    /// byte for byte.
    const FROZEN_RELEASE_REPORT: &str = concat!(
        "escrow-prototype: resolve=release\n",
        "escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b\n",
        "identity = 11de2acff0f67ec9b2bc402e0decedefaf7dd722614debe873199ece35329549\n",
        "lock = 196a591e69a8c33f7ec0ff457b7f91df11c05f10797c47e85b042f5e20749f1b\n",
        "mandate = cda9151314eee7953625c08da2d9220beaa890ddaca1e9267fa4b609b9be0c28\n",
        "object = 5a465dd65862bc796a6617bc77cf3a18dfe6afe92541e6f96b0b8a0a83e10294\n",
        "final_commitment = 937ee6ffb612422a5ec013ec27cf2e4cb3acd3be73d83ea179bbaa9b636f0f03\n",
        "escrow_digest = b4db2a488d14706e3368fb54c4caab9ed49295b85d60acdf1731bcfd2cde859e\n",
    );

    /// Every resolution, its frozen digest and its frozen final commitment.
    const FROZEN_RESOLUTIONS: [(&str, &str, &str); 4] = [
        (
            "release",
            "b4db2a488d14706e3368fb54c4caab9ed49295b85d60acdf1731bcfd2cde859e",
            "937ee6ffb612422a5ec013ec27cf2e4cb3acd3be73d83ea179bbaa9b636f0f03",
        ),
        (
            "refund",
            "aa4e9843ccbbc4e1117c7d9deafec81032b8308146cf7ddbb71b04ab33bdafe8",
            "19770d68b2175ee64187d6bbe6fa55158ffc9424e7531afc98dc18e24fc55ecf",
        ),
        (
            "claim",
            "d2b0c7795c684dfdb9336492e715fb3fb823fe748dee16eb776875d78b68c2ad",
            "7fec20107dad142994cce58fa19a622881294e7d1f6ba226078e437492b4639b",
        ),
        (
            "expire",
            "049c67f893ffe20b64e378498b43cdb5f8718c4840c50fa495dcc41ae6a18fea",
            "e91c5b770bd0b376fc6bb70c17f8aaafefc3b0d458095647b3df3080d67daf98",
        ),
    ];

    /// The frozen refusal report of the default case (`not-arbiter`).
    const FROZEN_NOT_ARBITER_REPORT: &str = concat!(
        "escrow-prototype: refuse=not-arbiter\n",
        "escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b\n",
        "refused = NotArbiter: 0202020202020202020202020202020202020202020202020202020202020202 is not the arbiter of this escrow\n",
        "escrow_digest = df88a6c4129a1b49dc7f427bc90fd2d87208374afd348fb4320e1643075cad7b\n",
    );

    /// Every refusal case: its frozen digest and the frozen second line of the
    /// report (the escrow id, or the missing object).
    const FROZEN_REFUSALS: [(&str, &str, &str); 5] = [
        (
            "not-arbiter",
            "df88a6c4129a1b49dc7f427bc90fd2d87208374afd348fb4320e1643075cad7b",
            "escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b",
        ),
        (
            "early-claim",
            "31dff4eab6f555ef9d5c6c609ade78c7252a1c4ca2f0ccfaaf2ccce34eb62f74",
            "escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b",
        ),
        (
            "after-deadline",
            "507cb0a8683df57f0b977a594f86c1034e893541f91b7f85d5b26d958bfae7e3",
            "escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b",
        ),
        (
            "closed",
            "51fd70f36e7cb19fe06758b59e4c2887e1264a2f84d3318b88c96376da46b17a",
            "escrow_id = 79eb08da9f9e305d74f1b3b84c35347736444bdbbc0d9a66ee94e9eab66fe39b",
        ),
        (
            "unknown-object",
            "f5311fdfa48bdd13042b7b6b1ecbe11f12a4d43c03b533218e12e14cd655d2c2",
            "object = eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        ),
    ];

    fn run(what: Option<EscrowCommand>) -> String {
        run_escrow(&EscrowArgs { what }).expect("the fixed command runs")
    }

    fn digest_of(report: &str) -> &str {
        report
            .lines()
            .find_map(|line| line.strip_prefix("escrow_digest = "))
            .expect("the report carries a digest")
    }

    fn simulate_args(resolve: &str) -> Option<EscrowCommand> {
        Some(EscrowCommand::Simulate {
            resolve: resolve.to_owned(),
        })
    }

    fn refuse_args(case: &str) -> Option<EscrowCommand> {
        Some(EscrowCommand::Refuse {
            case: case.to_owned(),
        })
    }

    /// The default scenario's FULL report is frozen byte for byte, whichever
    /// spelling of the invocation produces it, and a second run is identical.
    #[test]
    fn the_frozen_release_report_is_byte_exact() {
        assert_eq!(run(None), FROZEN_RELEASE_REPORT);
        assert_eq!(run(simulate_args("release")), FROZEN_RELEASE_REPORT);
    }

    /// Every resolution's digest and final commitment are frozen.
    #[test]
    fn every_resolution_digest_is_frozen() {
        for (name, digest, commitment) in FROZEN_RESOLUTIONS {
            let report = run(simulate_args(name));
            assert_eq!(digest_of(&report), digest, "resolution `{name}`");
            assert!(
                report.contains(&format!("final_commitment = {commitment}\n")),
                "resolution `{name}`: {report}"
            );
        }
    }

    /// The default refusal's FULL report is frozen byte for byte.
    #[test]
    fn the_frozen_not_arbiter_report_is_byte_exact() {
        assert_eq!(run(refuse_args("not-arbiter")), FROZEN_NOT_ARBITER_REPORT);
    }

    /// Every refusal case's digest and escrow/object line are frozen.
    #[test]
    fn every_refusal_digest_is_frozen() {
        for (case, digest, location) in FROZEN_REFUSALS {
            let report = run(refuse_args(case));
            assert_eq!(digest_of(&report), digest, "case `{case}`");
            assert_eq!(report.lines().nth(1), Some(location), "case `{case}`");
        }
    }

    /// Every `EscrowError` variant keeps its stable name.
    #[test]
    fn every_error_variant_has_its_stable_name() {
        use uvo_escrow::EscrowId;
        let cases = [
            (EscrowError::UnknownParty(eid(1)), "UnknownParty"),
            (
                EscrowError::PartyDeviceNotTrusted {
                    identity: eid(2),
                    device: did(2),
                },
                "PartyDeviceNotTrusted",
            ),
            (EscrowError::PartiesNotDistinct, "PartiesNotDistinct"),
            (
                EscrowError::ObjectNotFound(unknown_object()),
                "ObjectNotFound",
            ),
            (
                EscrowError::ObjectNotOwnedByPayer {
                    object: unknown_object(),
                    owner: eid(3),
                },
                "ObjectNotOwnedByPayer",
            ),
            (
                EscrowError::ObjectDomainMismatch(unknown_object()),
                "ObjectDomainMismatch",
            ),
            (
                EscrowError::ObjectUnavailable(unknown_object()),
                "ObjectUnavailable",
            ),
            (EscrowError::EscrowHeld(unknown_object()), "EscrowHeld"),
            (EscrowError::ZeroAmount, "ZeroAmount"),
            (
                EscrowError::DeadlineNotFuture {
                    deadline: 1,
                    opens_at: 2,
                },
                "DeadlineNotFuture",
            ),
            (
                EscrowError::EscrowClosed(EscrowId::from_hash(Hash32::ZERO)),
                "EscrowClosed",
            ),
            (EscrowError::NotArbiter(eid(4)), "NotArbiter"),
            (
                EscrowError::EscrowExpired { deadline: 3, at: 4 },
                "EscrowExpired",
            ),
            (
                EscrowError::NotYetExpired { deadline: 5, at: 6 },
                "NotYetExpired",
            ),
            (
                EscrowError::PlanRefused {
                    code: RejectionCode::Replay,
                    detail: "detail".to_owned(),
                },
                "PlanRefused",
            ),
        ];
        for (error, name) in cases {
            assert_eq!(error_name(&error), name, "{error:?}");
        }
    }

    /// The branches the fixed world never reaches are still typed errors, and
    /// a forbidden transition that was ACCEPTED is reported as a failure.
    #[test]
    fn the_defensive_branches_are_typed_errors() {
        // An escrow cannot open against a world that does not hold the object.
        let broken = World {
            state: State::new(domain()),
            object: unknown_object(),
        };
        let error = open_and_apply(&broken).unwrap_err();
        assert!(
            error.contains("the fixed escrow could not be opened"),
            "{error}"
        );

        // An accepted attempt where a refusal is required reports the failure
        // instead of passing.
        let world = world().expect("the fixed world builds");
        let (escrow, state, _ids) = open_and_apply(&world).expect("the fixed escrow opens");
        let accepted = escrow
            .release(&state, arbiter(), BEFORE_DEADLINE)
            .expect("the arbiter may release before the deadline");
        let error = expected_refusal(Ok(accepted), RefusalCase::NotArbiter).unwrap_err();
        assert!(
            error.contains("accepted the transition it must refuse"),
            "{error}"
        );
        assert!(error.contains("case `not-arbiter`"), "{error}");
        assert!(error.contains("2 transaction(s) planned"), "{error}");

        // The unknown-object case is never routed through an open escrow.
        let error =
            refusal_from_open_escrow(RefusalCase::UnknownObject, &escrow, &state, &mut Vec::new())
                .unwrap_err();
        assert!(error.contains("before an escrow is opened"), "{error}");
    }

    /// The bare command is the default resolution, byte for byte.
    #[test]
    fn the_bare_command_equals_the_default_resolution() {
        assert_eq!(
            run(None),
            run(Some(EscrowCommand::Simulate {
                resolve: "release".to_owned()
            }))
        );
    }

    /// Each resolution is deterministic and produces its own digest: a shared
    /// digest across two resolutions would mean the trace does not pin the run.
    #[test]
    fn every_resolution_is_deterministic_and_distinct() {
        let mut digests = Vec::new();
        for name in ["release", "refund", "claim", "expire"] {
            let first = run(Some(EscrowCommand::Simulate {
                resolve: name.to_owned(),
            }));
            let second = run(Some(EscrowCommand::Simulate {
                resolve: name.to_owned(),
            }));
            assert_eq!(first, second, "resolution `{name}` is not deterministic");
            digests.push(digest_of(&first).to_owned());
        }
        for (index, digest) in digests.iter().enumerate() {
            for other in digests.iter().skip(index + 1) {
                assert_ne!(digest, other, "two resolutions share a digest");
            }
        }
    }

    /// Every refusal case is refused, with the named variant.
    #[test]
    fn every_refusal_case_is_refused_with_its_expected_error() {
        let expected = [
            ("not-arbiter", "NotArbiter"),
            ("early-claim", "NotYetExpired"),
            ("after-deadline", "EscrowExpired"),
            ("closed", "EscrowClosed"),
            ("unknown-object", "ObjectNotFound"),
        ];
        for (case, name) in expected {
            let report = run(Some(EscrowCommand::Refuse {
                case: case.to_owned(),
            }));
            assert!(
                report.contains(&format!("refused = {name}:")),
                "case `{case}` was not refused as {name}: {report}"
            );
        }
    }

    /// An unknown resolution or refusal case is a typed error, never a run.
    #[test]
    fn an_unknown_resolution_or_case_is_refused() {
        let error = run_escrow(&EscrowArgs {
            what: Some(EscrowCommand::Simulate {
                resolve: "nope".to_owned(),
            }),
        })
        .unwrap_err();
        assert!(error.contains("unknown resolution"), "{error}");

        let error = run_escrow(&EscrowArgs {
            what: Some(EscrowCommand::Refuse {
                case: "nope".to_owned(),
            }),
        })
        .unwrap_err();
        assert!(error.contains("unknown refusal case"), "{error}");
    }
}
