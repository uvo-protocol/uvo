//! A real byte-stream carrier for the canonical frame: TCP over loopback.
//!
//! This is the module [`crate::peer`] deliberately did not have: a socket. It
//! carries the **bytes** — a four-byte big-endian length, then one canonical
//! frame body bounded by [`MAX_FRAME_BYTES`] — and it runs the NR-5 mutual
//! challenge–response over that byte stream before anything else. It adds no
//! protocol of its own: a frame that arrives is decoded by the existing
//! [`crate::frame`] scanner (NR-9..NR-12) and every protocol refusal keeps its
//! typed [`Refusal`] variant, so a peer misbehaving over a socket is refused
//! exactly as one misbehaving in memory.
//!
//! ## What this carrier is, and is not
//!
//! * **It is a real transport.** [`Listener::bind`] binds a socket,
//!   [`Connection::connect`] dials one, and bytes travel through the operating
//!   system's TCP stack. The tests dial loopback; nothing here is a mock.
//! * **It is not a deployment.** There is no discovery service, no NAT
//!   traversal, no TLS, no retry/backoff policy and no membership: this module
//!   is the wire under a **fixed** peer set (the profile UVO-0008 §1
//!   contemplates first), and the repository still deploys nothing.
//! * **Wall-clock time appears here and ONLY here**, as a liveness bound: an
//!   optional read/write deadline ([`Connection::set_deadline_ms`]) so a silent
//!   peer surfaces as [`LinkError::Timeout`] instead of a hung thread. No
//!   protocol decision reads a clock (NR-19): the driver treats a timeout as
//!   "no message this turn", the same way the simulator treats a silent view.
//! * **A link error is not a refusal.** TCP failures are [`LinkError`]; a peer
//!   that sends a malformed, non-canonical, oversized or unauthenticated frame
//!   is refused with the typed [`Refusal`] rows by the existing decoder.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use uvo_format::{Decode, Encode, Encoder, MapReader};
use uvo_hide::DeviceSigner;
use uvo_types::UvoError;

use crate::auth::{AuthResponse, AuthenticatedPeer, Authenticator, Challenge, NodeId};
use crate::frame::{self, Frame, MAX_FRAME_BYTES};
use crate::refusal::Refusal;

/// What can go wrong at the link layer, below the protocol.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinkError {
    /// The operating system refused the operation.
    Io {
        /// What was being attempted.
        op: &'static str,
    },
    /// The peer closed the connection (or reset it) before a complete frame.
    Closed,
    /// The read deadline expired with no complete frame (the liveness bound).
    Timeout,
    /// The peer announced a frame body larger than [`MAX_FRAME_BYTES`], which
    /// is refused before any buffer of that size is allocated (NR-11).
    Oversized {
        /// The announced body length.
        found: usize,
    },
}

impl core::fmt::Display for LinkError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            LinkError::Io { op } => write!(f, "the link failed to {op}"),
            LinkError::Closed => write!(f, "the peer closed the connection"),
            LinkError::Timeout => write!(f, "the read deadline expired"),
            LinkError::Oversized { found } => write!(
                f,
                "the peer announced a frame of {found} bytes, past the {MAX_FRAME_BYTES}-byte bound"
            ),
        }
    }
}

impl std::error::Error for LinkError {}

/// A handshake failure: the link broke, or the peer was refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HandshakeError {
    /// The byte stream failed.
    Link(LinkError),
    /// The peer violated an authentication rule (the typed refusal).
    Refused(Refusal),
}

impl From<LinkError> for HandshakeError {
    fn from(error: LinkError) -> Self {
        HandshakeError::Link(error)
    }
}

impl From<Refusal> for HandshakeError {
    fn from(error: Refusal) -> Self {
        HandshakeError::Refused(error)
    }
}

impl core::fmt::Display for HandshakeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            HandshakeError::Link(error) => write!(f, "{error}"),
            HandshakeError::Refused(refusal) => write!(f, "{}: {refusal}", refusal.row()),
        }
    }
}

