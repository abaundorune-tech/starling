//! Transactional preparation for transferring the visible rendering surface.
//!
//! The old renderer remains owned by the caller throughout. If preparation fails, try to
//! restore its surface before returning either error; callers can still put it back even if
//! restoration itself failed.

pub(super) struct Failure<E> {
    pub(super) prepare: E,
    pub(super) restore: Option<E>,
}

pub(super) fn prepare<T, R, E>(
    old: &mut T,
    release: impl FnOnce(&mut T),
    build: impl FnOnce(&mut T) -> Result<R, E>,
    restore: impl FnOnce(&mut T) -> Result<(), E>,
) -> Result<R, Failure<E>> {
    release(old);
    match build(old) {
        Ok(new) => Ok(new),
        Err(prepare) => Err(Failure {
            prepare,
            restore: restore(old).err(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Renderer {
        surface: bool,
        restore_calls: usize,
    }

    #[test]
    fn successful_prepare_leaves_old_surface_released() {
        let mut old = Renderer {
            surface: true,
            ..Default::default()
        };
        let result = prepare(
            &mut old,
            |r| r.surface = false,
            |r| {
                assert!(!r.surface);
                Ok::<_, &str>("new")
            },
            |_| panic!("success must not restore"),
        );
        assert_eq!(result.ok(), Some("new"));
        assert!(!old.surface);
    }

    #[test]
    fn failed_prepare_restores_the_old_surface() {
        let mut old = Renderer {
            surface: true,
            ..Default::default()
        };
        let failure = prepare(
            &mut old,
            |r| r.surface = false,
            |_| Err::<(), _>("build"),
            |r| {
                r.restore_calls += 1;
                r.surface = true;
                Ok(())
            },
        )
        .err()
        .unwrap();
        assert_eq!(failure.prepare, "build");
        assert_eq!(failure.restore, None);
        assert!(old.surface);
        assert_eq!(old.restore_calls, 1);
    }

    #[test]
    fn failed_restore_does_not_consume_old_renderer() {
        let mut old = Renderer {
            surface: true,
            ..Default::default()
        };
        let failure = prepare(
            &mut old,
            |r| r.surface = false,
            |_| Err::<(), _>("build"),
            |r| {
                r.restore_calls += 1;
                Err("restore")
            },
        )
        .err()
        .unwrap();
        assert_eq!(failure.prepare, "build");
        assert_eq!(failure.restore, Some("restore"));
        assert!(!old.surface);
        assert_eq!(old.restore_calls, 1);
    }
}
