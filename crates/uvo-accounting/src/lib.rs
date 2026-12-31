#![forbid(unsafe_code)]
//! UVO-0018b — the accounting profile: the double-entry reading of a UVO state.
//!
//! UVO is monetary-neutral and owns no ledger of its own. This crate changes no
//! engine, no wire format and no identifier: it is a *reading* of a state pair
//! produced by [`uvo_execution::apply`]. The engine already refuses any
//! transaction that does not conserve quantity per asset class (INV-01); this
//! profile exhibits that fact in accounting terms, where per-class conservation
//! becomes the double-entry rule `Σ deltas = 0` (INV-19).
//!
//! * [`post`] projects one applied transaction into [`JournalEntry`] postings.
//! * [`balance_sheet`] reads a whole state as `Assets = Liabilities + Equity`.
//! * [`assert_balanced`] is the hard check: the entries of one class sum to `0`.
//!
//! Everything is scoped to one asset class at a time (R1, INV-14); nothing is
//! ever summed across classes. All arithmetic is exact `i128`; a value that
//! leaves the `i128` range is refused, never wrapped (UVO-0005b §2).

use std::collections::BTreeSet;
use uvo_state::State;
use uvo_transaction::Transaction;
use uvo_types::{AssetClassId, EntityId};

/// The kind of account a posting touches.
///
/// Following the debit/credit convention (R2): an [`AccountKind::Asset`]
/// position carries a positive (debit) delta, an [`AccountKind::Liability`]
/// carries a negative (credit) delta, and [`AccountKind::Equity`] is the
/// derived residual `Assets − Liabilities`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AccountKind {
    /// A holding account: the identity's position in a class (debit).
    Asset,
    /// An issued account: the issuer's outstanding liability (credit).
    Liability,
    /// The residual `Assets − Liabilities`, derived and never posted.
    Equity,
}

/// A named, per-class place where a signed quantity is recorded (R1).
///
/// An account is always scoped to exactly one identity and one asset class; no
/// account spans two classes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Account {
    /// The identity the account belongs to.
    pub identity: EntityId,
    /// The asset class the account is scoped to.
    pub class: AssetClassId,
    /// Whether this is a position, a liability or the derived equity.
    pub kind: AccountKind,
}

/// One posting: the signed change to a single account under one applied
/// transaction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct JournalEntry {
    /// The account that moved.
    pub account: Account,
    /// The signed change (positive = debit, negative = credit).
    pub delta: i128,
}

/// The balance-sheet reading of a whole state for one asset class (R2/R9).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BalanceSheet {
    /// The class this sheet describes.
    pub class: AssetClassId,
    /// The sum of every holder's position (the debit side).
    pub assets: i128,
    /// The issuer's outstanding issue, a credit shown positive.
    pub liabilities: i128,
    /// `assets − liabilities`; always `0` under the engine.
    pub equity: i128,
}

/// A refusal of the profile.
///
/// Overflow is refused, never wrapped; an unbalanced entry set is a conservation
/// defect, never a tolerated state (R6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountingError {
    /// A signed delta or sum left the `i128` range.
    DeltaOverflow,
    /// The entries of a class did not sum to zero (R6, INV-19).
    Unbalanced {
        /// The class whose entries did not balance.
        class: AssetClassId,
        /// The non-zero net the entries summed to.
        net: i128,
    },
}

/// Post one applied transaction into journal entries, per class (R3/R4/R5).
///
/// The projection is derived **purely from the state pair** `before → after`:
/// the effect, not the instruction label, decides the posting. That is a
/// deliberate consequence of R7 — the profile never decides acceptance, so it
/// must not trust a body either. For each class present in either state:
///
/// 1. every identity whose position moved gets an [`AccountKind::Asset`] entry
///    carrying its signed delta;
/// 2. when the class declares an issuer (R9), the change in outstanding supply
///    is posted to that issuer's [`AccountKind::Liability`] account with the
///    opposite sign — so an `Issue` posts `+amount` to the holder and `−amount`
///    to the issuer (R4), and a `Burn`/`Consume`/`Redeem` posts `−amount` and
///    `+amount` symmetrically (R5);
/// 3. equity is never posted — it is derived by [`balance_sheet`].
///
/// The transaction is taken as already accepted; whether it *should* have been
/// is the engine's decision (INV-01…INV-20), made before this is called.
pub fn post(
    before: &State,
    after: &State,
    _tx: &Transaction,
) -> Result<Vec<JournalEntry>, AccountingError> {
    let mut entries = Vec::new();

    let mut classes: BTreeSet<AssetClassId> = before.assets.keys().copied().collect();
    classes.extend(after.assets.keys().copied());

    for class in classes {
        let mut owners: BTreeSet<EntityId> = before.identities.keys().copied().collect();
        owners.extend(after.identities.keys().copied());
        for owner in owners {
            let d = uvo_execution::delta(before, after, owner, class);
            if d != 0 {
                entries.push(JournalEntry {
                    account: Account {
                        identity: owner,
                        class,
                        kind: AccountKind::Asset,
                    },
                    delta: d,
                });
            }
        }

        if let Some(issuer) = after.assets.get(&class).and_then(|class| class.issuer) {
            let before_supply = i128::try_from(before.total_supply(class).value())
                .map_err(|_| AccountingError::DeltaOverflow)?;
            let after_supply = i128::try_from(after.total_supply(class).value())
                .map_err(|_| AccountingError::DeltaOverflow)?;
            let supply_change = after_supply
                .checked_sub(before_supply)
                .ok_or(AccountingError::DeltaOverflow)?;
            if supply_change != 0 {
                entries.push(JournalEntry {
                    account: Account {
                        identity: issuer,
                        class,
                        kind: AccountKind::Liability,
                    },
                    delta: supply_change
                        .checked_neg()
                        .ok_or(AccountingError::DeltaOverflow)?,
                });
            }
        }
    }

    Ok(entries)
}

