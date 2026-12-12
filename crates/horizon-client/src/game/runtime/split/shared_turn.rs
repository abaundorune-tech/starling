//! Temporarily lend shared group state to the game handling a window event.
//!
//! The game may change the state or unwind while it is borrowed. In either case the caller
//! gets the updated state back and the game's original state is restored.

pub(super) fn with_shared<G, T, R>(
    owner: &mut T,
    guest: &mut G,
    field: fn(&mut G) -> &mut T,
    operation: impl FnOnce(&mut G) -> R,
) -> R {
    struct Turn<'a, G, T> {
        owner: &'a mut T,
        guest: &'a mut G,
        field: fn(&mut G) -> &mut T,
    }
    impl<G, T> Drop for Turn<'_, G, T> {
        fn drop(&mut self) {
            std::mem::swap(self.owner, (self.field)(self.guest));
        }
    }

    std::mem::swap(owner, field(guest));
    let turn = Turn {
        owner,
        guest,
        field,
    };
    operation(turn.guest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Game {
        group: Vec<u8>,
        frames: u32,
    }

    fn field(game: &mut Game) -> &mut Vec<u8> {
        &mut game.group
    }

    #[test]
    fn changes_belong_to_the_group_and_guest_state_is_restored() {
        let mut owner = vec![1];
        let mut game = Game {
            group: vec![8],
            frames: 0,
        };
        let frames = with_shared(&mut owner, &mut game, field, |guest| {
            assert_eq!(guest.group, [1]);
            guest.group.push(2);
            guest.frames += 1;
            guest.frames
        });
        assert_eq!(frames, 1);
        assert_eq!(owner, [1, 2]);
        assert_eq!(game.group, [8]);
    }

    #[test]
    fn panic_restores_both_group_and_guest_state() {
        let mut owner = vec![1];
        let mut game = Game {
            group: vec![8],
            frames: 0,
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_shared(&mut owner, &mut game, field, |guest| {
                guest.group.push(2);
                panic!("simulated window event failure");
            });
        }));
        assert!(result.is_err());
        assert_eq!(owner, [1, 2]);
        assert_eq!(game.group, [8]);
    }

    #[test]
    fn nested_turns_restore_each_group() {
        let mut owner = vec![1];
        let mut first = Game {
            group: vec![2],
            frames: 0,
        };
        let mut second = Game {
            group: vec![3],
            frames: 0,
        };
        with_shared(&mut owner, &mut first, field, |first| {
            with_shared(&mut first.group, &mut second, field, |second| {
                second.group.push(4);
            });
            assert_eq!(first.group, [1, 4]);
            assert_eq!(second.group, [3]);
        });
        assert_eq!(owner, [1, 4]);
        assert_eq!(first.group, [2]);
    }
}
