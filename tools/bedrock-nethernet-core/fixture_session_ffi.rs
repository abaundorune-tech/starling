//! Disposable CI JNI fixture: a bounded registry of synthetic Rust sessions.
//! This ABI is NOT suitable for production, credentials, or untrusted callers.
#[cfg(not(feature = "fixture-compression"))]
#[path = "settings_session.rs"] mod settings_session;
#[cfg(feature = "fixture-compression")]
use crate::settings_session;
use std::{collections::HashMap, slice, sync::{Mutex, OnceLock, atomic::{AtomicU64, Ordering}}, time::{Duration, Instant}};
use settings_session::{session::{self, framing::Limits, Channel}, Phase, SettingsSession};

#[cfg(not(feature = "fixture-compression"))]
type FixtureBatch = settings_session::PlainSession;
#[cfg(feature = "fixture-compression")]
type FixtureBatch = crate::BatchSession;

struct Entry {
    session: Option<SettingsSession>, plain: Option<FixtureBatch>,
    requested: bool, admitted: bool, ready: bool,
    plain_requested: bool, plain_admitted: bool, plain_done: bool,
}
static SESSIONS: OnceLock<Mutex<HashMap<u64, Entry>>> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(1);
fn registry() -> &'static Mutex<HashMap<u64, Entry>> { SESSIONS.get_or_init(|| Mutex::new(HashMap::new())) }

