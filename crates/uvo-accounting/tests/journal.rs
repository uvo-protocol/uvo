//! UVO-0018b — the accounting profile, exercised through the engine.
//!
//! Every test drives a real transaction through `uvo_execution::apply` and then
//! reads the resulting state pair with the profile. Nothing here reimplements a
//! transition: the profile is a *reading*, and these tests are what make that
//! reading falsifiable (R6, INV-19).

use uvo_accounting::{
    assert_balanced, balance_sheet, class_net, post, Account, AccountKind, AccountingError,
    BalanceSheet, JournalEntry,
};
use uvo_execution::{apply, AuthReport, RejectionCode};
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, Hash32, ObjectId, Quantity, TxId,
};
use uvo_value::{derive_object_id, AssetClass, ObjectState, ValueObject};

const DOMAIN_BYTE: u8 = 9;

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
/// The issued class `TEST`, issuer `eid(1)` — the frozen Genesis setup.
fn asset() -> AssetClassId {
    AssetClass::new("TEST", 0, Some(eid(1)), domain()).id
}

/// A test world: a state with a few identities and one issued asset class.
struct Ctx {
    state: State,
    nonce: u64,
}

impl Ctx {
    fn new() -> Ctx {
        let mut state = State::new(domain());
        for n in 1..=6u8 {
            state.identities.insert(
                eid(n),
                IdentitySnapshot {
                    root: Hash32::from_bytes([n; 32]),
                    devices: vec![did(n)],
                    epoch: 0,
                },
            );
        }
        state.register_asset(AssetClass::new("TEST", 0, Some(eid(1)), domain()));
        Ctx { state, nonce: 100 }
    }

    fn signers(pairs: &[(u8, u8)]) -> Vec<SignerRef> {
        pairs
            .iter()
            .map(|(identity, device)| SignerRef {
                identity: eid(*identity),
                device: did(*device),
            })
            .collect()
    }

    /// Apply one body and project the accepted state pair through [`post`].
    fn post_at(
        &mut self,
        body: TxBody,
        pairs: &[(u8, u8)],
        timestamp: u64,
    ) -> Result<(TxId, Vec<JournalEntry>), RejectionCode> {
        self.nonce += 1;
        let signers = Self::signers(pairs);
        let tx = Transaction {
            domain: domain(),
            chain: chain(),
            timestamp,
            nonce: self.nonce,
            body,
            signers: signers.clone(),
        };
        let mut auth = AuthReport::new();
        for signer in &signers {
            auth.mark_verified(signer.identity, signer.device);
        }
        let before = self.state.clone();
        match apply(&self.state, &tx, &auth) {
            Ok(after) => {
                let entries = post(&before, &after, &tx)
                    .expect("a valid state pair must not overflow the profile");
                self.state = after;
                Ok((tx.id(), entries))
            }
            Err(rejection) => Err(rejection.code),
        }
    }

    fn post(
        &mut self,
        body: TxBody,
        pairs: &[(u8, u8)],
    ) -> Result<(TxId, Vec<JournalEntry>), RejectionCode> {
        let at = self.nonce + 1;
        self.post_at(body, pairs, at)
    }

    /// Issue `amount` to `to` and return the created object's id.
    fn issue(&mut self, to: u8, amount: u128) -> ObjectId {
        let id = self
            .post(
                TxBody::Issue {
                    asset: asset(),
                    to: eid(to),
                    amount: Quantity::new(amount),
                },
                &[(1, 1)],
            )
            .expect("the issuer may issue")
            .0;
        derive_object_id(asset(), Quantity::new(amount), eid(to), id, 0)
    }

    fn transfer(
        &mut self,
        inputs: Vec<ObjectId>,
        outputs: Vec<(u8, u128)>,
        by: (u8, u8),
    ) -> Result<(TxId, Vec<JournalEntry>), RejectionCode> {
        self.post(
            TxBody::Transfer {
                inputs,
                outputs: outputs
                    .into_iter()
                    .map(|(to, amount)| Output {
                        to: eid(to),
                        amount: Quantity::new(amount),
                    })
                    .collect(),
                memo: None,
            },
            &[by],
        )
    }
}

/// The signed delta posted to one identity's account of a given kind, if any.
fn delta_of(entries: &[JournalEntry], identity: u8, kind: AccountKind) -> Option<i128> {
    entries
        .iter()
        .find(|entry| entry.account.identity == eid(identity) && entry.account.kind == kind)
        .map(|entry| entry.delta)
}

fn dummy_tx() -> Transaction {
    Transaction {
        domain: domain(),
        chain: chain(),
        timestamp: 0,
        nonce: 0,
        body: TxBody::Issue {
            asset: asset(),
            to: eid(2),
            amount: Quantity::new(1),
        },
        signers: Vec::new(),
    }
}

