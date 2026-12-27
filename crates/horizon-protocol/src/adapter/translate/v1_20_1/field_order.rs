//! Independently checked 763 → 764 primitive field layout changes.
//! These conversions do not admit the candidate protocol to a live transport.
use super::finish;
use crate::{
    Result,
    buf::{Reader, Writer},
};

/// 763 has two separate i32 fields, x then z. 764's packed chunk position
/// has z in the high word and x in the low word (wire order z then x).
pub(super) fn unload_chunk(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let x = r.i32()?;
    let z = r.i32()?;
    finish(&r)?;
    let mut w = Writer::new();
    w.i32(z);
    w.i32(x);
    Ok(w.data)
}

/// The display slot is a signed byte in 763, but a VarInt in 764 and
/// the pinned codec. Preserve sign, rather than reinterpret as an unsigned byte.
pub(super) fn scoreboard_display_objective(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(payload);
    let slot = i32::from(r.i8()?);
    let objective = r.string(32767)?;
    finish(&r)?;
    let mut w = Writer::new();
    w.varint(slot);
    w.string(&objective);
    Ok(w.data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        State,
        adapter::{ServerVersion, Session},
        ids::play::clientbound as cb,
        packets::play::{Clientbound, ForgetLevelChunk, SetDisplayObjective},
    };

    #[test]
    fn forget_chunk_reorders_signed_coordinates() {
        let x = 0x0102_0304;
        let z = -3;
        let old = [1, 2, 3, 4, 255, 255, 255, 253];
        let new = [255, 255, 255, 253, 1, 2, 3, 4];
        assert_eq!(unload_chunk(&old).unwrap(), new);
        assert_eq!(
            Clientbound::decode(cb::FORGET_LEVEL_CHUNK, &new).unwrap(),
            Clientbound::ForgetLevelChunk(ForgetLevelChunk { pos: [x, z] }),
        );
        for [x, z] in [[i32::MIN, i32::MAX], [i32::MAX, i32::MIN], [0, 0], [-9, 42]] {
            let mut input = Writer::new();
            input.i32(x);
            input.i32(z);
            let translated = unload_chunk(&input.data).unwrap();
            assert_eq!(
                Clientbound::decode(cb::FORGET_LEVEL_CHUNK, &translated).unwrap(),
                Clientbound::ForgetLevelChunk(ForgetLevelChunk { pos: [x, z] }),
            );
        }
    }

    #[test]
    fn forget_chunk_rejects_truncated_and_trailing() {
        for len in 0..8 {
            assert!(unload_chunk(&[0; 8][..len]).is_err());
        }
        assert!(unload_chunk(&[0; 9]).is_err());
    }

    #[test]
    fn display_objective_widens_signed_positions() {
        assert_eq!(
            scoreboard_display_objective(&[18, 4, b'k', b'i', b'l', b'l']).unwrap(),
            [18, 4, b'k', b'i', b'l', b'l'],
        );
        // A negative slot is a wire-shape test only, not a valid gameplay slot.
        assert_eq!(
            scoreboard_display_objective(&[0xff, 0]).unwrap(),
            [0xff, 0xff, 0xff, 0xff, 0x0f, 0],
        );
        // Check the signed-byte domain across both empty and non-ASCII names.
        for slot in i8::MIN..=i8::MAX {
            for objective in ["", "очки"] {
                let mut input = Writer::new();
                input.i8(slot);
                input.string(objective);
                let translated = scoreboard_display_objective(&input.data).unwrap();
                assert_eq!(
                    Clientbound::decode(cb::SET_DISPLAY_OBJECTIVE, &translated).unwrap(),
                    Clientbound::SetDisplayObjective(SetDisplayObjective {
                        slot: i32::from(slot),
                        objective: objective.into(),
                    }),
                );
            }
        }
    }

    #[test]
    fn display_objective_rejects_truncated_and_trailing() {
        for payload in [&[][..], &[1], &[1, 1], &[1, 2, b'x'], &[1, 0, 0], &[1, 0x80]] {
            assert!(scoreboard_display_objective(payload).is_err());
        }
    }

    #[test]
    fn legacy_ids_and_complete_translation_pipeline_match_native_codec() {
        let v = ServerVersion::V1_20_1;
        assert!(!v.transport_admitted());
        let session = Session::fixture_763();
        let modern = Session::new(ServerVersion::V1_20_2);
        for (old_id, new_id, pinned_id, source, expected) in [
            (30, 31, cb::FORGET_LEVEL_CHUNK, &[1, 2, 3, 4, 0, 0, 0, 5][..], &[0, 0, 0, 5, 1, 2, 3, 4][..]),
            (81, 83, cb::SET_DISPLAY_OBJECTIVE, &[0xff, 0][..], &[0xff, 0xff, 0xff, 0xff, 0x0f, 0][..]),
        ] {
            assert_eq!(v.clientbound_id(State::Play, old_id), Some(pinned_id));
            assert_eq!(ServerVersion::V1_20_2.clientbound_id(State::Play, new_id), Some(pinned_id));
            assert_eq!(
                crate::adapter::translate::clientbound(&session, State::Play, pinned_id, source).unwrap(),
                Some((pinned_id, Some(expected.to_vec()))),
            );
            // Later steps leave the genuine 764 layout alone.
            assert_eq!(
                crate::adapter::translate::clientbound(&modern, State::Play, pinned_id, expected).unwrap(),
                Some((pinned_id, None)),
            );
        }
    }
}