impl std::error::Error for HandshakeError {}

/// A bound listening socket. `bind` on `127.0.0.1:0` picks a free port.
pub struct Listener {
    inner: TcpListener,
}

impl Listener {
    /// Bind a listening socket at `addr` (e.g. `"127.0.0.1:0"`).
    pub fn bind(addr: &str) -> Result<Listener, LinkError> {
        let inner = TcpListener::bind(addr).map_err(|_| LinkError::Io { op: "bind" })?;
        Ok(Listener { inner })
    }

    /// The address the socket is bound to, with the port the OS chose.
    pub fn local_addr(&self) -> Result<String, LinkError> {
        self.inner
            .local_addr()
            .map(|addr| addr.to_string())
            .map_err(|_| LinkError::Io {
                op: "read the local address",
            })
    }

    /// Accept one inbound connection.
    pub fn accept(&self) -> Result<Connection, LinkError> {
        let (stream, _peer) = self
            .inner
            .accept()
            .map_err(|_| LinkError::Io { op: "accept" })?;
        Connection::from_stream(stream)
    }
}

/// One end of a dialled connection.
pub struct Connection {
    stream: TcpStream,
}

impl Connection {
    fn from_stream(stream: TcpStream) -> Result<Connection, LinkError> {
        // Small frames, one writer per direction: Nagle's coalescing delay only
        // adds latency here, never batching that matters.
        stream.set_nodelay(true).map_err(|_| LinkError::Io {
            op: "configure the socket",
        })?;
        Ok(Connection { stream })
    }

    /// Dial `addr` and return the connected end.
    pub fn connect(addr: &str) -> Result<Connection, LinkError> {
        let stream = TcpStream::connect(addr).map_err(|_| LinkError::Io { op: "connect" })?;
        Connection::from_stream(stream)
    }

    /// A second handle to the same socket.
    ///
    /// Both handles read and write the same byte stream, so a caller can give
    /// one to a reader thread and keep one for writing. Deadlines set on either
    /// handle apply to the shared socket: the operating system keeps one
    /// descriptor per connection and `try_clone` duplicates only the handle.
    pub fn try_clone(&self) -> Result<Connection, LinkError> {
        let stream = self.stream.try_clone().map_err(|_| LinkError::Io {
            op: "clone the socket handle",
        })?;
        Ok(Connection { stream })
    }

    /// Set a read and write deadline in milliseconds — the ONLY clock in this
    /// crate, and a liveness bound rather than a protocol input (NR-19): on
    /// expiry [`Connection::recv_bytes`] reports [`LinkError::Timeout`] and the
    /// caller decides (the driver moves on, exactly as the simulator does after
    /// a silent view).
    pub fn set_deadline_ms(&self, millis: u64) -> Result<(), LinkError> {
        let deadline = Some(Duration::from_millis(millis));
        self.stream
            .set_read_timeout(deadline)
            .map_err(|_| LinkError::Io {
                op: "set the read deadline",
            })?;
        self.stream
            .set_write_timeout(deadline)
            .map_err(|_| LinkError::Io {
                op: "set the write deadline",
            })
    }

    /// Send one canonical frame: a four-byte big-endian length, then the body.
    pub fn send_frame(&mut self, frame: &Frame) -> Result<(), LinkError> {
        let body = frame.as_bytes();
        let length =
            u32::try_from(body.len()).map_err(|_| LinkError::Oversized { found: body.len() })?;
        self.stream
            .write_all(&length.to_be_bytes())
            .map_err(|_| LinkError::Io {
                op: "write the frame length",
            })?;
        self.stream.write_all(body).map_err(|_| LinkError::Io {
            op: "write the frame",
        })?;
        self.stream.flush().map_err(|_| LinkError::Io {
            op: "flush the frame",
        })
    }