// The worked example of `spec/economy/accounting.md` §5, byte for byte.
#[test]
fn golden_two_entry_example() {
    let mut ctx = Ctx::new();

    // Step 1 — Issue 1000 TEST to Alice: two entries, holder +, issuer −.
    let (tx1, e1) = ctx
        .post(
            TxBody::Issue {
                asset: asset(),
                to: eid(2),
                amount: Quantity::new(1000),
            },
            &[(1, 1)],
        )
        .unwrap();
    assert_eq!(e1.len(), 2);
    assert_eq!(delta_of(&e1, 2, AccountKind::Asset), Some(1000));
    assert_eq!(delta_of(&e1, 1, AccountKind::Liability), Some(-1000));
    let alice1000 = derive_object_id(asset(), Quantity::new(1000), eid(2), tx1, 0);

    // Step 2 — Transfer Alice → Bob, 300: two asset entries, no liability.
    let (tx2, e2) = ctx
        .transfer(vec![alice1000], vec![(3, 300), (2, 700)], (2, 2))
        .unwrap();
    assert_eq!(e2.len(), 2);
    assert_eq!(delta_of(&e2, 3, AccountKind::Asset), Some(300));
    assert_eq!(delta_of(&e2, 2, AccountKind::Asset), Some(-300));
    assert_eq!(delta_of(&e2, 1, AccountKind::Liability), None);
    let alice700 = derive_object_id(asset(), Quantity::new(700), eid(2), tx2, 1);

    // Step 3 — Transfer Alice → Provider, 40.
    let (_, e3) = ctx
        .transfer(vec![alice700], vec![(4, 40), (2, 660)], (2, 2))
        .unwrap();
    assert_eq!(e3.len(), 2);
    assert_eq!(delta_of(&e3, 4, AccountKind::Asset), Some(40));
    assert_eq!(delta_of(&e3, 2, AccountKind::Asset), Some(-40));

    // Six postings overall; every class nets to zero.
    let all: Vec<JournalEntry> = e1.into_iter().chain(e2).chain(e3).collect();
    assert_eq!(all.len(), 6);
    assert_eq!(class_net(&all, asset()), Ok(0));
    assert_eq!(assert_balanced(&all, asset()), Ok(()));

    // 660 + 300 + 40 = 1000 = the issuer's liability; equity is zero.
    assert_eq!(
        balance_sheet(&ctx.state, asset()).unwrap(),
        BalanceSheet {
            class: asset(),
            assets: 1000,
            liabilities: 1000,
            equity: 0,
        }
    );
}

// R3 — a transfer is pure movement: asset entries only, supply unchanged.
#[test]
fn transfer_is_pure_movement() {
    let mut ctx = Ctx::new();
    let alice = ctx.issue(2, 1000);
    let supply = ctx.state.total_supply(asset());
    let (_, entries) = ctx.transfer(vec![alice], vec![(3, 1000)], (2, 2)).unwrap();

    assert!(!entries.is_empty());
    assert!(
        entries.iter().all(|e| e.account.kind == AccountKind::Asset),
        "a transfer must post asset entries only"
    );
    assert_eq!(class_net(&entries, asset()), Ok(0));
    assert_eq!(ctx.state.total_supply(asset()), supply);
}

// R4 — an issue posts both sides: +amount asset and −amount liability.
// Mutation-check: remove the liability push in `post` and this test fails.
#[test]
fn issue_posts_a_counterparty() {
    let mut ctx = Ctx::new();
    let (_, entries) = ctx
        .post(
            TxBody::Issue {
                asset: asset(),
                to: eid(2),
                amount: Quantity::new(777),
            },
            &[(1, 1)],
        )
        .unwrap();

    assert_eq!(entries.len(), 2);
    assert_eq!(delta_of(&entries, 2, AccountKind::Asset), Some(777));
    assert_eq!(delta_of(&entries, 1, AccountKind::Liability), Some(-777));
    assert_eq!(class_net(&entries, asset()), Ok(0));
}

// R5 — a burn is symmetric destruction: −amount asset, +amount liability.
#[test]
fn burn_is_symmetric_destruction() {
    let mut ctx = Ctx::new();
    let alice = ctx.issue(2, 1000);
    let (_, entries) = ctx
        .post(
            TxBody::Burn {
                objects: vec![alice],
            },
            &[(1, 1)],
        )
        .unwrap();

    assert_eq!(entries.len(), 2);
    assert_eq!(delta_of(&entries, 2, AccountKind::Asset), Some(-1000));
    assert_eq!(delta_of(&entries, 1, AccountKind::Liability), Some(1000));
    assert_eq!(class_net(&entries, asset()), Ok(0));
    assert_eq!(ctx.state.total_supply(asset()), Quantity::ZERO);
}

// R9 — an issuerless class has no liability account and no supply.
#[test]
fn issuerless_class_has_no_liability() {
    let mut ctx = Ctx::new();
    let raw = AssetClass::new("RAW", 0, None, domain());
    let raw_id = raw.id;
    ctx.state.register_asset(raw);

    let before = ctx.state.clone();
    // A class with no issuer cannot be issued against.
    assert_eq!(
        ctx.post(
            TxBody::Issue {
                asset: raw_id,
                to: eid(2),
                amount: Quantity::new(5),
            },
            &[(1, 1)],
        ),
        Err(RejectionCode::UnauthorizedIssuance)
    );

    // Reading the (unchanged) pair yields nothing for the issuerless class.
    let entries = post(&before, &ctx.state, &dummy_tx()).unwrap();
    assert!(entries.iter().all(|e| e.account.class != raw_id));
    assert_eq!(balance_sheet(&ctx.state, raw_id).unwrap().liabilities, 0);
}

