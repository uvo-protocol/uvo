//! The TCP carrier, behaviourally: a real socket under the canonical frame.
//!
//! Every test here binds or dials a loopback socket (there is no mock): what is
//! pinned is that two peers complete the NR-5 mutual challenge–response over a
//! real connection, that a canonical frame crosses it and decodes, that a
//! silent peer surfaces as a deadline rather than a hang, and that the bounds
//! and refusals hold on the socket exactly as they hold in memory.

use std::io::Write;
use std::net::TcpStream;
use std::thread;

use uvo_hide::Device;
use uvo_transport::auth::{Authenticator, NodeId};
use uvo_transport::derive_identity_root;
use uvo_transport::frame;
use uvo_transport::refusal::Refusal;
use uvo_transport::stream::{mutual_handshake, Connection, HandshakeError, LinkError, Listener};

/// A deterministic device from one byte.
fn device(seed: u8) -> Device {
    Device::from_seed(&[seed; 32]).expect("device from a fixed seed")
}

/// The stand-in identity root for a device (the same derivation the crate uses).
fn root_of(device: &Device) -> NodeId {
    NodeId::from_hash(derive_identity_root(&device.verifying().to_bytes()))
}

/// The listener's address, parsed once per test: asking for it fails the test
/// that asked, at once, when the answer is not a dialable address - instead of
/// becoming a name-resolution wait inside `connect`, where the failure says
/// nothing about where the wrong address came from.
fn bound_addr(listener: &Listener) -> std::net::SocketAddr {
    listener
        .local_addr()
        .expect("addr")
        .parse()
        .expect("a dialable address")
}

/// Two peers over one real connection authenticate mutually, and a canonical
/// application frame crosses the same connection after it.
#[test]
fn two_peers_authenticate_mutually_over_a_socket_and_a_frame_crosses() {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = bound_addr(&listener);

    let acceptor = thread::spawn(move || {
        let mut connection = listener.accept().expect("accept");
        connection.set_deadline_ms(5_000).expect("deadline");
        let mut authenticator = Authenticator::new();
        let device_b = device(2);
        let root_b = root_of(&device_b);
        let peer = mutual_handshake(
            &mut connection,
            &mut authenticator,
            &device_b,
            root_b,
            false,
            [7u8; 32],
        )
        .expect("acceptor handshake");
        let bytes = connection.recv_bytes().expect("frame bytes");
        let message = frame::decode::<String>(&bytes).expect("a canonical string frame");
        (peer.id, message)
    });

    let mut connection = Connection::connect(&addr.to_string()).expect("connect");
    connection.set_deadline_ms(5_000).expect("deadline");
    let mut authenticator = Authenticator::new();
    let device_a = device(1);
    let root_a = root_of(&device_a);
    let peer = mutual_handshake(
        &mut connection,
        &mut authenticator,
        &device_a,
        root_a,
        true,
        [9u8; 32],
    )
    .expect("dialer handshake");

    // The dialer authenticated the acceptor's root, and vice versa.
    assert_eq!(peer.id, root_of(&device(2)));

    let encoded = frame::encode(&String::from("hello over tcp"));
    connection.send_frame(&encoded).expect("send frame");

    let (acceptor_saw, message) = acceptor.join().expect("acceptor thread");
    assert_eq!(acceptor_saw, root_a);
    assert_eq!(message, "hello over tcp");
}

/// A connected peer that sends nothing produces a deadline, not a hang.
#[test]
fn a_silent_peer_surfaces_as_a_deadline() {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = bound_addr(&listener);
    let keeper = thread::spawn(move || {
        let _connection = listener.accept().expect("accept");
        thread::sleep(std::time::Duration::from_millis(1_500));
    });

    let mut connection = Connection::connect(&addr.to_string()).expect("connect");
    connection.set_deadline_ms(200).expect("deadline");
    match connection.recv_bytes() {
        Err(LinkError::Timeout) => {}
        other => panic!("a silent peer must be a deadline, got {other:?}"),
    }
    keeper.join().expect("keeper thread");
}

/// An announced length past the frame bound is refused before any buffer of
/// that size exists, and the refusal names the announced size.
#[test]
fn an_oversized_announcement_is_refused_by_the_bound() {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = bound_addr(&listener);

    let mut raw = TcpStream::connect(addr).expect("raw connect");
    // Announce u32::MAX bytes and send nothing: the receiver must refuse on the
    // announcement alone.
    raw.write_all(&u32::MAX.to_be_bytes())
        .expect("write length");
    raw.flush().expect("flush");

    let mut connection = listener.accept().expect("accept");
    connection.set_deadline_ms(5_000).expect("deadline");
    match connection.recv_bytes() {
        Err(LinkError::Oversized { found }) => assert_eq!(found, u32::MAX as usize),
        other => panic!("an oversized announcement must be refused, got {other:?}"),
    }
}

