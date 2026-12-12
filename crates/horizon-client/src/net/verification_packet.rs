//! An editable packet document. Unknown packets retain an exact byte fallback.
//! Currently only CustomClickAction exposes typed fields and NBT; other packet
//! schemas need to be added before this becomes a complete packet editor.
use horizon_core::nbt::Tag;
use horizon_protocol::{
    State,
    buf::Reader,
    packets::{configuration, play},
};

pub struct PacketDocument {
    state: State,
    id: i32,
    original: Vec<u8>,
    click: Option<configuration::CustomClickAction>,
    dirty: bool,
}

impl PacketDocument {
    /// Decode only schemas that are known with certainty for this state.
    /// Malformed known bodies remain available as opaque bytes.
    pub fn decode(state: State, body: Vec<u8>) -> horizon_protocol::Result<Self> {
        let mut reader = Reader::new(&body);
        let id = reader.varint()?;
        let payload = reader.rest();
        let click = match state {
            State::Configuration
                if id == horizon_protocol::ids::configuration::serverbound::CUSTOM_CLICK_ACTION =>
            {
                match configuration::Serverbound::decode(id, payload) {
                    Ok(configuration::Serverbound::CustomClickAction(value)) => Some(value),
                    _ => None,
                }
            }
            State::Play if id == horizon_protocol::ids::play::serverbound::CUSTOM_CLICK_ACTION => {
                match play::Serverbound::decode(id, payload) {
                    Ok(play::Serverbound::CustomClickAction(value)) => Some(value),
                    _ => None,
                }
            }
            _ => None,
        };
        Ok(Self {
            state,
            id,
            original: body,
            click,
            dirty: false,
        })
    }
    pub fn id(&self) -> i32 {
        self.id
    }
    pub fn state(&self) -> State {
        self.state
    }
    pub fn custom_click(&self) -> Option<&configuration::CustomClickAction> {
        self.click.as_ref()
    }
    pub fn custom_click_payload(&self) -> Option<&Tag> {
        self.click.as_ref()?.payload.as_ref()
    }
    /// Ask for mutable typed data only after the user chooses to edit it.
    pub fn custom_click_mut(&mut self) -> Option<&mut configuration::CustomClickAction> {
        if self.click.is_some() {
            self.dirty = true;
        }
        self.click.as_mut()
    }
    /// Return original bytes exactly unless a typed field has been changed.
    pub fn encode(&self) -> horizon_protocol::Result<Vec<u8>> {
        if !self.dirty {
            return Ok(self.original.clone());
        }
        let click = self
            .click
            .as_ref()
            .expect("only typed edits mark dirty")
            .clone();
        // Writer::nbt falls back to End for an invalid tag. Never silently send
        // that fallback when the user meant to send an edited NBT tree.
        if let Some(tag) = &click.payload {
            if matches!(tag, Tag::End) {
                return Err(horizon_protocol::Error::new(
                    "NBT End cannot be a present payload",
                ));
            }
            let bytes = horizon_core::nbt::write_network(tag, horizon_core::nbt::Limits::network())
                .map_err(|e| horizon_protocol::Error::new(format!("NBT: {e}")))?;
            if bytes.len() > 65536 {
                return Err(horizon_protocol::Error::new(
                    "custom click NBT exceeds 65536 bytes",
                ));
            }
        }
        let body = match self.state {
            State::Configuration => {
                configuration::Serverbound::CustomClickAction(click).try_encode()?
            }
            State::Play => play::Serverbound::CustomClickAction(click).try_encode()?,
            _ => unreachable!("only configuration and play have custom click packets"),
        };
        // Validate identifier, size limits and complete consumption too.
        let mut reader = Reader::new(&body);
        let id = reader.varint()?;
        let payload = reader.rest();
        match self.state {
            State::Configuration => {
                configuration::Serverbound::decode(id, payload)?;
            }
            State::Play => {
                play::Serverbound::decode(id, payload)?;
            }
            _ => unreachable!(),
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::nbt::JavaString;
    #[test]
    fn nbt_click_roundtrips_and_edits_in_both_protocol_states() {
        for state in [State::Configuration, State::Play] {
            let click = configuration::CustomClickAction {
                id: "example:action".into(),
                payload: Some(Tag::compound([(
                    "key",
                    Tag::String(JavaString(vec![0xd800])),
                )])),
            };
            let body = match state {
                State::Configuration => configuration::Serverbound::CustomClickAction(click)
                    .try_encode()
                    .unwrap(),
                State::Play => play::Serverbound::CustomClickAction(click)
                    .try_encode()
                    .unwrap(),
                _ => unreachable!(),
            };
            let mut doc = PacketDocument::decode(state, body.clone()).unwrap();
            assert_eq!(doc.encode().unwrap(), body);
            let tag = doc.custom_click_mut().unwrap().payload.as_mut().unwrap();
            super::super::verification_nbt::replace_scalar(
                tag,
                &[super::super::verification_nbt::Step::Key("key".into())],
                Tag::String("edited".into()),
            )
            .unwrap();
            let updated = doc.encode().unwrap();
            let doc = PacketDocument::decode(state, updated).unwrap();
            assert_eq!(
                doc.custom_click_payload().unwrap().get("key"),
                Some(&Tag::String("edited".into()))
            );
        }
    }
    #[test]
    fn invalid_edits_do_not_silently_encode_as_empty_nbt() {
        let click = configuration::CustomClickAction {
            id: "example:ok".into(),
            payload: None,
        };
        let original = play::Serverbound::CustomClickAction(click).encode();
        let mut doc = PacketDocument::decode(State::Play, original).unwrap();
        doc.custom_click_mut().unwrap().payload = Some(Tag::ByteArray(vec![0; 70_000]));
        assert!(doc.encode().is_err());
        let click = doc.custom_click_mut().unwrap();
        click.payload = None;
        click.id = "invalid identifier!".into();
        assert!(doc.encode().is_err());
    }
    #[test]
    fn unknown_and_malformed_known_bodies_are_preserved() {
        let unknown = vec![127, 1, 2, 3];
        let mut doc = PacketDocument::decode(State::Play, unknown.clone()).unwrap();
        assert!(doc.custom_click_mut().is_none());
        assert_eq!(doc.encode().unwrap(), unknown);
        let malformed = vec![
            horizon_protocol::ids::play::serverbound::CUSTOM_CLICK_ACTION as u8,
            255,
        ];
        let doc = PacketDocument::decode(State::Play, malformed.clone()).unwrap();
        assert!(doc.custom_click().is_none());
        assert_eq!(doc.encode().unwrap(), malformed);
    }
}
