//! Test-app-only C ABI. Never use with untrusted pointers or player data.
//! Android JNI owns and bounds the input/output memory before calling this.
#[path = "framing.rs"] mod framing;
#[path = "../bedrock-transport/src/settings.rs"] mod settings;
#[cfg(not(feature = "fixture-compression"))]
#[path = "settings_session.rs"] mod settings_session;
#[cfg(feature = "fixture-compression")]
use crate::settings_session;
#[path = "fixture_session_ffi.rs"] mod fixture_session_ffi;
use std::{slice, time::Duration};

/// Writes a big-endian u32 length followed by bytes for each frame. Returns
/// byte count or -1. Pointers must identify valid, non-overlapping memory for
/// the declared lengths. The JNI test shim enforces those preconditions.
#[no_mangle]
pub unsafe extern "C" fn starling_fixture_encode(
    input: *const u8, len: usize, frame: usize, message: usize, reliable: bool,
    output: *mut u8, capacity: usize,
) -> isize {
    if input.is_null() || output.is_null() || len > 4096 || capacity > 8192 { return -1; }
    let limits = match framing::Limits::new(frame, message, Duration::from_secs(10)) { Ok(x) => x, Err(_) => return -1 };
    let payload = unsafe { slice::from_raw_parts(input, len) };
    let frames = match framing::encode(payload, limits, reliable) { Ok(x) => x, Err(_) => return -1 };
    let total = match frames.iter().try_fold(0usize, |n, f| n.checked_add(4)?.checked_add(f.len())) { Some(x) if x <= capacity => x, _ => return -1 };
    let dst = unsafe { slice::from_raw_parts_mut(output, capacity) };
    let mut at = 0;
    for f in frames {
        dst[at..at+4].copy_from_slice(&(f.len() as u32).to_be_bytes()); at += 4;
        dst[at..at+f.len()].copy_from_slice(&f); at += f.len();
    }
    total as isize
}

/// Tests only one fixed synthetic exchange; pointers must be valid for their lengths.
#[no_mangle]
pub unsafe extern "C" fn starling_fixture_settings(
    request: *const u8, request_len: usize, response: *const u8, response_len: usize,
) -> bool {
    if request.is_null() || response.is_null() || request_len > 64 || response_len > 64 { return false; }
    let req = unsafe { slice::from_raw_parts(request, request_len) };
    let resp = unsafe { slice::from_raw_parts(response, response_len) };
    let expected = settings::request_network_settings_nethernet(2225);
    if req != &*expected { return false; }
    let Ok(settings::SettingsResponse::Settings(s)) = settings::parse_settings_response_nethernet(resp) else { return false; };
    #[cfg(not(feature = "fixture-compression"))]
    if s.compression_threshold != 512 || s.compression_algorithm != 65535 { return false; }
    #[cfg(feature = "fixture-compression")]
    if s.compression_threshold != 32 || s.compression_algorithm != 0 { return false; }
    if !s.client_throttle_enabled || s.client_throttle_threshold != 5 || s.client_throttle_scalar != 1.0 { return false; }
    // Isolated synthetic session only. This call asserts no real trust.
    let run = || -> Option<()> {
        use settings_session::{session::{self, Channel}, Phase};
        use session::framing::{self, Limits};
        let limits = Limits::new(128, 1024, Duration::from_secs(10)).ok()?;
        let queues = session::QueueLimits::new(8, 2048, 8, 2048).ok()?;
        let mut transport = session::Session::new(limits, queues);
        transport.activate_after_external_verification().ok()?;
        let mut session = settings_session::SettingsSession::new(transport);
        let now = std::time::Instant::now();
        session.begin(2225, now).ok()?;
        let frame = &session.next_frame().ok()??.bytes;
        if frame.first() != Some(&0) || &frame[1..] != req { return None; }
        session.frame_admitted().ok()?;
        for frame in framing::encode(resp, limits, true).ok()? { session.receive_frame(Channel::Reliable, &frame, now).ok()?; }
        if session.phase() != Phase::Ready { return None; }
        #[cfg(not(feature = "fixture-compression"))]
        let mut plain = session.into_plain(settings_session::plain_batch::Limits::new(1024,8).ok()?).ok()?;
        #[cfg(feature = "fixture-compression")]
        let mut plain = crate::BatchSession::from_settings(session,1024,1024,8).ok()?;
        plain.send_packets(Channel::Reliable, &[&[0x55,1]]).ok()?;
        let frame = plain.next_frame().ok()??.bytes.clone();
        plain.frame_admitted().ok()?;
        plain.receive_frame(Channel::Reliable, &frame, now).ok()?;
        let (channel, packets) = plain.next_packets().ok()??;
        if channel != Channel::Reliable || packets != vec![vec![0x55,1]] { return None; }
        Some(())
    };
    run().is_some()
}

#[cfg(all(test, not(feature = "fixture-compression")))]
mod tests {
    use super::*;
    #[test]
    fn ffi_settings_checks_synthetic_request_and_response() {
        let request = [6,0xc1,1,0,0,8,0xb1];
        let response = [12,0x8f,1,0,2,0xff,0xff,1,5,0,0,0x80,0x3f];
        assert!(unsafe { starling_fixture_settings(request.as_ptr(),request.len(),response.as_ptr(),response.len()) });
        assert!(!unsafe { starling_fixture_settings(request.as_ptr(),request.len(),response.as_ptr(),response.len()-1) });
        assert!(!unsafe { starling_fixture_settings(std::ptr::null(),0,response.as_ptr(),response.len()) });
    }
    #[test]
    fn bounded_ffi_encodes_and_rejects_small_output() {
        let input = [8,7,6]; let mut output = [0u8; 8];
        let n = unsafe { starling_fixture_encode(input.as_ptr(), 3, 128, 1024, false, output.as_mut_ptr(), output.len()) };
        assert_eq!(n, 8); assert_eq!(output, [0,0,0,4,0,8,7,6]);
        let n = unsafe { starling_fixture_encode(input.as_ptr(), 3, 128, 1024, false, output.as_mut_ptr(), 7) };
        assert_eq!(n, -1);
        assert_eq!(unsafe { starling_fixture_encode(std::ptr::null(), 0, 128, 1024, false, output.as_mut_ptr(), 8) }, -1);
    }
}