/// The balance-sheet reading of a whole state for one class (R2/R9).
///
/// `assets` is the sum of every registered identity's position in the class,
/// `liabilities` is the class's outstanding supply (the issuer's issue, a credit
/// shown positive), and `equity` is the residual `assets − liabilities` — which
/// the engine keeps at `0` (INV-01).
pub fn balance_sheet(state: &State, class: AssetClassId) -> Result<BalanceSheet, AccountingError> {
    let mut assets: i128 = 0;
    for owner in state.identities.keys() {
        let position = i128::try_from(state.balance_of(*owner, class).value())
            .map_err(|_| AccountingError::DeltaOverflow)?;
        assets = assets
            .checked_add(position)
            .ok_or(AccountingError::DeltaOverflow)?;
    }
    let liabilities = i128::try_from(state.total_supply(class).value())
        .map_err(|_| AccountingError::DeltaOverflow)?;
    let equity = assets
        .checked_sub(liabilities)
        .ok_or(AccountingError::DeltaOverflow)?;
    Ok(BalanceSheet {
        class,
        assets,
        liabilities,
        equity,
    })
}

/// The per-class signed-delta sum, the value [`assert_balanced`] must find `0`.
pub fn class_net(entries: &[JournalEntry], class: AssetClassId) -> Result<i128, AccountingError> {
    let mut net: i128 = 0;
    for entry in entries {
        if entry.account.class == class {
            net = net
                .checked_add(entry.delta)
                .ok_or(AccountingError::DeltaOverflow)?;
        }
    }
    Ok(net)
}

/// The hard check: the entries of one class sum to exactly `0` (R6, INV-19).
pub fn assert_balanced(
    entries: &[JournalEntry],
    class: AssetClassId,
) -> Result<(), AccountingError> {
    match class_net(entries, class)? {
        0 => Ok(()),
        net => Err(AccountingError::Unbalanced { class, net }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uvo_types::DomainId;

    fn domain() -> DomainId {
        DomainId::from_bytes([9u8; 32])
    }

    fn eid(n: u8) -> EntityId {
        EntityId::from_bytes([n; 32])
    }

    fn class() -> AssetClassId {
        AssetClassId::from_bytes([7u8; 32])
    }

    fn entry(identity: u8, kind: AccountKind, delta: i128) -> JournalEntry {
        JournalEntry {
            account: Account {
                identity: eid(identity),
                class: class(),
                kind,
            },
            delta,
        }
    }

    #[test]
    fn class_net_of_no_entries_is_zero() {
        assert_eq!(class_net(&[], class()), Ok(0));
        assert_eq!(assert_balanced(&[], class()), Ok(()));
    }

    #[test]
    fn assert_balanced_rejects_a_nonzero_net() {
        let entries = [
            entry(2, AccountKind::Asset, 100),
            entry(1, AccountKind::Liability, -99),
        ];
        assert_eq!(class_net(&entries, class()), Ok(1));
        assert_eq!(
            assert_balanced(&entries, class()),
            Err(AccountingError::Unbalanced {
                class: class(),
                net: 1
            })
        );
    }

    #[test]
    fn empty_state_has_an_empty_balance_sheet() {
        let state = State::new(domain());
        assert_eq!(
            balance_sheet(&state, class()),
            Ok(BalanceSheet {
                class: class(),
                assets: 0,
                liabilities: 0,
                equity: 0
            })
        );
    }

    #[test]
    fn class_net_ignores_other_classes() {
        let mine = entry(2, AccountKind::Asset, 5);
        let mut other = entry(3, AccountKind::Asset, 999);
        other.account.class = AssetClassId::from_bytes([8u8; 32]);
        assert_eq!(class_net(&[mine, other], class()), Ok(5));
    }
}
