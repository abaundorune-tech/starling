//! Disposable CI JNI fixture: a bounded registry of synthetic Rust sessions.
//! This ABI is NOT suitable for production, credentials, or untrusted callers.
#[path = "settings_session.rs"] mod settings_session;
use std::{collections::HashMap, slice, sync::{Mutex, OnceLock, atomic::{AtomicU64, Ordering}}, time::{Duration, Instant}};
use settings_session::{session::{self, framing::Limits, Channel}, Phase, SettingsSession};

struct Entry { session: SettingsSession, requested: bool, admitted: bool, ready: bool }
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
    sessions.insert(id, Entry { session, requested:false, admitted:false, ready:false }); id
}
/// Caller owns valid output memory for `capacity` bytes, non-overlapping all inputs.
#[no_mangle]
pub unsafe extern "C" fn starling_fixture_session_request(id: u64, output: *mut u8, capacity: usize) -> isize {
    if output.is_null() || capacity > 128 { return -1; }
    let Ok(mut sessions) = registry().lock() else { return -1; };
    let Some(entry) = sessions.get_mut(&id) else { return -1; };
    if entry.requested || entry.admitted || entry.ready { return -1; }
    let Ok(Some(frame)) = entry.session.next_frame() else { return -1; };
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
    if entry.session.frame_admitted().is_err() { entry.session.transport_failed(); return false; }
    entry.admitted = true; true
}
/// Caller owns a valid frame buffer for `len` bytes. No credentials or player data.
#[no_mangle]
pub unsafe extern "C" fn starling_fixture_session_receive(id: u64, input: *const u8, len: usize) -> bool {
    if input.is_null() || len == 0 || len > 128 { return false; }
    let Ok(mut sessions) = registry().lock() else { return false; };
    let Some(entry) = sessions.get_mut(&id) else { return false; };
    if !entry.admitted || entry.ready { entry.session.transport_failed(); return false; }
    let frame = unsafe { slice::from_raw_parts(input, len) };
    if entry.session.receive_frame(Channel::Reliable, frame, Instant::now()).is_err() { return false; }
    if entry.session.phase() != Phase::Ready { return false; }
    let Some(value) = entry.session.negotiated() else { return false; };
    if value.algorithm != settings_session::Algorithm::None || value.threshold != 512 { entry.session.transport_failed(); return false; }
    entry.ready = true; true
}
#[no_mangle]
pub extern "C" fn starling_fixture_session_close(id: u64) {
    if let Ok(mut sessions) = registry().lock() { if let Some(mut entry) = sessions.remove(&id) { entry.session.close(); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_enforces_order_one_use_and_close() {
        let id = starling_fixture_session_open(); assert_ne!(id,0);
        let mut buffer = [0u8;128];
        let len = unsafe { starling_fixture_session_request(id, buffer.as_mut_ptr(), buffer.len()) };
        assert_eq!(&buffer[..len as usize], &[0,0xfe,6,0xc1,1,0,0,8,0xb1]);
        assert_eq!(unsafe { starling_fixture_session_request(id, buffer.as_mut_ptr(),buffer.len()) },-1);
        assert!(starling_fixture_session_admit(id)); assert!(!starling_fixture_session_admit(id));
        let reply = [0,0xfe,12,0x8f,1,0,2,0xff,0xff,1,5,0,0,0x80,0x3f];
        assert!(unsafe { starling_fixture_session_receive(id,reply.as_ptr(),reply.len()) });
        assert!(!unsafe { starling_fixture_session_receive(id,reply.as_ptr(),reply.len()) });
        starling_fixture_session_close(id); assert!(!starling_fixture_session_admit(id));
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
