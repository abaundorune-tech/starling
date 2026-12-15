//! Exercise the real local-player caller and the same listener through both ABIs.
use super::*;
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::motion::PlayerMotion;
use mod_api::{ClientHost, Hooks, MovementInputEvent};
use winit::keyboard::KeyCode;

#[path = "../../../../../horizon-mod-wasm/tests/fixture/src/movement.rs"]
mod fixture;

struct Native;
#[mod_api::__subscriptions]
impl Hooks for Native {
    fn movement_input(&self, _: &dyn ClientHost, event: &mut MovementInputEvent) {
        fixture::movement_input(event);
    }
}

fn reset_player(game: &mut Game<'_>, food: i32) {
    let mut player = PlayerMotion::new(game.motion, Vec3::new(8.0, 64.0, 8.0)).unwrap();
    player.client_side = true;
    player.health.food.food = food;
    player.ground.on_ground = true;
    game.player = Some(player);
    game.keys.clear();
    game.using = None;
    let remote = game.remote.as_mut().unwrap();
    remote.health = (20.0, food, 5.0);
    remote.was_sprinting = false;
    remote.last_input = 0;
}

fn connect(game: &mut Game<'_>) -> horizon_protocol::connection::Pipe {
    let (client, server) = horizon_protocol::connection::Pipe::pair();
    game.connect_local(client, "movement-client").unwrap();
    let remote = game.remote.as_mut().unwrap();
    remote.logged_in = true;
    remote.loaded_sent = true;
    remote.entity_id = 42;
    remote.level_load.finish();
    game.screen = Screen::Playing;
    game.streaming
        .insert_remote(&mut game.world, horizon_client::chunk::Chunk::empty(0, 0));
    server
}

fn tick(game: &mut Game<'_>) {
    game.tick_local_player(Vec::new(), Vec3::ZERO, 7).unwrap();
}

