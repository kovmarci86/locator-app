use crate::model::{FriendLocation, Location, UiAction, UnitSystem, MAX_UI_ACTIONS};
use crate::presenter::Style;
use embedded_graphics::primitives::Rectangle;
use heapless::Vec;
use t_deck_pro_epd_async::EInkDisplay;

pub trait ListItemRenderer {
    type Item;
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &self,
        item: &Self::Item,
        display: &mut EInkDisplay,
        bounds: Rectangle,
        is_selected: bool,
        style: &Style,
        ui_actions: &mut Vec<UiAction, { MAX_UI_ACTIONS }>,
        my_location: Option<Location>,
        friend_locations: &[FriendLocation],
        unit_system: UnitSystem,
    );
    fn item_height(&self) -> i32;
}