#[no_mangle]
pub extern "C" fn starling_fixture_session_open() -> u64 {
    let Ok(mut sessions) = registry().lock() else { return 0; };
    if sessions.len() >= 4 { return 0; }
    let Ok(limits) = Limits::new(128, 1024, Duration::from_secs(10)) else { return 0; };
    let Ok(queues) = session::QueueLimits::new(8, 2048, 8, 2048) else { return 0; };
    let mut transport = session::Session::new(limits, queues);
    // Test-only local pin fixture was checked by the bundled page. This is NOT
    // verification of a real peer or a production authorization decision.
    if transport.activate_after_external_verification().is_err() { return 0; }
    let mut session = SettingsSession::new(transport);
    if session.begin(2225, Instant::now()).is_err() { return 0; }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    if id == 0 || id > i64::MAX as u64 || sessions.contains_key(&id) { return 0; }
    sessions.insert(id, Entry { session:Some(session), plain:None, requested:false, admitted:false, ready:false,
        plain_requested:false, plain_admitted:false, plain_done:false }); id
}
/// Caller owns valid output memory for `capacity` bytes, non-overlapping all inputs.
#[no_mangle]
pub unsafe extern "C" fn starling_fixture_session_request(id: u64, output: *mut u8, capacity: usize) -> isize {
    if output.is_null() || capacity > 128 { return -1; }
    let Ok(mut sessions) = registry().lock() else { return -1; };
    let Some(entry) = sessions.get_mut(&id) else { return -1; };
    if entry.requested || entry.admitted || entry.ready { return -1; }
    let Some(session) = entry.session.as_ref() else { return -1; };
    let Ok(Some(frame)) = session.next_frame() else { return -1; };
    if frame.channel != Channel::Reliable || frame.bytes.len() > capacity { return -1; }
    let len = frame.bytes.len();
    let dst = unsafe { slice::from_raw_parts_mut(output, capacity) };
    dst[..len].copy_from_slice(&frame.bytes);
    entry.requested = true; len as isize
}
#[no_mangle]
pub extern "C" fn starling_fixture_session_admit(id: u64) -> bool {
    let Ok(mut sessions) = registry().lock() else { return false; };
    let Some(entry) = sessions.get_mut(&id) else { return false; };
    if !entry.requested || entry.admitted || entry.ready { return false; }
    let Some(session) = entry.session.as_mut() else { return false; };
    if session.frame_admitted().is_err() { session.transport_failed(); return false; }
    entry.admitted = true; true
}
/// Caller owns a valid frame buffer for `len` bytes. No credentials or player data.
#[no_mangle]
pub unsafe extern "C" fn starling_fixture_session_receive(id: u64, input: *const u8, len: usize) -> bool {
    if input.is_null() || len == 0 || len > 128 { return false; }
    let Ok(mut sessions) = registry().lock() else { return false; };
    let Some(entry) = sessions.get_mut(&id) else { return false; };
    let Some(session) = entry.session.as_mut() else { return false; };
    if !entry.admitted || entry.ready { session.transport_failed(); return false; }
    let frame = unsafe { slice::from_raw_parts(input, len) };
    if session.receive_frame(Channel::Reliable, frame, Instant::now()).is_err() { return false; }
    if session.phase() != Phase::Ready { return false; }
    let Some(value) = session.negotiated() else { return false; };
    #[cfg(not(feature = "fixture-compression"))]
    if value.algorithm != settings_session::Algorithm::None || value.threshold != 512 { session.transport_failed(); return false; }
    #[cfg(feature = "fixture-compression")]
    if value.algorithm != settings_session::Algorithm::Deflate || value.threshold != 32 { session.transport_failed(); return false; }
    let Some(session) = entry.session.take() else { return false; };
    #[cfg(not(feature = "fixture-compression"))]
    let Ok(limits) = settings_session::plain_batch::Limits::new(1024, 8) else { return false; };
    #[cfg(not(feature = "fixture-compression"))]
    let Ok(plain) = session.into_plain(limits) else { return false; };
    #[cfg(feature = "fixture-compression")]
    let Ok(plain) = crate::BatchSession::from_settings(session,1024,1024,8) else { return false; };
    entry.plain = Some(plain); entry.ready = true; true
}
/// Returns a single fixed test packet, encoded through the same live Rust session.
#[no_mangle]
pub unsafe extern "C" fn starling_fixture_plain_request(id: u64, output: *mut u8, capacity: usize) -> isize {
    if output.is_null() || capacity > 128 { return -1; }
    let Ok(mut sessions) = registry().lock() else { return -1; };
    let Some(entry) = sessions.get_mut(&id) else { return -1; };
    if !entry.ready || entry.plain_requested || entry.plain_admitted || entry.plain_done { return -1; }
    let Some(plain) = entry.plain.as_mut() else { return -1; };
    if plain.send_packets(Channel::Reliable, &[&[0x55,1]]).is_err() { plain.transport_failed(); return -1; }
    let Ok(Some(frame)) = plain.next_frame() else { plain.transport_failed(); return -1; };
    if frame.channel != Channel::Reliable || frame.bytes.len() > capacity { plain.transport_failed(); return -1; }
    let len = frame.bytes.len();
    let dst = unsafe { slice::from_raw_parts_mut(output, capacity) };
    dst[..len].copy_from_slice(&frame.bytes);
    entry.plain_requested = true; len as isize
}
#[no_mangle]
pub extern "C" fn starling_fixture_plain_admit(id: u64) -> bool {
    let Ok(mut sessions) = registry().lock() else { return false; };
    let Some(entry) = sessions.get_mut(&id) else { return false; };
    if !entry.plain_requested || entry.plain_admitted || entry.plain_done { return false; }
    let Some(plain) = entry.plain.as_mut() else { return false; };
    if plain.frame_admitted().is_err() { plain.transport_failed(); return false; }
    entry.plain_admitted = true; true
}
/// -1 = invalid/failed, 0 = fragment accepted but message incomplete, 1 = complete.
/// This is a fixed fixture ABI, not a production transport API.
#[no_mangle]
pub unsafe extern "C" fn starling_fixture_plain_receive(id: u64, input: *const u8, len: usize) -> i32 {
    if input.is_null() || len == 0 || len > 128 { return -1; }
    let Ok(mut sessions) = registry().lock() else { return -1; };
    let Some(entry) = sessions.get_mut(&id) else { return -1; };
    let Some(plain) = entry.plain.as_mut() else { return -1; };
    if !entry.plain_admitted || entry.plain_done { plain.transport_failed(); return -1; }
    let frame = unsafe { slice::from_raw_parts(input, len) };
    if plain.receive_frame(Channel::Reliable, frame, Instant::now()).is_err() { return -1; }
    match plain.next_packets() {
        Ok(None) => 0,
        Ok(Some((Channel::Reliable, packets))) => {
            let mut expected = vec![0x55];
            expected.extend(1u8..200);
            if packets == vec![expected] { entry.plain_done = true; 1 }
            else { plain.transport_failed(); -1 }
        },
        _ => { plain.transport_failed(); -1 }
    }
}
#[no_mangle]
pub extern "C" fn starling_fixture_session_close(id: u64) {
    if let Ok(mut sessions) = registry().lock() {
        if let Some(mut entry) = sessions.remove(&id) {
            if let Some(mut session) = entry.session.take() { session.close(); }
            if let Some(mut plain) = entry.plain.take() { plain.close(); }
        }
    }
}