fn matrix(mods: mod_api::Mods) {
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            let server = connect(game);
            // A direction edit discards a controller's old angle and magnitude.
            let keys = game.mod_movement_keys(Keys {
                analog: Some([0.2, 0.8]),
                ..Keys::default()
            });
            assert!(keys.forward && keys.sprint);
            assert_eq!(keys.direction(), [0.0, 1.0]);
            assert!(keys.analog.is_none());

            // Without a key edit, an independent controller vector remains intact.
            let keys = game.mod_movement_keys(Keys {
                forward: true,
                analog: Some([0.2, 0.8]),
                ..Keys::default()
            });
            assert_eq!(keys.direction(), [0.2, 0.8]);

            // Raw opposites remain distinct; changed keys win over both axes.
            let keys = game.mod_movement_keys(Keys {
                backward: true,
                analog: Some([0.0, -0.7]),
                ..Keys::default()
            });
            assert!(keys.forward && keys.backward && keys.left && keys.right);
            assert_eq!(keys.direction(), [0.0, 0.0]);
            assert!(keys.analog.is_none());

            // Axis-only edits update just the corresponding packet directions.
            let keys = game.mod_movement_keys(Keys {
                left: true,
                ..Keys::default()
            });
            assert_eq!(keys.direction(), [0.25, -0.5]);
            assert!(!keys.forward && keys.backward && keys.left && !keys.right);
            assert!(keys.jump && keys.shift && keys.sprint);
            let keys = game.mod_movement_keys(Keys {
                forward: true,
                backward: true,
                left: true,
                ..Keys::default()
            });
            assert_eq!(keys.direction(), [0.25, 0.0]);
            assert!(
                keys.forward && keys.backward,
                "unchanged axis keeps both keys"
            );

            // Consumer-visible acceptance: no physical input still moves the
            // local player; the final keys and eligible sprint reach the server.
            for food in [0, 6, 7, 20] {
                reset_player(game, food);
                let mut predicted = game.player.as_ref().unwrap().clone();
                tick(game);
                let player = game.player.as_ref().unwrap();
                assert_eq!(player.move_vector, [0.0, 1.0]);
                assert!(
                    player.position.z > 8.0,
                    "injected forward must move, food={food}"
                );
                assert_eq!(player.sprinting, food > 6, "food={food}");
                assert_eq!(game.remote.as_ref().unwrap().last_input, 1 | 64);
                assert_eq!(game.remote.as_ref().unwrap().was_sprinting, food > 6);
                let position = player.position;
                let sprinting = player.sprinting;
                let replay_keys =
                    crate::game::lan_vehicles::input_keys(game.remote.as_ref().unwrap().last_input);
                MotionWorld {
                    entities: &[],
                    player: &mut predicted,
                    scene: &mut game.world,
                    assets: &game.pack.assets,
                    collision_binding: game.collision,
                    resources: game.motion,
                    health: &game.health_resources,
                    loop_context: &game.loop_context,
                    damage_hooks: &game.damage_hooks,
                    tag_items: None,
                    block_registries: None,
                }
                .replayed_tick(replay_keys, sprinting)
                .unwrap();
                assert_eq!(predicted.move_vector, [0.0, 1.0]);
                assert_eq!(predicted.sprinting, sprinting);
                assert!((predicted.position.z - position.z).abs() < 1.0e-10);
            }

            reset_player(game, 20);
            game.keys.insert(KeyCode::KeyS);
            tick(game);
            assert_eq!(game.player.as_ref().unwrap().move_vector, [0.0, 0.0]);
            assert_eq!(game.player.as_ref().unwrap().position.z, 8.0);
            assert_eq!(game.remote.as_ref().unwrap().last_input, 1 | 2 | 4 | 8 | 64);
            reset_player(game, 20);
            game.keys.insert(KeyCode::KeyA);
            tick(game);
            assert_eq!(game.player.as_ref().unwrap().move_vector, [0.25, -0.5]);
            assert_eq!(
                game.remote.as_ref().unwrap().last_input,
                2 | 4 | 16 | 32 | 64
            );

            // A mod's sprint request still uses the actual player's vanilla
            // crouching and slow-item eligibility, not only the hunger check.
            reset_player(game, 20);
            game.player.as_mut().unwrap().shift_key_down = true;
            game.keys.insert(KeyCode::ShiftLeft);
            tick(game);
            assert!(!game.player.as_ref().unwrap().sprinting);
            reset_player(game, 20);
            game.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:apple", 1));
            game.using = Some((0, 0));
            tick(game);
            assert!(!game.player.as_ref().unwrap().sprinting);

            // Subscribed false clears an existing latch and cannot start from
            // a pending double tap. KeyD selects this fixture listener's veto.
            for already_sprinting in [false, true] {
                reset_player(game, 20);
                game.keys.insert(KeyCode::KeyD);
                let player = game.player.as_mut().unwrap();
                player.sprint_input.trigger_time = 5;
                player.set_sprinting(already_sprinting).unwrap();
                game.remote.as_mut().unwrap().was_sprinting = already_sprinting;
                tick(game);
                let player = game.player.as_ref().unwrap();
                assert!(!player.sprinting);
                assert_eq!(player.sprint_input.trigger_time, 0);
                assert!(!game.remote.as_ref().unwrap().was_sprinting);
                assert_eq!(game.remote.as_ref().unwrap().last_input, 1 | 8);
            }
            server.shutdown();
        });
    });
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn native_movement_input_keys_axes_and_sprint() {
    matrix(vec![mod_api::ModEntry::new("movement", Box::new(Native))].into());
}

