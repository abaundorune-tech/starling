//! Dispatch only the built-in, seat-aware cosmetics hook for a visible helper. Other registered
//! providers may keep process-wide state and cannot safely be called on the helper's behalf.
use super::super::cosmetics;
use horizon_hooks::{engine, players::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Mode {
    All,
    Cosmetics,
    None,
}

pub(super) fn mode(background: bool, helper: bool, headless: bool) -> Mode {
    if background || (helper && headless) {
        Mode::None
    } else if helper {
        Mode::Cosmetics
    } else {
        Mode::All
    }
}

pub(super) fn any(mode: Mode) -> bool {
    match mode {
        Mode::All => engine::any(),
        Mode::Cosmetics => cosmetics::isolated_hooks().is_some(),
        Mode::None => false,
    }
}

pub(super) fn frame(mode: Mode, frame: &Frame, sprites: &mut dyn SpriteStore) {
    match mode {
        Mode::All => engine::frame(frame, sprites),
        Mode::Cosmetics => {
            if let Some(h) = cosmetics::isolated_hooks() {
                h.frame(frame, sprites);
            }
        }
        Mode::None => {}
    }
}

pub(super) fn tick(mode: Mode, models: &mut dyn PlayerModels) {
    match mode {
        Mode::All => engine::tick(models),
        Mode::Cosmetics => {
            if let Some(h) = cosmetics::isolated_hooks() {
                h.tick(models);
            }
        }
        Mode::None => {}
    }
}

pub(super) fn player_layers(mode: Mode, model: &PlayerModel, draw: &mut dyn PlayerDraw) {
    match mode {
        Mode::All => engine::player_layers(model, draw),
        Mode::Cosmetics => {
            if let Some(h) = cosmetics::isolated_hooks() {
                h.player_layers(model, draw);
            }
        }
        Mode::None => {}
    }
}

pub(super) fn first_person(mode: Mode, model: &PlayerModel, draw: &mut dyn PlayerDraw) {
    match mode {
        Mode::All => engine::first_person(model, draw),
        Mode::Cosmetics => {
            if let Some(h) = cosmetics::isolated_hooks() {
                h.first_person(model, draw);
            }
        }
        Mode::None => {}
    }
}

pub(super) fn name_decoration(
    mode: Mode,
    model: &PlayerModel,
    sprites: &dyn Sprites,
) -> Option<NameDecoration> {
    match mode {
        Mode::All => engine::name_decoration(model, sprites),
        Mode::Cosmetics => cosmetics::isolated_hooks()?.name_decoration(model, sprites),
        Mode::None => None,
    }
}

pub(in crate::game) fn player_mark(mode: Mode, uuid: u128) -> Option<Mark> {
    match mode {
        Mode::All => engine::player_mark(uuid),
        Mode::Cosmetics => cosmetics::isolated_hooks()?.player_mark(uuid),
        Mode::None => None,
    }
}

pub(super) fn camera(mode: Mode, own: &CameraView) -> Option<CameraOverride> {
    match mode {
        Mode::All => engine::camera(own),
        Mode::Cosmetics => cosmetics::isolated_hooks()?.camera(own),
        Mode::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_helper_gets_only_isolated_hooks_while_background_games_get_none() {
        assert_eq!(mode(false, false, false), Mode::All);
        assert_eq!(mode(false, true, false), Mode::Cosmetics);
        assert_eq!(mode(false, true, true), Mode::None);
        assert_eq!(mode(true, false, true), Mode::None);
        assert_eq!(mode(true, true, false), Mode::None);
    }
}