    /// Receive one frame body's bytes. The length is bounded BEFORE any buffer
    /// is allocated (NR-11), so an oversized announcement costs nothing; the
    /// caller runs the canonical scanner over the bytes it returns.
    pub fn recv_bytes(&mut self) -> Result<Vec<u8>, LinkError> {
        let mut length_bytes = [0u8; 4];
        self.read_exact_or(&mut length_bytes)?;
        let length = u32::from_be_bytes(length_bytes) as usize;
        if length as u64 > MAX_FRAME_BYTES {
            return Err(LinkError::Oversized { found: length });
        }
        let mut body = vec![0u8; length];
        self.read_exact_or(&mut body)?;
        Ok(body)
    }

    /// Shut the connection down in both directions.
    ///
    /// A thread blocked in [`Connection::recv_bytes`] returns promptly once
    /// this lands (the read ends), which is what a carrier needs to wind its
    /// reader threads down: setting a flag alone cannot interrupt a blocked
    /// read, so a teardown that only signals waits out the socket's deadline.
    /// Nothing may be sent or received on the connection afterwards.
    pub fn shutdown(&self) -> Result<(), LinkError> {
        self.stream
            .shutdown(std::net::Shutdown::Both)
            .map_err(|_| LinkError::Io {
                op: "shut the connection down",
            })
    }

    /// Close the SENDING half only: the peer reads everything already sent and
    /// then the end of the stream, while this end can still read what the peer
    /// sends until the peer closes too.
    ///
    /// This is the close for an end that has finished its own work but whose
    /// peer may still be sending. Closing both directions while bytes from the
    /// peer are unread (or still arriving) makes the operating system reset the
    /// connection, and a reset discards what this end had already sent and the
    /// peer had not yet read - the last message of a run, typically.
    pub fn finish_sending(&self) -> Result<(), LinkError> {
        self.stream
            .shutdown(std::net::Shutdown::Write)
            .map_err(|_| LinkError::Io {
                op: "close the sending half",
            })
    }

    fn read_exact_or(&mut self, buffer: &mut [u8]) -> Result<(), LinkError> {
        let mut filled = 0usize;
        while filled < buffer.len() {
            match self.stream.read(&mut buffer[filled..]) {
                Ok(0) => return Err(LinkError::Closed),
                Ok(read) => filled += read,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Err(LinkError::Timeout)
                }
                Err(_) => return Err(LinkError::Io { op: "read" }),
            }
        }
        Ok(())
    }
}

/// The two message kinds the NR-5 handshake exchanges over a connection.
///
/// A private wire shape: the challenge and the response are the existing
/// authenticated constructs, wrapped so one decoder routes both.
enum HandshakeFrame {
    Challenge(Challenge),
    Auth(AuthResponse),
}

impl Encode for HandshakeFrame {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(2);
        encoder.uint(1);
        match self {
            HandshakeFrame::Challenge(_) => encoder.uint(0),
            HandshakeFrame::Auth(_) => encoder.uint(1),
        }
        encoder.uint(2);
        match self {
            HandshakeFrame::Challenge(challenge) => challenge.encode(encoder),
            HandshakeFrame::Auth(response) => response.encode(encoder),
        }
    }
}

impl Decode for HandshakeFrame {
    fn decode(decoder: &mut uvo_format::Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut reader = MapReader::begin(decoder, len)?;
        let mut kind: Option<u64> = None;
        let mut frame: Option<HandshakeFrame> = None;
        while let Some(key) = reader.key(decoder)? {
            match key {
                1 => kind = Some(decoder.uint()?),
                2 => {
                    let kind = kind.ok_or(UvoError::MissingField("HandshakeFrame.kind"))?;
                    frame = Some(match kind {
                        0 => HandshakeFrame::Challenge(Challenge::decode(decoder)?),
                        1 => HandshakeFrame::Auth(AuthResponse::decode(decoder)?),
                        _ => return Err(UvoError::Malformed("unknown HandshakeFrame kind")),
                    });
                }
                _ => return Err(UvoError::Malformed("unknown HandshakeFrame field")),
            }
        }
        reader.finish()?;
        frame.ok_or(UvoError::MissingField("HandshakeFrame"))
    }
}