#[test]
#[ignore = "needs HORIZON_TEST_RESOURCES, HORIZON_WASM_FIXTURE and HORIZON_WASM_STD"]
fn wasm_movement_input_keys_axes_and_sprint() {
    horizon_guest_stack::run_on_guest_stack(|| {
        use horizon_mod_package::manifest::Package;
        use horizon_mod_wasm::{WasmPackage, load};
        let path = std::path::PathBuf::from(std::env::var_os("HORIZON_WASM_FIXTURE").unwrap());
        let manifest = Package::read(&path).unwrap().manifest;
        let info = mod_api::PackageInfo::new(
            manifest.id.clone(),
            manifest.version.clone(),
            mod_api::PackageKind::Code,
            mod_api::Side::Both,
            vec![manifest.id.clone()],
            vec![],
        );
        let loaded = load(
            &std::fs::read(std::env::var_os("HORIZON_WASM_STD").unwrap()).unwrap(),
            vec![WasmPackage {
                manifest,
                module: Package::read_wasm(&path).unwrap(),
            }],
        );
        assert!(loaded.refused.is_empty(), "{:?}", loaded.refused);
        assert_eq!(loaded.mods.len(), 1);
        loaded.initialize(&[info]).unwrap();
        matrix(loaded.mods.into());
    });
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn movement_input_without_listeners_keeps_vanilla_latch_double_tap_and_controller() {
    mod_platform::testing::with_mods(Vec::new().into(), || {
        with_client_game(|game| {
            let server = connect(game);
            let keys = game.mod_movement_keys(Keys {
                forward: true,
                analog: Some([0.2, 0.8]),
                ..Keys::default()
            });
            assert_eq!(keys.direction(), [0.2, 0.8]);
            assert!(!keys.sprint_suppressed);
            reset_player(game, 20);
            game.keys.insert(KeyCode::KeyW);
            game.keys.insert(KeyCode::ControlLeft);
            tick(game);
            assert!(game.player.as_ref().unwrap().sprinting);
            game.keys.remove(&KeyCode::ControlLeft);
            tick(game);
            assert!(game.player.as_ref().unwrap().sprinting, "vanilla latch");
            game.keys.clear();
            tick(game);
            assert!(!game.player.as_ref().unwrap().sprinting);
            reset_player(game, 20);
            game.keys.insert(KeyCode::KeyW);
            tick(game);
            assert!(!game.player.as_ref().unwrap().sprinting);
            game.keys.clear();
            tick(game);
            game.keys.insert(KeyCode::KeyW);
            tick(game);
            assert!(
                game.player.as_ref().unwrap().sprinting,
                "vanilla double tap"
            );
            server.shutdown();
        });
    });
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn movement_input_disabled_listener_keeps_vanilla_keys() {
    mod_platform::testing::with_mods(
        vec![mod_api::ModEntry::new("movement", Box::new(Native))].into(),
        || {
            assert!(mod_api::__private::set_mod_enabled("movement", false));
            with_client_game(|game| {
                let keys = game.mod_movement_keys(Keys {
                    forward: true,
                    analog: Some([0.2, 0.8]),
                    ..Keys::default()
                });
                assert_eq!(keys.direction(), [0.2, 0.8]);
                assert!(!keys.sprint_suppressed);
                assert!(!keys.sprint);
                let keys = game.mod_movement_keys(Keys::default());
                assert_eq!(keys.direction(), [0.0, 0.0]);
                assert!(!keys.forward && !keys.sprint_suppressed);
                assert!(mod_api::__private::set_mod_enabled("movement", true));
                let keys = game.mod_movement_keys(Keys::default());
                assert_eq!(keys.direction(), [0.0, 1.0]);
                assert!(keys.forward && keys.sprint && !keys.sprint_suppressed);
                let keys = game.mod_movement_keys(Keys {
                    right: true,
                    ..Keys::default()
                });
                assert!(keys.forward && keys.right && keys.sprint_suppressed);
                assert!(mod_api::__private::set_mod_enabled("movement", false));
                let keys = game.mod_movement_keys(Keys::default());
                assert_eq!(keys.direction(), [0.0, 0.0]);
                assert!(!keys.forward && !keys.sprint_suppressed);
            });
        },
    );
}

#[path = "local_rotation_tests.rs"]
mod local_rotation_tests;

#[test]
#[ignore = "daily"]
fn mirror_copies_only_walking_and_jump_and_releases_on_pause() {
    use crate::game::split::movement_mirror::Movement;
    with_client_game(|game| {
        let server = connect(game);
        game.title = None;
        reset_player(game, 20);
        let movement = Movement { active: true, forward: true, jump: true, yaw: 45.0, ..Movement::default() };
        game.mirror_movement = Some(movement);
        tick(game);
        assert_eq!(game.remote.as_ref().unwrap().last_input & 127, 1 | 16);
        assert_eq!(game.yaw, 45.0);
        assert!(!game.left && !game.right && game.mining.is_none() && game.using.is_none());
        game.mirror_movement = Some(Movement::default());
        tick(game);
        assert_eq!(game.remote.as_ref().unwrap().last_input & 127, 0);
        assert_eq!(game.yaw, 45.0, "pause must not turn to zero");
        game.mirror_movement = None;
        game.keys.insert(KeyCode::KeyS);
        tick(game);
        assert_eq!(game.remote.as_ref().unwrap().last_input & 127, 2);
        server.shutdown();
    });
}

#[test]
#[ignore = "daily"]
fn mirror_reads_the_visible_clients_processed_movement() {
    with_client_game(|game| {
        let server = connect(game);
        game.title = None;
        game.focused = true;
        reset_player(game, 20);
        game.keys.insert(KeyCode::KeyW);
        game.keys.insert(KeyCode::Space);
        tick(game);
        let source = game.movement_source().expect("connected client");
        assert!(source.movement.active && source.movement.forward && source.movement.jump);
        assert!(!source.movement.backward && !source.movement.left && !source.movement.right);
        // A spawned player can still be loading. Do not replay the previous
        // movement, and do not plan until the server load handshake completes.
        game.remote.as_mut().unwrap().loaded_sent = false;
        assert!(!game.remote_movement_ready());
        assert!(!game.movement_source().unwrap().movement.active);
        game.remote.as_mut().unwrap().loaded_sent = true;
        assert!(game.remote_movement_ready());
        assert!(!game.movement_source().unwrap().movement.active, "a stale sample must not return after loading");
        tick(game);
        assert!(game.movement_source().unwrap().movement.forward, "the next tick refreshes input");
        game.player.as_mut().unwrap().position.x = 40.0;
        assert!(!game.remote_movement_ready(), "missing current chunk must block stale input");
        assert!(!game.movement_source().unwrap().movement.active);
        game.tick_remote_player(true, false).unwrap();
        assert!(!game.remote.as_ref().unwrap().processed_movement.active);
        game.player.as_mut().unwrap().position.x = 8.0;
        game.keys.clear();
        game.settings.controller.enabled = true;
        game.settings.controller.move_deadzone = 0.0;
        game.pad.state.left = [0.0, 0.2];
        tick(game);
        assert_eq!(game.remote.as_ref().unwrap().last_input & 15, 0, "small analog tilt has no digital packet bits");
        let analog = game.movement_source().unwrap().movement;
        assert!(analog.forward && analog.analog.is_some());
        assert!((analog.analog.unwrap()[1] - 0.2).abs() < 0.001);
        game.pad.state.left = [0.0, 0.0];
        tick(game);
        let released = game.movement_source().unwrap().movement;
        assert!(!released.forward && !released.jump);
        game.focused = false;
        assert!(!game.movement_source().unwrap().movement.active);
        server.shutdown();
    });
}

#[test]
#[ignore = "daily"]
fn follow_picker_rechecks_live_entity_and_clone_connection() {
    with_client_game(|game| {
        let server = connect(game);
        let remote = game.remote.as_mut().unwrap();
        remote.profile = 456;
        remote.level_players.insert(66, 789);
        remote.level_player_names.insert(66, "Steve".into());
        let serial = remote.session.serial();
        let kind = remote.player_type.as_ref().unwrap().clone();
        assert!(game.follow_candidates().is_empty(), "a tab-list entry alone is not visible");
        game.mobs.push(horizon_client::mobs::Mob::new(66, kind, Vec3::new(8.0, 64.0, 10.0), 0.0));
        assert_eq!(game.follow_candidates(), vec![(789, "Steve".to_owned())]);
        assert!(game.valid_follow_candidate(serial, 789, "Steve"));
        assert!(!game.valid_follow_candidate(serial + 1, 789, "Steve"));
        assert!(!game.valid_follow_candidate(serial, 790, "Steve"));
        game.mobs.clear();
        assert!(!game.valid_follow_candidate(serial, 789, "Steve"));
        server.shutdown();
    });
}

#[test]
#[ignore = "daily"]
fn follow_waits_for_clone_loading_then_drives_and_releases_real_input() {
    use crate::game::baritone_commands::Command;
    use horizon_client::held::Source;
    use std::time::Instant;
    with_client_game(|game| {
        let server = connect(game);
        game.title = None;
        game.options.headless = true;
        game.options.split_guest = true;
        reset_player(game, 20);
        let stone = game.pack.assets.registry.default_state("minecraft:stone").unwrap();
        for x in 4..13 { for z in 4..15 { game.world.set(x, 63, z, stone).unwrap(); } }
        let remote = game.remote.as_mut().unwrap();
        remote.profile = 456;
        remote.loaded_sent = false;
        remote.level_players.insert(66, 789);
        remote.level_player_names.insert(66, "Steve".into());
        let kind = remote.player_type.as_ref().unwrap().clone();
        game.mobs.push(horizon_client::mobs::Mob::new(66, kind, Vec3::new(8.0, 64.0, 13.0), 0.0));
        let event_loop = crate::game::headless::HeadlessLoop::new(Instant::now());
        game.baritone_queue(Command::FollowTarget { uuid: 789, name: "Steve".into() });
        for _ in 0..10 { game.advance_baritone(&event_loop); }
        assert!(game.baritone_following());
        assert!(!game.agent_busy(), "follow must not plan before loading");
        assert!(!game.keys.held_by(&KeyCode::KeyW, Source::Agent));
        game.remote.as_mut().unwrap().loaded_sent = true;
        game.advance_baritone(&event_loop);
        assert!(game.agent_busy(), "follow should start a path when the chunk is ready");
        game.advance_agent();
        assert!(game.keys.held_by(&KeyCode::KeyW, Source::Agent));
        tick(game);
        assert_ne!(game.remote.as_ref().unwrap().last_input & 1, 0);
        game.baritone_stop_follow();
        assert!(!game.keys.held_by(&KeyCode::KeyW, Source::Agent));
        tick(game);
        assert_eq!(game.remote.as_ref().unwrap().last_input & 1, 0);
        server.shutdown();
    });
}
