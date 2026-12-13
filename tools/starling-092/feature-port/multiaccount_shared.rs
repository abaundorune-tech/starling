//! Temporarily lend shared group state to the game handling a window event.
//!
//! The game may change the state or unwind while it is borrowed. In either case the caller
//! gets the updated state back and the game's original state is restored.

pub(in crate::game) fn with_shared<G, T, R>(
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
