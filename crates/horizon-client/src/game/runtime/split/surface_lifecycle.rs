//! The platform can destroy a native window while its split views remain alive.

/// Release the window surface before returning from a suspend callback.
pub(super) fn suspend<T>(surface: &mut Option<T>) {
    *surface = None;
}

/// Recreate a released surface. A redundant resume leaves a live surface alone, and failure
/// never installs a partially created one.
pub(super) fn resume<T, E>(
    surface: &mut Option<T>,
    create: impl FnOnce() -> Result<T, E>,
) -> Result<(), E> {
    if surface.is_none() {
        *surface = Some(create()?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    struct Surface(Rc<Cell<usize>>);
    impl Drop for Surface {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn suspended_surface_is_dropped_and_resume_recreates_it_once() {
        let drops = Rc::new(Cell::new(0));
        let mut surface = Some(Surface(drops.clone()));
        suspend(&mut surface);
        assert_eq!(drops.get(), 1);
        suspend(&mut surface);
        assert_eq!(drops.get(), 1);
        assert!(resume(&mut surface, || Ok::<_, ()>(Surface(drops.clone()))).is_ok());
        assert!(
            resume(&mut surface, || -> Result<Surface, ()> {
                panic!("already live")
            })
            .is_ok()
        );
        assert_eq!(drops.get(), 1);
        drop(surface);
        assert_eq!(drops.get(), 2);
    }

    #[test]
    fn failed_resume_leaves_no_surface_for_presentation() {
        let mut surface: Option<()> = None;
        assert_eq!(
            resume(&mut surface, || Err("unavailable")),
            Err("unavailable")
        );
        assert_eq!(surface, None);
        assert_eq!(resume(&mut surface, || Ok::<_, &str>(())), Ok(()));
        assert_eq!(surface, Some(()));
    }
}