/// Bytes that are not one canonical value are refused by the scanner with the
/// same typed rows the in-memory tests pin: the socket changes nothing.
#[test]
fn non_canonical_bytes_on_the_wire_are_refused_by_the_scanner() {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = bound_addr(&listener);

    let mut raw = TcpStream::connect(addr).expect("raw connect");
    // A one-byte argument encoding the value 0: non-shortest form (R-4).
    raw.write_all(&2u32.to_be_bytes()).expect("write length");
    raw.write_all(&[0x18, 0x00]).expect("write body");
    raw.flush().expect("flush");

    let mut connection = listener.accept().expect("accept");
    connection.set_deadline_ms(5_000).expect("deadline");
    let bytes = connection.recv_bytes().expect("the two bytes arrive");
    match frame::decode::<u64>(&bytes) {
        Err(Refusal::R5CodecRefused { reason, .. }) => {
            assert_eq!(reason, "non-shortest integer encoding")
        }
        other => panic!("a non-shortest integer must be R-5, got {other:?}"),
    }
}

/// A body of **exactly** the bound is accepted: the bound refuses what is past
/// it, and reading the comparison as "at or past" would refuse a frame the
/// specification permits (`MAX_FRAME_BYTES` is inclusive).
#[test]
fn a_body_of_exactly_the_bound_is_accepted() {
    use uvo_transport::frame::MAX_FRAME_BYTES;

    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = bound_addr(&listener);
    let size = usize::try_from(MAX_FRAME_BYTES).expect("the bound fits in a usize");

    let sender = thread::spawn(move || {
        let mut raw = TcpStream::connect(addr).expect("raw connect");
        raw.write_all(&(size as u32).to_be_bytes())
            .expect("write length");
        raw.write_all(&vec![0u8; size]).expect("write body");
        raw.flush().expect("flush");
        // Hold the connection open until the receiver has drained the body.
        thread::sleep(std::time::Duration::from_millis(500));
    });

    let mut connection = listener.accept().expect("accept");
    connection.set_deadline_ms(30_000).expect("deadline");
    let body = connection
        .recv_bytes()
        .expect("a body of exactly the bound is within it");
    assert_eq!(body.len(), size, "the whole body arrives");
    sender.join().expect("sender thread");
}

/// A reader blocked in `recv_bytes` on a socket with a long deadline returns
/// promptly when the OTHER end of the connection is shut down, rather than
/// waiting the deadline out. This is what a carrier's teardown relies on:
/// closing this end unblocks the peer, whose reader then exits - and that is
/// how a run's teardown becomes immediate instead of waiting a deadline.
///
/// (Measured: a shutdown on the SAME socket does not wake a read blocked on
/// it on Windows, so the test would be asserting the wrong side.)
#[test]
fn a_shutdown_releases_a_blocked_reader_instead_of_the_deadline() {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = bound_addr(&listener);

    let mut dialer = Connection::connect(&addr.to_string()).expect("connect");
    // A long deadline: if the shutdown did nothing, the reader below would
    // block for thirty seconds.
    dialer.set_deadline_ms(30_000).expect("deadline");
    let reader_thread = thread::spawn(move || dialer.recv_bytes().map(|_| ()));

    let acceptor = listener.accept().expect("accept");
    acceptor.set_deadline_ms(30_000).expect("deadline");
    // Let the reader reach its blocked read before the shutdown lands.
    thread::sleep(std::time::Duration::from_millis(200));
    let started = std::time::Instant::now();
    acceptor.shutdown().expect("shutdown");
    let outcome = reader_thread.join().expect("reader thread");
    let waited = started.elapsed();
    assert!(
        waited < std::time::Duration::from_secs(5),
        "the peer's blocked read waited {waited:?} after the shutdown"
    );
    assert!(outcome.is_err(), "a shut-down connection yields no frame");
}

/// Closing the sending half ends the stream FOR THE PEER, after everything
/// already sent, and leaves the other direction open: the peer reads the frame,
/// then the end of the stream (`Closed`, at once - not a deadline), and what it
/// sends back still arrives at the end that closed.
///
/// This is what a carrier's teardown needs when its peer may still be sending:
/// the frame sent just before the close must not be lost, which a close of both
/// directions with unread bytes can do (see `a_broken_link_is_a_read_error`).
#[test]
fn finishing_the_sending_half_ends_the_peers_stream_and_keeps_the_other_direction() {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = bound_addr(&listener);

    let peer = thread::spawn(move || {
        let mut connection = listener.accept().expect("accept");
        // Short enough that a half that was NOT closed fails this test as a
        // deadline in five seconds instead of passing.
        connection.set_deadline_ms(5_000).expect("deadline");
        let first = connection
            .recv_bytes()
            .expect("the frame sent before the close");
        let second = connection.recv_bytes();
        // The peer is not done: it still answers on its own half.
        connection
            .send_frame(&frame::encode(&String::from("the answer")))
            .expect("the peer's half is still open");
        (first, second)
    });

    let mut connection = Connection::connect(&addr.to_string()).expect("connect");
    connection.set_deadline_ms(5_000).expect("deadline");
    let last = frame::encode(&String::from("the last message"));
    connection.send_frame(&last).expect("send");
    connection.finish_sending().expect("finish sending");

    let answer = connection
        .recv_bytes()
        .expect("the end that finished sending still reads");
    assert_eq!(
        frame::decode::<String>(&answer).expect("a canonical frame"),
        "the answer"
    );

    let (first, second) = peer.join().expect("peer thread");
    assert_eq!(
        first,
        last.as_bytes(),
        "the frame before the close arrives whole"
    );
    assert_eq!(
        second,
        Err(LinkError::Closed),
        "after it the peer reads the end of the stream, not a deadline"
    );
    assert!(
        connection.send_frame(&last).is_err(),
        "nothing can be sent on a finished half"
    );
}

