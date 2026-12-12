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


# Check the policy is actually wired into frame preparation and focus handling. The separate
# resource/display-dependent frame test exercises the resulting Frame itself.
render = function('crates/horizon-client/src/game.rs', 'render_with')
assert 'preview_frame_overlays(preview)' in render
assert 'if draw_interface {' in render and 'HudBatch::new(size, self.settings.gui_scale_inputs())' in render
assert 'if draw_interface && debug_crosshair_drawn(' in render
assert 'if title || preview {' in render
assert 'if blur_menus { self.menu_blur() } else { None }' in render
assert 'if blur_menus {' in render and '(false, false)' in render
assert 'hud.patches.append(&mut self.map_patches)' in render
assert 'hud.patches.append(self.text_patches.get_mut())' in render
movement_sample = function('crates/horizon-client/src/game/runtime/split/helpers.rs', 'movement_source')
assert 'remote.processed_movement' in movement_sample and 'gated' in movement_sample
assert 'self.remote_movement_ready()' in movement_sample
follow_tick = function('crates/horizon-client/src/game/runtime/baritone.rs', 'advance_follow')
assert '!self.remote_movement_ready()' in follow_tick and 'self.stop_follow_motion()' in follow_tick
assert follow_tick.index('!self.remote_movement_ready()') < follow_tick.index('follow.policy.step(')
assert 'Action::Attack' not in movement_sample and 'Action::Use' not in movement_sample
input_tick = function('crates/horizon-client/src/game/network/remote/mod.rs', 'tick_local_player')
assert 'self.mirror_movement' in input_tick and 'keys.jump = mirror.jump' in input_tick
assert 'keys.shift = false' in input_tick and 'keys.sprint = false' in input_tick
refresh = function('crates/horizon-client/src/game/interface/multiaccount.rs', 'refresh_multiaccount_dashboard')
assert 'Duration::from_secs(1)' in refresh and 'dashboard_refresh' in refresh
assert 'replace_multiaccount_dialog' in (root / 'crates/horizon-client/src/game/interface/multiaccount.rs').read_text()
assert 'starling:multiaccount_send_inline' in (root / 'crates/horizon-client/src/game/interface/dialogs.rs').read_text()
focus = function('crates/horizon-client/src/game/interface/pointer_capture.rs', 'pause_if_inactive')
assert 'focus_pause_allowed(self.options.no_pause, self.multiaccount_background)' in focus
assert 'options.no_pause = true;' in (root / 'crates/horizon-client/src/game/runtime/split/helper.rs').read_text()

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
    ('crates/horizon-client/src/game/interface/multiaccount.rs', 'inventory_slot'),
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
code += '\nuse std::time::{Duration, Instant};\n' + function('crates/horizon-client/src/game.rs', 'preview_should_draw') + '\n'
code += function('crates/horizon-client/src/game.rs', 'preview_frame_overlays') + '\n'
code += function('crates/horizon-client/src/game/interface/pointer_capture.rs', 'focus_pause_allowed') + '\n'
code += r"""
#[test]
fn camera_hides_the_interface_and_menu_blur_without_changing_regular_views() {
    assert_eq!(preview_frame_overlays(true), (false, false));
    assert_eq!(preview_frame_overlays(false), (true, true));
}

#[test]
fn focus_pause_stays_enabled_for_visible_host_but_not_background_sessions() {
    assert!(focus_pause_allowed(false, false));
    assert!(!focus_pause_allowed(false, true));
    assert!(!focus_pause_allowed(true, false));
    assert!(!focus_pause_allowed(true, true));
}

#[test]
fn preview_renders_are_limited_without_delaying_simulation() {
    let now = Instant::now();
    let mut ordinary = None;
    assert!(preview_should_draw(&mut ordinary, now));
    assert!(ordinary.is_none());
    let mut preview = Some(now);
    assert!(preview_should_draw(&mut preview, now));
    assert!(!preview_should_draw(&mut preview, now + Duration::from_millis(124)));
    assert!(preview_should_draw(&mut preview, now + Duration::from_millis(125)));
    let late = now + Duration::from_secs(3);
    assert!(preview_should_draw(&mut preview, late));
    assert!(!preview_should_draw(&mut preview, late));
}
"""
# Run the production chat parser's own tests, including rejecting removed automation commands.
baritone = (root / 'crates/horizon-client/src/game/runtime/baritone_commands.rs').read_text()
code += "\nmod baritone_commands {\n" + baritone.replace('//! Parser for local per-account automation commands.', '') + "\n}\n"
mirror = (root / 'crates/horizon-client/src/game/runtime/split/movement_mirror.rs').read_text()
code += "\nmod movement_mirror {\n" + mirror.replace('//! Walking and jumping only, without pathfinding or interaction actions.', '') + "\n}\n"
follow = (root / 'crates/horizon-client/src/game/runtime/baritone_follow.rs').read_text()
code += "\nmod baritone_follow {\n" + follow.replace('//! Pure policy for following a moving player. Never mirrors input or performs interactions.', '') + "\n}\n"
toggle = (root / 'crates/horizon-client/src/game/runtime/split/movement_toggle.rs').read_text()
code += "\nmod movement_toggle {\n" + toggle.replace('//! Mutually exclusive, per-clone movement switches.', '') + "\n}\n"
# Run the existing walk planner tests used by Baritone, not a reimplementation.
navigation = (root / 'crates/horizon-client/src/game/runtime/agent/agent_navigation.rs').read_text()
code += "\nmod navigation {\n" + navigation + "\n}\n"
chat = (root / 'crates/horizon-client/src/game/runtime/split/chat_commands.rs').read_text()
code += "\nmod chat_commands {\n" + chat.replace('//! Local, explicitly addressed messages to background accounts.', '') + "\n}\n"
code += '''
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
fn dashboard_inventory_order_keeps_all_slots_distinct() {
    let shown: Vec<_> = (0..36).map(inventory_slot).collect();
    assert_eq!(&shown[..27], &(9..36).collect::<Vec<_>>());
    assert_eq!(&shown[27..], &(0..9).collect::<Vec<_>>());
    let mut sorted = shown;
    sorted.sort_unstable();
    assert_eq!(sorted, (0..36).collect::<Vec<_>>());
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

# Compile the real dashboard layout with tiny UI stand-ins; exercise both the
# touch-sized stacked view and the wider side-by-side view without a GPU.
layout = r'''
mod horizon_client {
    pub mod dialog {
        #[derive(Clone)] pub struct Button { pub action: Option<super::super::Action> }
    }
}
#[derive(Clone)] struct Text;
impl Text { fn translate(_: &str, _: &[Text]) -> Text { Text } }
struct Font;
impl Font { fn split_lines(&self, _: &Text, _: f32) -> Vec<(Text, usize)> { vec![(Text, 0)] } }
struct Dialog { kind: Kind, inputs: Vec<()>, body: Vec<Body> }
enum Kind { MultiAction { actions: Vec<horizon_client::dialog::Button>, exit: Option<()>, columns: i32 } }
enum Body { Message { contents: Text }, Item { item: () } }
#[derive(Clone)] enum Action { Static(Click), Custom { id: String } }
#[derive(Clone)] enum Click { Custom { id: String } }
#[derive(Clone, Debug)] enum Part { Line(Text, f32, f32), Field { input: usize, rect: [f32; 4] }, Button { index: usize, rect: [f32; 4] }, Item { body: usize, rect: [f32; 4] } }
struct Layout { area: [f32; 4], content: f32, body: Vec<Part> }
impl Layout { fn new(_: &Dialog, _: &Font, _: (f32,f32)) -> Self { Self {area:[0.0;4], content:0.0, body: vec![]} } }
'''.replace('#[derive(Clone)] struct Text;', '#[derive(Clone, Debug)] struct Text;')
layout += '\n' + function('crates/horizon-client/src/game/interface/dialogs.rs', 'multiaccount_action_id')
layout += '\n' + function('crates/horizon-client/src/game/interface/dialogs.rs', 'multiaccount_dashboard_layout')
layout += r"""
fn button(id: &str) -> horizon_client::dialog::Button {
    horizon_client::dialog::Button { action: Some(Action::Static(Click::Custom {id: id.into()})) }
}
fn rects_do_not_overlap(a: [f32;4], b: [f32;4]) -> bool {
    a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] ||
        a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1]
}
#[test]
fn online_card_controls_chat_camera_and_inventory_fit_without_overlaps() {
    let mut actions = vec![button("starling:multiaccount_select"), button("starling:multiaccount_select"),
        button("starling:multiaccount_page"), button("starling:multiaccount_view"),
        button("starling:multiaccount_follow"), button("starling:multiaccount_mirror"),
        button("starling:multiaccount_follow_stop"), button("starling:multiaccount_stop"),
        button("starling:multiaccount_inventory")];
    actions.push(horizon_client::dialog::Button { action: Some(Action::Custom { id: "starling:multiaccount_send_inline".into() }) });
    let dialog = Dialog {
        kind: Kind::MultiAction {actions, exit:Some(()), columns:2}, inputs: vec![()],
        body: (0..4).map(|_| Body::Message { contents: Text }).chain((0..36).map(|_| Body::Item { item: () })).collect(),
    };
    for (w, h) in [(200.0, 200.0), (320.0, 240.0), (420.0, 240.0), (430.0, 240.0), (640.0, 360.0), (1100.0, 600.0)] {
        let (out, camera) = multiaccount_dashboard_layout(&dialog, &Font, (w,h)).unwrap();
        let camera = camera.unwrap();
        let buttons: Vec<_> = out.body.iter().filter_map(|p| if let Part::Button {index,rect} = p { Some((*index,*rect)) } else { None }).collect();
        let items: Vec<_> = out.body.iter().filter_map(|p| if let Part::Item {body,rect} = p { Some((*body,*rect)) } else { None }).collect();
        let field = out.body.iter().find_map(|p| if let Part::Field {rect,..} = p { Some(*rect) } else { None }).unwrap();
        let at = |index| buttons.iter().find(|(i,_)| *i == index).unwrap().1;
        assert_eq!(items.len(), 36);
        assert_eq!(buttons.len(), if w >= 430.0 {10} else {8});
        for (_, r) in buttons.iter().chain(items.iter()) {
            assert!(r[0] >= out.area[0] && r[0] + r[2] <= out.area[0] + out.area[2]);
            assert!(r[1] >= 0.0 && r[1] + r[3] <= out.content);
        }
        assert!(buttons.iter().all(|(_,r)| r[3] >= 30.0));
        for i in 0..buttons.len() {
            for j in i+1..buttons.len() { assert!(rects_do_not_overlap(buttons[i].1, buttons[j].1)); }
        }
        assert!(buttons.iter().all(|(_,r)| rects_do_not_overlap(*r, field)));
        assert!(buttons.iter().all(|(_,r)| rects_do_not_overlap(*r, camera)));
        assert!(field[1] + field[3] <= camera[1]);
        assert!(at(2)[1] < at(4)[1] && at(4)[1] < camera[1]);
        assert!(at(5)[1] < camera[1] && at(7)[1] < camera[1]);
        assert!(camera[1] + camera[3] <= items[0].1[1]);
        assert!(at(8)[1] >= items[35].1[1] + 18.0);
        assert_eq!(items[9].1[0], items[0].1[0]);
        assert_eq!(items[9].1[1], items[0].1[1] + 18.0);
        assert!(field[0] + field[2] <= at(9)[0]);
        assert!(camera[0] >= out.area[0] && camera[0] + camera[2] <= out.area[0] + out.area[2]);
    }
    assert!(multiaccount_dashboard_layout(&dialog, &Font, (180.0,240.0)).is_none());
}
#[test]
fn disconnected_card_shows_connect_and_back_without_a_camera() {
    let dialog = Dialog { kind: Kind::MultiAction { actions: vec![
        button("starling:multiaccount_select"), button("starling:multiaccount_start"),
        button("starling:multiaccount_address"), button("starling:multiaccount_page")],
        exit:Some(()), columns:2 }, inputs:vec![], body:vec![Body::Message { contents: Text }] };
    for width in [200.0,320.0,430.0,640.0] {
        let (out, camera) = multiaccount_dashboard_layout(&dialog, &Font, (width, 240.0)).unwrap();
        assert!(camera.is_none());
        let buttons: Vec<_> = out.body.iter().filter_map(|p| if let Part::Button {index,rect} = p { Some((*index,*rect)) } else { None }).collect();
        assert_eq!(buttons.len(), if width >= 430.0 {4} else {3});
        let find = |i| buttons.iter().find(|(index,_)| *index == i).unwrap().1;
        assert!(find(3)[1] < find(1)[1]);
        assert!(find(1)[1] < find(2)[1]);
        assert!(buttons.iter().all(|(_,r)| r[3] >= 30.0 && r[1]+r[3] <= out.content));
    }
}
#[test]
fn empty_and_populated_lists_have_create_and_reachable_accounts() {
    for count in [0, 1, 5] {
        let mut actions = vec![button("starling:multiaccount_add")];
        actions.extend((0..count).map(|_| button("starling:multiaccount_account")));
        actions.push(button("starling:multiaccount_page"));
        let dialog = Dialog { kind: Kind::MultiAction { actions, exit:Some(()), columns:2 }, inputs:vec![],
            body: vec![Body::Message { contents: Text }] };
        for width in [200.0,320.0,430.0,640.0] {
            let (out, camera) = multiaccount_dashboard_layout(&dialog, &Font, (width, 240.0)).unwrap();
            assert!(camera.is_none());
            let buttons: Vec<_> = out.body.iter().filter_map(|p| if let Part::Button {index,rect} = p { Some((*index,*rect)) } else { None }).collect();
            assert_eq!(buttons.len(), count + 2);
            assert!(buttons.iter().any(|(i,r)| *i == 0 && r[3] >= 30.0));
            for i in 0..buttons.len() {
                for j in i+1..buttons.len() { assert!(rects_do_not_overlap(buttons[i].1, buttons[j].1)); }
            }
            assert!(buttons.iter().all(|(_,r)| r[0] >= out.area[0] && r[0]+r[2] <= out.area[0]+out.area[2] && r[1]+r[3] <= out.content));
        }
    }
}
"""

with tempfile.TemporaryDirectory() as directory:
    path = Path(directory)
    (path / 'layout.rs').write_text(layout)
    subprocess.run(['rustc', '--edition=2024', '--test', str(path / 'layout.rs'), '-o', str(path / 'layout-tests')], check=True)
    subprocess.run([str(path / 'layout-tests')], check=True)