// R1 — entries are never summed across classes; each class balances alone.
#[test]
fn per_class_scope_is_respected() {
    let mut ctx = Ctx::new();
    let alt = AssetClass::new("ALT", 0, Some(eid(1)), domain());
    let alt_id = alt.id;
    ctx.state.register_asset(alt);

    let (_, alt_entries) = ctx
        .post(
            TxBody::Issue {
                asset: alt_id,
                to: eid(2),
                amount: Quantity::new(500),
            },
            &[(1, 1)],
        )
        .unwrap();
    assert!(alt_entries.iter().all(|e| e.account.class == alt_id));
    assert_eq!(class_net(&alt_entries, alt_id), Ok(0));
    assert_eq!(class_net(&alt_entries, asset()), Ok(0));
    assert_eq!(assert_balanced(&alt_entries, alt_id), Ok(()));

    // A later TEST issue must not disturb ALT's books.
    let (_, test_entries) = ctx
        .post(
            TxBody::Issue {
                asset: asset(),
                to: eid(3),
                amount: Quantity::new(200),
            },
            &[(1, 1)],
        )
        .unwrap();
    assert!(test_entries.iter().all(|e| e.account.class == asset()));
    assert_eq!(class_net(&test_entries, asset()), Ok(0));
    assert_eq!(class_net(&test_entries, alt_id), Ok(0));
}

// A supply that leaves the `i128` range is refused, never wrapped.
#[test]
fn overflow_is_refused() {
    let mut before = State::new(domain());
    before.register_asset(AssetClass::new("TEST", 0, Some(eid(1)), domain()));
    before.identities.insert(
        eid(2),
        IdentitySnapshot {
            root: Hash32::from_bytes([2u8; 32]),
            devices: vec![did(2)],
            epoch: 0,
        },
    );

    let mut after = before.clone();
    let id = ObjectId::from_bytes([42u8; 32]);
    after.objects.insert(
        id,
        ValueObject {
            id,
            asset: asset(),
            amount: Quantity::new(u128::MAX),
            owner: eid(2),
            domain: domain(),
            lock: None,
            state: ObjectState::Unspent,
            created_by: TxId::from_bytes([7u8; 32]),
            index: 0,
        },
    );

    assert_eq!(
        post(&before, &after, &dummy_tx()),
        Err(AccountingError::DeltaOverflow)
    );
}

// The INV-19 negative mirror: a hand-built unbalanced set fails the check, so
// the check is not tautological.
#[test]
fn unbalanced_is_rejected() {
    let unbalanced = [
        JournalEntry {
            account: Account {
                identity: eid(2),
                class: asset(),
                kind: AccountKind::Asset,
            },
            delta: 100,
        },
        JournalEntry {
            account: Account {
                identity: eid(1),
                class: asset(),
                kind: AccountKind::Liability,
            },
            delta: -99,
        },
    ];
    assert_eq!(class_net(&unbalanced, asset()), Ok(1));
    assert_eq!(
        assert_balanced(&unbalanced, asset()),
        Err(AccountingError::Unbalanced {
            class: asset(),
            net: 1,
        })
    );

    // The balanced twin passes, proving the assertion discriminates.
    let balanced = [
        unbalanced[0],
        JournalEntry {
            account: Account {
                identity: eid(1),
                class: asset(),
                kind: AccountKind::Liability,
            },
            delta: -100,
        },
    ];
    assert_eq!(assert_balanced(&balanced, asset()), Ok(()));
}

// The accumulators are pinned exactly: `class_net` sums every entry of the class
// (30 + 12 − 5 = 37), so a `checked_sub`/skip mutant is caught by value.
#[test]
fn class_net_accumulates_every_entry_exactly() {
    let mk = |identity: u8, kind: AccountKind, delta: i128| JournalEntry {
        account: Account {
            identity: eid(identity),
            class: asset(),
            kind,
        },
        delta,
    };
    let entries = [
        mk(2, AccountKind::Asset, 30),
        mk(3, AccountKind::Asset, 12),
        mk(1, AccountKind::Liability, -5),
    ];
    assert_eq!(class_net(&entries, asset()), Ok(37));
    assert_eq!(
        assert_balanced(&entries, asset()),
        Err(AccountingError::Unbalanced {
            class: asset(),
            net: 37,
        })
    );
}

// `balance_sheet` accumulates every holder's position and derives equity as the
// exact residual: three holders, assets 400 + 250 + 350 = 1000 = liabilities.
#[test]
fn balance_sheet_accumulates_every_holder_exactly() {
    let mut ctx = Ctx::new();
    ctx.issue(2, 400);
    ctx.issue(3, 250);
    ctx.issue(5, 350);
    assert_eq!(
        balance_sheet(&ctx.state, asset()).unwrap(),
        BalanceSheet {
            class: asset(),
            assets: 1000,
            liabilities: 1000,
            equity: 0,
        }
    );
}
