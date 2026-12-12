//! An editable packet document. Unknown packets retain an exact byte fallback.
//! Currently only CustomClickAction exposes typed fields and NBT; other packet
//! schemas need to be added before this becomes a complete packet editor.
use sunrise_core::nbt::Tag;
use sunrise_protocol::{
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
    pub fn decode(state: State, body: Vec<u8>) -> sunrise_protocol::Result<Self> {
        let mut reader = Reader::new(&body);
        let id = reader.varint()?;
        let payload = reader.rest();
        let click = match state {
            State::Configuration
                if id == sunrise_protocol::ids::configuration::serverbound::CUSTOM_CLICK_ACTION =>
            {
                match configuration::Serverbound::decode(id, payload) {
                    Ok(configuration::Serverbound::CustomClickAction(value)) => Some(value),
                    _ => None,
                }
            }
            State::Play if id == sunrise_protocol::ids::play::serverbound::CUSTOM_CLICK_ACTION => {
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
    pub fn encode(&self) -> sunrise_protocol::Result<Vec<u8>> {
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
                return Err(sunrise_protocol::Error::new(
                    "NBT End cannot be a present payload",
                ));
            }
            let bytes = sunrise_core::nbt::write_network(tag, sunrise_core::nbt::Limits::network())
                .map_err(|e| sunrise_protocol::Error::new(format!("NBT: {e}")))?;
            if bytes.len() > 65536 {
                return Err(sunrise_protocol::Error::new(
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
