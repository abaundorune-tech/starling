#![allow(dead_code)]
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug,PartialEq,Eq)] pub struct Error(&'static str);
struct Session;
#[derive(Clone,Copy,Debug,PartialEq,Eq)] enum State { Handshake,Status,Login,Configuration,Play }
mod packet_ids { pub mod play { pub mod clientbound { pub const LEVEL_CHUNK_WITH_LIGHT:i32=46; pub const LOGIN:i32=50; pub const RESPAWN:i32=84; }}}
mod translate {
use super::*;
fn check_payload(tag:u8,p:&[u8])->Result<Vec<u8>> { if p.is_empty(){return Err(Error("empty"))}; let mut out=vec![tag]; out.extend_from_slice(p); Ok(out) }
fn login(p:&[u8])->Result<Vec<u8>> {check_payload(50,p)}
fn respawn(p:&[u8])->Result<Vec<u8>> {check_payload(84,p)}
fn chunk(p:&[u8])->Result<Vec<u8>> {check_payload(46,p)}
pub(super) fn clientbound(
    _session: &Session,
    state: State,
    id: i32,
    payload: &[u8],
) -> Result<Option<Vec<u8>>> {
    if state != State::Play {
        return Ok(None);
    }
    use packet_ids::play::clientbound as cb;
    Ok(match id {
        cb::LOGIN => Some(login(payload)?),
        cb::RESPAWN => Some(respawn(payload)?),
        cb::LEVEL_CHUNK_WITH_LIGHT => Some(chunk(payload)?),
        _ => None,
    })
}
}
#[cfg(test)] mod tests {
use super::*; use translate::clientbound;
#[test] fn nonplay_all_ids_noop(){for s in [State::Handshake,State::Status,State::Login,State::Configuration]{for id in [46,50,84,255]{assert_eq!(clientbound(&Session,s,id,&[]),Ok(None))}}}
#[test] fn unknown_play_noop(){assert_eq!(clientbound(&Session,State::Play,77,&[]),Ok(None))}
#[test] fn login_routes(){assert_eq!(clientbound(&Session,State::Play,50,&[1]),Ok(Some(vec![50,1])))}
#[test] fn respawn_routes(){assert_eq!(clientbound(&Session,State::Play,84,&[2]),Ok(Some(vec![84,2])))}
#[test] fn chunk_routes(){assert_eq!(clientbound(&Session,State::Play,46,&[3]),Ok(Some(vec![46,3])))}
#[test] fn failure_propagates(){for id in [46,50,84]{assert_eq!(clientbound(&Session,State::Play,id,&[]),Err(Error("empty")))}}
}
