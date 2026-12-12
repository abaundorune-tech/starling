//! Classification for the planned outbound verification mode.
//!
//! IDs are interpreted in their protocol state, never globally: the same ID
//! means different packets during handshake, login, configuration and play.
//! Classification alone does not install an interceptor or retain packets.
use horizon_protocol::{State, ids};

/// How a serverbound packet is treated when verification is enabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Record if requested, but send without waiting for a decision.
    Pass,
    /// Retain for the player's send / reject / edit decision.
    Ask,
}

/// Hybrid policy. The optional movement gate does not hold keepalive/pong
/// responses: delaying those can disconnect an otherwise active session.
/// Unknown packets are gated, not silently sent.
pub fn classify(state: State, id: i32, gate_movement: bool) -> Decision {
    use ids::play::serverbound as play;
    match state {
        State::Configuration
            if matches!(
                id,
                ids::configuration::serverbound::KEEP_ALIVE | ids::configuration::serverbound::PONG
            ) =>
        {
            Decision::Pass
        }
        State::Play if matches!(id, play::KEEP_ALIVE | play::PONG) => Decision::Pass,
        State::Play
            if !gate_movement
                && matches!(
                    id,
                    play::MOVE_PLAYER_POS
                        | play::MOVE_PLAYER_POS_ROT
                        | play::MOVE_PLAYER_ROT
                        | play::MOVE_PLAYER_STATUS_ONLY
                        | play::MOVE_VEHICLE
                        | play::PLAYER_INPUT
                        | play::PADDLE_BOAT
                        | play::CLIENT_TICK_END
                ) =>
        {
            Decision::Pass
        }
        _ => Decision::Ask,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn movement_is_optional_and_keepalive_is_never_delayed() {
        use ids::play::serverbound as play;
        for id in [
            play::MOVE_PLAYER_POS,
            play::MOVE_PLAYER_POS_ROT,
            play::MOVE_PLAYER_ROT,
            play::MOVE_PLAYER_STATUS_ONLY,
            play::MOVE_VEHICLE,
            play::PLAYER_INPUT,
            play::PADDLE_BOAT,
            play::CLIENT_TICK_END,
        ] {
            assert_eq!(classify(State::Play, id, false), Decision::Pass);
            assert_eq!(classify(State::Play, id, true), Decision::Ask);
        }
        for flag in [false, true] {
            assert_eq!(
                classify(State::Play, play::KEEP_ALIVE, flag),
                Decision::Pass
            );
            assert_eq!(classify(State::Play, play::PONG, flag), Decision::Pass);
            assert_eq!(
                classify(
                    State::Configuration,
                    ids::configuration::serverbound::KEEP_ALIVE,
                    flag
                ),
                Decision::Pass
            );
            assert_eq!(
                classify(
                    State::Configuration,
                    ids::configuration::serverbound::PONG,
                    flag
                ),
                Decision::Pass
            );
            for id in [
                play::CHAT,
                play::CHAT_COMMAND,
                play::CONTAINER_CLICK,
                play::INTERACT,
                play::CUSTOM_PAYLOAD,
                play::SET_CREATIVE_MODE_SLOT,
                play::EDIT_BOOK,
                i32::MAX,
            ] {
                assert_eq!(classify(State::Play, id, flag), Decision::Ask);
            }
        }
    }
    #[test]
    fn same_id_in_a_different_state_is_not_accidentally_passed() {
        let id = ids::configuration::serverbound::KEEP_ALIVE;
        assert_eq!(classify(State::Login, id, false), Decision::Ask);
        assert_eq!(classify(State::Handshake, id, false), Decision::Ask);
        assert_eq!(classify(State::Configuration, id, false), Decision::Pass);
    }
}
