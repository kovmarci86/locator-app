use super::api::ListItemRenderer;
use crate::model::{
    format_distance, haversine_distance_internal, Action, Friend, FriendLocation, Location,
    UiAction, UnitSystem, MAX_UI_ACTIONS,
};
use crate::presenter::{Style, FRIEND_LIST_ITEM_HEIGHT};
use crate::view::label::Label;
use core::fmt::Write;
use embedded_graphics::{
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use heapless::Vec;
use t_deck_pro_epd_async::EInkDisplay;

pub struct FriendListItemRenderer;
impl ListItemRenderer for FriendListItemRenderer {
    type Item = Friend;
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
    ) {
        let friend_style = if is_selected {
            PrimitiveStyle::with_fill(style.on_color)
        } else {
            PrimitiveStyle::with_stroke(style.on_color, 1)
        };

        bounds.into_styled(friend_style).draw(display).unwrap();
        ui_actions
            .push(UiAction::new(bounds, Action::SelectFriend(item.id.clone())))
            .ok();

        let mut friend_text = heapless::String::<32>::new();
        friend_text.push_str(&item.id.name).unwrap();
        friend_text.push_str(" - ").unwrap();
        let mut dist_str = heapless::String::<10>::new();

        if let Some(my_loc) = my_location {
            if let Some(friend_loc) = friend_locations.iter().find(|fl| fl.friend_id == item.id) {
                let distance = haversine_distance_internal(
                    my_loc.latitude,
                    my_loc.longitude,
                    friend_loc.latitude,
                    friend_loc.longitude,
                );
                dist_str = format_distance(distance, unit_system);
            } else {
                write!(dist_str, "???").unwrap();
            }
        } else {
            write!(dist_str, "???").unwrap();
        }
        friend_text.push_str(&dist_str).unwrap();

        let text_style = if is_selected {
            style.selected_text
        } else {
            style.normal_text
        };
        let text_y = bounds.top_left.y + (bounds.size.height as i32 / 2) + 5;
        Label::new(
            &friend_text,
            Point::new(bounds.top_left.x + 5, text_y),
            text_style,
        )
        .draw(display);
    }
    fn item_height(&self) -> i32 {
        FRIEND_LIST_ITEM_HEIGHT
    }
}
