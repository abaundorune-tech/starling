extern crate self as horizon_protocol;
extern crate self as horizon_hooks;
extern crate self as log;
#[macro_export] macro_rules! debug { ($($t:tt)*) => {{} }; }
#[macro_export] macro_rules! warn { ($($t:tt)*) => {{} }; }
#[macro_export] macro_rules! error { ($($t:tt)*) => {{} }; }
#[macro_export] macro_rules! info { ($($t:tt)*) => {{} }; }
pub fn seat()->usize{0}
pub mod settings {pub trait Store {fn file(&self)->&'static str;fn owns(&self,key:&str)->bool;fn load(&self,k:&str,v:&str);fn save(&self,line:&mut dyn FnMut(&str,&str));fn is_default(&self)->bool;}}
pub const GAME_VERSION:&str="26.3";pub const PROTOCOL_VERSION:i32=777;
pub mod adapter {mod v26_2{pub const PROTOCOL: i32 = 776; pub const NAME: &str = "26.2";}
mod v26_1_2{pub const PROTOCOL: i32 = 775; pub const NAME: &str = "26.1.2";}
mod v1_21_11{pub const PROTOCOL: i32 = 774; pub const NAME: &str = "1.21.11";}
mod v1_21_10{pub const PROTOCOL: i32 = 773; pub const NAME: &str = "1.21.10";}
mod v1_21_8{pub const PROTOCOL: i32 = 772; pub const NAME: &str = "1.21.8";}
mod v1_21_6{pub const PROTOCOL: i32 = 771; pub const NAME: &str = "1.21.6";}
mod v1_21_5{pub const PROTOCOL: i32 = 770; pub const NAME: &str = "1.21.5";}
mod v1_21_4{pub const PROTOCOL: i32 = 769; pub const NAME: &str = "1.21.4";}
mod v1_21_3{pub const PROTOCOL: i32 = 768; pub const NAME: &str = "1.21.3";}
mod v1_21_1{pub const PROTOCOL: i32 = 767; pub const NAME: &str = "1.21.1";}
mod v1_20_6{pub const PROTOCOL: i32 = 766; pub const NAME: &str = "1.20.6";}
mod v1_20_3{pub const PROTOCOL: i32 = 765; pub const NAME: &str = "1.20.3";}
mod v1_20_2{pub const PROTOCOL: i32 = 764; pub const NAME: &str = "1.20.2";}
mod v1_20_1{pub const PROTOCOL:i32=763; pub const NAME:&str="1.20.1";}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ServerVersion {
    /// The pinned version ([`crate::PROTOCOL_VERSION`]): nothing to translate.
    #[default]
    Current,
    V26_2,
    /// 26.1, 26.1.1 and 26.1.2: one protocol.
    V26_1,
    V1_21_11,
    /// 1.21.9 and 1.21.10: one protocol.
    V1_21_10,
    /// 1.21.7 and 1.21.8: one protocol.
    V1_21_8,
    V1_21_6,
    V1_21_5,
    V1_21_4,
    /// 1.21.2 and 1.21.3: one protocol.
    V1_21_3,
    /// 1.21 and 1.21.1: one protocol.
    V1_21_1,
    /// 1.20.5 and 1.20.6: one protocol.
    V1_20_6,
    /// 1.20.3 and 1.20.4: one protocol.
    V1_20_3,
    V1_20_2,
    /// 1.20.1 (protocol 763): the oldest release this adapter translates. Unlike 1.20.2
    /// it has no configuration phase: login goes straight to play.
    V1_20_1,
}

impl ServerVersion {
    /// Newest first.
    pub const ALL: [Self; 15] = [
        Self::Current,
        Self::V26_2,
        Self::V26_1,
        Self::V1_21_11,
        Self::V1_21_10,
        Self::V1_21_8,
        Self::V1_21_6,
        Self::V1_21_5,
        Self::V1_21_4,
        Self::V1_21_3,
        Self::V1_21_1,
        Self::V1_20_6,
        Self::V1_20_3,
        Self::V1_20_2,
        Self::V1_20_1,
    ];

    /// Whether this is `other` or an older release: the translation steps from `other` up apply.
    pub fn at_most(self, other: Self) -> bool {
        let age = |v: Self| Self::ALL.iter().position(|&a| a == v).unwrap_or(0);
        age(self) >= age(other)
    }

    /// The protocol number its handshake states.
    pub fn protocol(self) -> i32 {
        match self {
            Self::Current => crate::PROTOCOL_VERSION,
            Self::V26_2 => v26_2::PROTOCOL,
            Self::V26_1 => v26_1_2::PROTOCOL,
            Self::V1_21_11 => v1_21_11::PROTOCOL,
            Self::V1_21_10 => v1_21_10::PROTOCOL,
            Self::V1_21_8 => v1_21_8::PROTOCOL,
            Self::V1_21_6 => v1_21_6::PROTOCOL,
            Self::V1_21_5 => v1_21_5::PROTOCOL,
            Self::V1_21_4 => v1_21_4::PROTOCOL,
            Self::V1_21_3 => v1_21_3::PROTOCOL,
            Self::V1_21_1 => v1_21_1::PROTOCOL,
            Self::V1_20_6 => v1_20_6::PROTOCOL,
            Self::V1_20_3 => v1_20_3::PROTOCOL,
            Self::V1_20_2 => v1_20_2::PROTOCOL,
            Self::V1_20_1 => v1_20_1::PROTOCOL,
        }
    }

    /// The release name, as a server list shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Current => crate::GAME_VERSION,
            Self::V26_2 => v26_2::NAME,
            Self::V26_1 => "26.1",
            Self::V1_21_11 => v1_21_11::NAME,
            Self::V1_21_10 => "1.21.10",
            Self::V1_21_8 => v1_21_8::NAME,
            Self::V1_21_6 => v1_21_6::NAME,
            Self::V1_21_5 => v1_21_5::NAME,
            Self::V1_21_4 => v1_21_4::NAME,
            Self::V1_21_3 => v1_21_3::NAME,
            Self::V1_21_1 => v1_21_1::NAME,
            Self::V1_20_6 => v1_20_6::NAME,
            Self::V1_20_3 => v1_20_3::NAME,
            Self::V1_20_2 => v1_20_2::NAME,
            Self::V1_20_1 => v1_20_1::NAME,
        }
    }

    /// The version a server's status reports by its protocol number.
    pub fn from_protocol(protocol: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.protocol() == protocol)
    }

 }
}
#[path="policy_selector.rs"] mod selector;
