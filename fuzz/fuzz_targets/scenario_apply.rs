#![no_main]
//! The state-transition function `F(S, T) = S'` is deterministic and reads no
//! clock, no I/O and no floating point. This target drives it end to end from a
//! few fuzz bytes: it derives a domain, three identities, a device each and a
//! positive amount, registers one issued asset class, then runs an `Issue`
//! followed by a `Transfer` against a fresh `State`.
//!
//! No signatures are produced. Signature validity is HIDE's job and the engine
//! never sees a signature — it consumes only the [`AuthReport`], which records
//! which signer devices were cryptographically verified. Here every signer is
//! marked verified directly, which is exactly the interface an independent
//! implementation uses to reproduce acceptance without reimplementing
//! post-quantum crypto.
//!
//! The properties: `apply` never panics, and when a transfer is accepted,
//! conservation holds — a transfer moves value between owners and can neither
//! create nor destroy it (INV-01).

use libfuzzer_sys::fuzz_target;
use uvo_execution::{apply, AuthReport};
use uvo_state::{IdentitySnapshot, State};
use uvo_transaction::{Output, SignerRef, Transaction, TxBody};
use uvo_types::{ChainId, DeviceId, DomainId, EntityId, Hash32, Quantity};
use uvo_value::{derive_object_id, AssetClass};

use uvo_fuzz::{amount_from, id_bytes};

fuzz_target!(|data: &[u8]| {
    let domain = DomainId::from_bytes(id_bytes(1, data));
    let chain = ChainId::from_bytes(id_bytes(2, data));
    let issuer = EntityId::from_bytes(id_bytes(3, data));
    let issuer_device = DeviceId::from_bytes(id_bytes(4, data));
    let holder = EntityId::from_bytes(id_bytes(5, data));
    let holder_device = DeviceId::from_bytes(id_bytes(6, data));
    let recipient = EntityId::from_bytes(id_bytes(7, data));
    let recipient_device = DeviceId::from_bytes(id_bytes(8, data));
    let amount = amount_from(data);

    // A fresh domain with one issued asset class and three registered
    // identities. `Issue` requires the recipient to be known and the issuer to
    // be authorised; `Transfer` requires the holder (the input's owner) and the
    // recipient to be known. All three identities are therefore pre-registered
    // with a trusted device.
    let asset = AssetClass::new("FUZZ", 0, Some(issuer), domain);
    let mut state = State::new(domain);
    state.register_asset(asset.clone());
    let snapshot = |device: DeviceId| IdentitySnapshot {
        root: Hash32::ZERO,
        devices: vec![device],
        epoch: 0,
    };
    state.identities.insert(issuer, snapshot(issuer_device));
    state.identities.insert(holder, snapshot(holder_device));
    state.identities.insert(recipient, snapshot(recipient_device));

    // Issue `amount` of the asset to the holder, signed by the issuer. Issuing
    // to the holder (not the issuer) gives the following transfer a distinct
    // owner to pay from.
    let issue = Transaction {
        domain,
        chain,
        timestamp: 0,
        nonce: 0,
        body: TxBody::Issue {
            asset: asset.id,
            to: holder,
            amount,
        },
        signers: vec![SignerRef {
            identity: issuer,
            device: issuer_device,
        }],
    };
    let mut issue_auth = AuthReport::new();
    issue_auth.mark_verified(issuer, issuer_device);

    // A rejection is a legitimate outcome; only a panic would be a defect. The
    // sequence continues only when the issue was accepted.
    let Ok(issued) = apply(&state, &issue, &issue_auth) else {
        return;
    };

    // The same derivation the engine uses for output index 0 of the issue.
    let object_id = derive_object_id(asset.id, amount, holder, issue.id(), 0);

    // Transfer the whole object from the holder to the recipient. The holder's
    // own signature authorises a transfer of the object it owns.
    let transfer = Transaction {
        domain,
        chain,
        timestamp: 0,
        nonce: 1,
        body: TxBody::Transfer {
            inputs: vec![object_id],
            outputs: vec![Output {
                to: recipient,
                amount,
            }],
            memo: None,
        },
        signers: vec![SignerRef {
            identity: holder,
            device: holder_device,
        }],
    };
    let mut transfer_auth = AuthReport::new();
    transfer_auth.mark_verified(holder, holder_device);

    if let Ok(final_state) = apply(&issued, &transfer, &transfer_auth) {
        // Conservation: the total unspent supply is unchanged, the holder is
        // left with nothing of the object it spent, and the recipient holds
        // exactly what was sent.
        assert_eq!(
            final_state.total_supply(asset.id),
            amount,
            "a transfer changed the total supply of the asset"
        );
        assert_eq!(
            final_state.balance_of(holder, asset.id),
            Quantity::ZERO,
            "the holder kept a balance after spending the whole object"
        );
        assert_eq!(
            final_state.balance_of(recipient, asset.id),
            amount,
            "the recipient did not receive the transferred amount"
        );
    }
});