/// A link that breaks (the peer resets it) surfaces as a read error, **not** as
/// a deadline: only a would-block or an elapsed timeout is a deadline, and
/// calling every read failure one would hide a dead link behind the liveness
/// bound.
#[test]
fn a_broken_link_is_a_read_error_and_not_a_deadline() {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = bound_addr(&listener);

    let breaker = thread::spawn(move || {
        let raw = TcpStream::connect(addr).expect("raw connect");
        // The peer never reads what the connection sends it. Closing a socket
        // whose receive queue is not empty is an ABORTIVE close: the peer's
        // stack sends a reset, which the blocked read observes as an error.
        // (A close with an empty queue would be an orderly end — `Ok(0)`,
        // which the carrier reports as `Closed`.)
        thread::sleep(std::time::Duration::from_millis(200));
        drop(raw);
    });

    let mut connection = listener.accept().expect("accept");
    connection.set_deadline_ms(10_000).expect("deadline");
    let frame_value = frame::encode(&String::from("never read by the breaker"));
    connection.send_frame(&frame_value).expect("send frame");
    match connection.recv_bytes() {
        Err(LinkError::Io { op }) => assert_eq!(op, "read"),
        other => panic!("a reset link must surface as a read error, got {other:?}"),
    }
    breaker.join().expect("breaker thread");
}

/// A peer that opens the handshake with something that is not a challenge is
/// refused as a handshake failure, and the client can see which side failed.
#[test]
fn a_peer_that_does_not_open_with_a_challenge_is_refused() {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = bound_addr(&listener);

    let impostor = thread::spawn(move || {
        let mut connection = listener.accept().expect("accept");
        // A canonical frame, but of the wrong type: the handshake decoder must
        // refuse it rather than proceed.
        let encoded = frame::encode(&String::from("not a challenge"));
        connection.send_frame(&encoded).expect("send wrong frame");
        // Keep the connection open until the client has read and refused.
        thread::sleep(std::time::Duration::from_millis(500));
    });

    let mut connection = Connection::connect(&addr.to_string()).expect("connect");
    connection.set_deadline_ms(5_000).expect("deadline");
    let mut authenticator = Authenticator::new();
    let device_a = device(1);
    let root_a = root_of(&device_a);
    match mutual_handshake(
        &mut connection,
        &mut authenticator,
        &device_a,
        root_a,
        false,
        [3u8; 32],
    ) {
        Err(HandshakeError::Refused(_)) => {}
        other => panic!("a wrong opening frame must be refused, got {other:?}"),
    }
    impostor.join().expect("impostor thread");
}

/// `local_addr` names the socket a peer can dial: the string parses as an
/// address, and the socket that answers on it is this listener.
///
/// Every other test here learns its port from this call, so a wrong answer has
/// to fail at once, in this test, rather than surface somewhere else as a
/// name-resolution wait or a connection that never opens.
#[test]
fn the_reported_local_address_is_the_address_the_socket_answers_on() {
    let listener = Listener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let parsed: std::net::SocketAddr = addr.parse().expect("a dialable address");
    assert_eq!(parsed.ip().to_string(), "127.0.0.1");
    assert_ne!(parsed.port(), 0, "the kernel's port, never a default");

    let acceptor = thread::spawn(move || {
        let mut connection = listener.accept().expect("accept");
        connection.set_deadline_ms(5_000).expect("deadline");
        connection.recv_bytes().expect("frame bytes")
    });

    let mut dialer = Connection::connect(&parsed.to_string()).expect("connect");
    dialer.set_deadline_ms(5_000).expect("deadline");
    let message = String::from("dialed by the reported address");
    dialer
        .send_frame(&frame::encode(&message))
        .expect("send frame");

    let bytes = acceptor.join().expect("acceptor thread");
    assert_eq!(
        frame::decode::<String>(&bytes).expect("a canonical string frame"),
        message
    );
}