#[cfg(all(test, not(feature = "fixture-compression")))]
mod tests {
    use super::*;
    #[test]
    fn fixture_enforces_order_one_use_and_close() {
        let id = starling_fixture_session_open(); assert_ne!(id,0);
        let mut buffer = [0u8;128];
        let len = unsafe { starling_fixture_session_request(id, buffer.as_mut_ptr(), buffer.len()) };
        assert_eq!(&buffer[..len as usize], &[0,6,0xc1,1,0,0,8,0xb1]);
        assert_eq!(unsafe { starling_fixture_session_request(id, buffer.as_mut_ptr(),buffer.len()) },-1);
        assert!(starling_fixture_session_admit(id)); assert!(!starling_fixture_session_admit(id));
        let reply = [0,12,0x8f,1,0,2,0xff,0xff,1,5,0,0,0x80,0x3f];
        assert!(unsafe { starling_fixture_session_receive(id,reply.as_ptr(),reply.len()) });
        assert!(!unsafe { starling_fixture_session_receive(id,reply.as_ptr(),reply.len()) });
        let len = unsafe { starling_fixture_plain_request(id,buffer.as_mut_ptr(),buffer.len()) };
        assert_eq!(&buffer[..len as usize], &[0,0xff,2,0x55,1]);
        assert!(starling_fixture_plain_admit(id));
        let mut packet = vec![0x55]; packet.extend(1u8..200);
        let batch = settings_session::plain_batch::encode_nethernet(&[&packet], settings_session::plain_batch::Limits::new(1024,8).unwrap()).unwrap();
        let frames = session::framing::encode(&batch, Limits::new(128,1024,Duration::from_secs(10)).unwrap(),true).unwrap();
        assert_eq!(frames.len(),2); assert_eq!((frames[0][0],frames[1][0]),(1,0));
        assert_eq!(unsafe { starling_fixture_plain_receive(id,frames[0].as_ptr(),frames[0].len()) }, 0);
        assert_eq!(unsafe { starling_fixture_plain_receive(id,frames[1].as_ptr(),frames[1].len()) }, 1);
        assert_eq!(unsafe { starling_fixture_plain_receive(id,frames[1].as_ptr(),frames[1].len()) }, -1);
        starling_fixture_session_close(id); assert!(!starling_fixture_session_admit(id));
    }
    #[test]
    fn bad_plain_fragment_countdown_poisoned() {
        let id = starling_fixture_session_open(); assert_ne!(id,0);
        let mut buffer = [0u8;128];
        assert!(unsafe { starling_fixture_session_request(id,buffer.as_mut_ptr(),buffer.len()) } > 0);
        assert!(starling_fixture_session_admit(id));
        let reply = [0,12,0x8f,1,0,2,0xff,0xff,1,5,0,0,0x80,0x3f];
        assert!(unsafe { starling_fixture_session_receive(id,reply.as_ptr(),reply.len()) });
        assert!(unsafe { starling_fixture_plain_request(id,buffer.as_mut_ptr(),buffer.len()) } > 0);
        assert!(starling_fixture_plain_admit(id));
        let first = [1,0xff];
        assert_eq!(unsafe { starling_fixture_plain_receive(id,first.as_ptr(),first.len()) }, 0);
        assert_eq!(unsafe { starling_fixture_plain_receive(id,first.as_ptr(),first.len()) }, -1);
        assert_eq!(unsafe { starling_fixture_plain_receive(id,[0,1].as_ptr(),2) }, -1);
        starling_fixture_session_close(id);
    }
    #[test]
    fn malformed_input_poisoned_and_handle_removed() {
        let id = starling_fixture_session_open(); let mut buffer=[0u8;128];
        assert!(unsafe { starling_fixture_session_request(id, buffer.as_mut_ptr(),buffer.len()) } > 0);
        assert!(starling_fixture_session_admit(id));
        assert!(!unsafe { starling_fixture_session_receive(id, [0,0xfe,0].as_ptr(),3) });
        starling_fixture_session_close(id);
    }
}
