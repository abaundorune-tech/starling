#!/usr/bin/env python3
"""Run lightweight tests against the actual multiaccount policy functions with rustc.

The small account types below substitute for the rest of the game; they are not network or GPU
integration tests. This runs before the Android build, without building a desktop game binary.
"""
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[2]


def function(path, name):
    text = (root / path).read_text()
    start = text.index('fn ' + name + '(')
    brace = text.index('{', start)
    depth = 1
    end = brace + 1
    while depth:
        if text[end] == '{':
            depth += 1
        elif text[end] == '}':
            depth -= 1
        end += 1
    return text[start:end]


functions = [
    ('crates/starling-account/src/profiles.rs', 'valid_offline_name'),
    ('crates/horizon-client/src/game/interface/multiaccount.rs', 'available_profiles'),
    ('crates/horizon-client/src/game/runtime/split/helper.rs', 'options_directory'),
    ('crates/horizon-client/src/game/runtime/split/helpers.rs', 'duplicate_identity'),
    ('crates/horizon-client/src/game/world/world_update.rs', 'frame_meshing'),
    ('crates/horizon-client/src/game/runtime/split/leader.rs', 'logical_serial'),
    ('crates/horizon-client/src/game/runtime/split/leader.rs', 'session_alive'),
    ('crates/horizon-client/src/game/runtime/split/leader.rs', 'same_route'),
    ('crates/horizon-client/src/game/runtime/split/leader.rs', 'selected_route'),
    ('crates/horizon-client/src/game/interface/multiaccount.rs', 'valid_address'),
]
code = '''
mod starling_account {
    #[derive(Clone)]
    pub struct Account { pub key: String }
    #[derive(Clone)]
    pub enum Player { Account(Account), Offline(String) }
    impl Player {
        pub fn key(&self) -> String {
            match self { Self::Account(a) => a.key.clone(), Self::Offline(n) => format!("offline:{n}") }
        }
    }
    pub struct Accounts { pub accounts: Vec<Account>, pub offline: Vec<String> }
    impl Accounts {
        pub fn players(&self) -> Vec<Player> {
            self.accounts.iter().cloned().map(Player::Account)
                .chain(self.offline.iter().cloned().map(Player::Offline)).collect()
        }
    }
'''
code += '    pub ' + function(*functions[0]) + '\n}\n'
code += '\nmod horizon_client { pub mod net { pub const FRIEND: &str = "friend:"; } }\n'
code += '\nmod horizon_protocol { pub mod servers {\n'
code += 'pub ' + function('crates/horizon-protocol/src/servers.rs', 'parse_address') + '\n'
code += function('crates/horizon-protocol/src/servers.rs', 'parse_port') + '\n} }\n'
code += '\n'.join(function(*item) for item in functions[1:])
code += "\n#[derive(Clone, Copy, Debug, PartialEq)] struct Keys { analog: Option<[f32; 2]>, forward: bool, jump: bool }\n"
code += function('crates/horizon-client/src/game/network/remote/mod.rs', 'clone_server_keys') + "\n"
code += '''
#[test]
fn clone_movement_matches_the_server_stick_mode() {
    let keys = Keys { analog: Some([0.2, 0.8]), forward: true, jump: true };
    let quantized = clone_server_keys(keys, true);
    assert_eq!(quantized.analog, None);
    assert!(quantized.forward && quantized.jump);
    assert_eq!(clone_server_keys(keys, false), keys);
}
#[test]
fn visible_profiles_and_validation() {
    let accounts = starling_account::Accounts {
        accounts: vec![starling_account::Account { key: "online123".into() }],
        offline: vec!["Leader".into(), "Guest_2".into(), "../bad".into()],
    };
    let keys: Vec<_> = available_profiles(&accounts, Some("offline:Leader"))
        .iter().map(|p| p.key()).collect();
    assert_eq!(keys, ["online123", "offline:Guest_2"]);
    assert!(!available_profiles(&accounts, Some("online123")).iter().any(|p| p.key() == "online123"));
    assert!(!available_profiles(&accounts, None).iter().any(|p| p.key() == "offline:../bad"));
}
#[test]
fn options_paths_and_duplicate_identities() {
    assert_eq!(options_directory("abc123").as_deref(), Some("abc123"));
    assert_eq!(options_directory("offline:Guest_2").as_deref(), Some("offline_Guest_2"));
    for key in ["", "../x", "offline:../x", "offline:", "offline:x/y", "offline:x\\\\y", "offline:abcdefghijklmnopq", "offline_Guest_2"] {
        assert_eq!(options_directory(key), None);
    }
    assert!(duplicate_identity((1, "Alice"), (1, "Bob")));
    assert!(duplicate_identity((1, "Alice"), (2, "alice")));
    assert!(!duplicate_identity((1, "Alice"), (2, "Bob")));
}
#[test]
fn transfer_and_server_choices_are_independent() {
    assert_eq!(logical_serial(Some(7), false, None), Some(7));
    assert_eq!(logical_serial(None, true, Some(7)), Some(7));
    assert_eq!(logical_serial(Some(8), false, Some(7)), Some(7));
    assert_eq!(logical_serial(None, false, Some(7)), None);
    assert_eq!(logical_serial(Some(9), false, None), Some(9));
    assert!(session_alive(true, false, false, false, true));
    assert!(session_alive(false, true, false, false, true));
    assert!(!session_alive(false, false, false, false, true));
    assert!(!session_alive(true, false, true, false, true));
    assert_eq!(selected_route(Some("hub"), Some("backend")).as_deref(), Some("hub"));
    assert_eq!(selected_route(None, Some("backend")).as_deref(), Some("backend"));
    assert!(same_route(Some("hub"), Some("hub")));
    assert!(!same_route(Some("hub"), Some("backend")));
    assert!(!same_route(None, None));
}
#[test]
fn addresses_are_validated() {
    for valid in ["example.org", "example.org:25566", "[::1]:25565"] { assert!(valid_address(valid)); }
    for invalid in ["", "bad host", "host:notaport", "host\\n", "friend:"] { assert!(!valid_address(invalid)); }
    assert!(!valid_address(&"a".repeat(256)));
}
#[test]
fn meshing_recovers_after_repeated_handoffs() {
    let mut mesh = true;
    for _ in 0..2 {
        mesh = frame_meshing(mesh, true, false);
        assert!(!mesh);
        mesh = frame_meshing(mesh, false, true);
        assert!(mesh);
    }
    assert!(!frame_meshing(false, false, false));
}
'''
with tempfile.TemporaryDirectory() as directory:
    path = Path(directory)
    (path / 'tests.rs').write_text(code)
    subprocess.run(['rustc', '--edition=2024', '--test', str(path / 'tests.rs'), '-o', str(path / 'tests')], check=True)
    subprocess.run([str(path / 'tests')], check=True)
    leader = (root / 'crates/horizon-client/src/game/runtime/split/leader.rs').read_text()
    (path / 'leader.rs').write_text(leader.replace('pub(super)', 'pub(crate)'))
    subprocess.run(['rustc', '--edition=2024', '--test', str(path / 'leader.rs'), '-o', str(path / 'leader-tests')], check=True)
    subprocess.run([str(path / 'leader-tests')], check=True)
    bot = (root / 'crates/horizon-client/src/game/runtime/split/bot.rs').read_text()
    (path / 'bot.rs').write_text(bot.replace('pub(super)', 'pub(crate)'))
    subprocess.run(['rustc', '--edition=2024', '--test', str(path / 'bot.rs'), '-o', str(path / 'bot-tests')], check=True)
    subprocess.run([str(path / 'bot-tests')], check=True)