fn send_handshake(connection: &mut Connection, frame: &HandshakeFrame) -> Result<(), LinkError> {
    let encoded = frame::encode(frame);
    connection.send_frame(&encoded)
}

fn recv_handshake(connection: &mut Connection) -> Result<HandshakeFrame, HandshakeError> {
    let bytes = connection.recv_bytes()?;
    // The canonical scanner runs before the typed decode, so a non-canonical
    // handshake frame is refused by the same rows that refuse any frame.
    Ok(frame::decode::<HandshakeFrame>(&bytes)?)
}

/// Run the NR-5 mutual challenge–response over `connection`.
///
/// Both sides issue a challenge and answer the other's, in one fixed message
/// order — `challenge(dialer)`, `response(acceptor)`, `challenge(acceptor)`,
/// `response(dialer)` — so the dialer and the acceptor each complete a full
/// mutual authentication, and no application byte is read before it (NR-6 is
/// enforced by construction: this function is the only reader and it reads
/// nothing but handshake frames until both directions are verified).
///
/// `dialer` selects the fixed order; `nonce` is this side's single-use nonce
/// (the caller supplies the entropy, so nothing here reads a clock or an RNG).
pub fn mutual_handshake(
    connection: &mut Connection,
    authenticator: &mut Authenticator,
    signer: &dyn DeviceSigner,
    root: NodeId,
    dialer: bool,
    nonce: [u8; 32],
) -> Result<AuthenticatedPeer, HandshakeError> {
    if dialer {
        let challenge = authenticator.issue(nonce);
        send_handshake(connection, &HandshakeFrame::Challenge(challenge))?;
        let HandshakeFrame::Auth(response) = recv_handshake(connection)? else {
            return Err(HandshakeError::Refused(Refusal::R1Unauthenticated {
                claimed: None,
            }));
        };
        let peer = authenticator.verify(&response)?;

        // The acceptor's own challenge, answered with this side's key.
        let HandshakeFrame::Challenge(challenge) = recv_handshake(connection)? else {
            return Err(HandshakeError::Refused(Refusal::R1Unauthenticated {
                claimed: None,
            }));
        };
        let response = AuthResponse::respond(&challenge, signer, root);
        send_handshake(connection, &HandshakeFrame::Auth(response))?;
        Ok(peer)
    } else {
        let HandshakeFrame::Challenge(challenge) = recv_handshake(connection)? else {
            return Err(HandshakeError::Refused(Refusal::R1Unauthenticated {
                claimed: None,
            }));
        };
        let response = AuthResponse::respond(&challenge, signer, root);
        send_handshake(connection, &HandshakeFrame::Auth(response))?;

        let challenge = authenticator.issue(nonce);
        send_handshake(connection, &HandshakeFrame::Challenge(challenge))?;
        let HandshakeFrame::Auth(response) = recv_handshake(connection)? else {
            return Err(HandshakeError::Refused(Refusal::R1Unauthenticated {
                claimed: None,
            }));
        };
        let peer = authenticator.verify(&response)?;
        Ok(peer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every link failure and every handshake failure says what happened: a
    /// driver that prints these strings must not print an empty line, and the
    /// bound has to appear in the words a reader sees.
    #[test]
    fn every_failure_reads_and_the_bound_is_named() {
        let link = LinkError::Oversized { found: 4096 };
        let text = link.to_string();
        assert!(
            text.contains("4096"),
            "the announced size is missing: {text}"
        );
        assert!(
            text.contains(&MAX_FRAME_BYTES.to_string()),
            "the bound is missing: {text}"
        );

        for failure in [
            LinkError::Closed,
            LinkError::Timeout,
            LinkError::Io { op: "accept" },
        ] {
            assert!(!failure.to_string().is_empty());
        }

        let handshake = HandshakeError::Link(LinkError::Closed);
        assert!(handshake.to_string().contains("closed"));
        let refused = HandshakeError::Refused(Refusal::R1Unauthenticated { claimed: None });
        let text = refused.to_string();
        assert!(text.contains("R-1"), "a refusal names its row: {text}");
    }
}
