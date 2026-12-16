//! The transport a simulator speaks through.
//!
//! Only an in-process loopback implementation exists. UVO-0008 §9's
//! authenticated peer-to-peer transport — mutual authentication, hybrid key
//! exchange, framing and resource bounds — is **not built**; this trait exists so
//! that the ordering logic is expressed against a seam a real transport could
//! later implement, and so that tests drive it deterministically.
//!
//! A real TCP transport is optional and out of scope here; nothing in this crate
//! binds a socket.

use std::collections::VecDeque;

use crate::envelope::{Envelope, NodeId};
use crate::NetError;

/// Delivers [`Envelope`]s between [`NodeId`]s.
///
/// The contract is synchronous and deterministic: [`Transport::recv`] yields the
/// next queued envelope addressed to a recipient in FIFO order, or `None` when
/// the recipient has none.
pub trait Transport {
    /// Queue `envelope` from `from` to `to`.
    fn send(&mut self, from: NodeId, to: NodeId, envelope: Envelope) -> Result<(), NetError>;

    /// Take the next envelope addressed to `to`, in FIFO order.
    fn recv(&mut self, to: NodeId) -> Option<Envelope>;
}

/// An in-process, in-memory transport: a single FIFO queue.
///
/// No socket, no thread, no clock. Its deliverable behaviour is a pure function
/// of the order in which [`Transport::send`] was called, which is what makes the
/// simulator deterministic.
#[derive(Default)]
pub struct LoopbackTransport {
    queue: VecDeque<(NodeId, Envelope)>,
}

impl LoopbackTransport {
    /// A new, empty transport.
    pub fn new() -> LoopbackTransport {
        LoopbackTransport {
            queue: VecDeque::new(),
        }
    }

    /// The number of envelopes queued but not yet delivered.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }
}

impl Transport for LoopbackTransport {
    fn send(&mut self, _from: NodeId, to: NodeId, envelope: Envelope) -> Result<(), NetError> {
        self.queue.push_back((to, envelope));
        Ok(())
    }

    fn recv(&mut self, to: NodeId) -> Option<Envelope> {
        let index = self
            .queue
            .iter()
            .position(|(destination, _)| *destination == to)?;
        self.queue.remove(index).map(|(_, envelope)| envelope)
    }
}
