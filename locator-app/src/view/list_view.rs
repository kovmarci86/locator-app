use super::api::ListItemRenderer;
use crate::model::{Action, FriendLocation, Location, UiAction, UnitSystem, MAX_UI_ACTIONS};
use crate::presenter::Style;
use crate::view::button::{Button, ButtonConfig};
use crate::view::label::Label;
use embedded_graphics::{
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle, Triangle},
};
use heapless::Vec;
use t_deck_pro_epd_async::EInkDisplay;

pub struct ListView<'a, 'b, T, R, F>
where
    R: ListItemRenderer<Item = T>,
    F: Fn(&T) -> bool,
{
    title: &'a str,
    items: &'a [T],
    options: &'a crate::model::ListOptions,
    style: &'b Style<'b>,
    renderer: R,
    bounds: Rectangle,
    prev_page_action: Action,
    next_page_action: Action,
    close_action: Option<Action>,
    filter: F,
    disable_highlight: bool,
    render_reversed: bool,
    my_location: Option<Location>,
    friend_locations: &'a [FriendLocation],
    unit_system: UnitSystem,
}

impl<'a, 'b, T, R, F> ListView<'a, 'b, T, R, F>
where
    R: ListItemRenderer<Item = T>,
    F: Fn(&T) -> bool,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        title: &'a str,
        items: &'a [T],
        options: &'a crate::model::ListOptions,
        style: &'b Style,
        renderer: R,
        bounds: Rectangle,
        prev_page_action: Action,
        next_page_action: Action,
        close_action: Option<Action>,
        filter: F,
        disable_highlight: bool,
        render_reversed: bool,
        my_location: Option<Location>,
        friend_locations: &'a [FriendLocation],
        unit_system: UnitSystem,
    ) -> Self {
        Self {
            title,
            items,
            options,
            style,
            renderer,
            bounds,
            prev_page_action,
            next_page_action,
            close_action,
            filter,
            disable_highlight,
            render_reversed,
            my_location,
            friend_locations,
            unit_system,
        }
    }

    pub fn draw(
        &mut self,
        display: &mut EInkDisplay,
        ui_actions: &mut Vec<UiAction, MAX_UI_ACTIONS>,
    ) {
        let list_start_y = self.bounds.top_left.y + 40;
        let available_height = self.bounds.size.height - 40; // 40 for title area
        let item_height = self.renderer.item_height();
        let max_visible_items = (available_height / item_height as u32) as usize;
        let total_items = self
            .items
            .iter()
            .filter(|&item| (self.filter)(item))
            .count();
        let current_page = self.options.page_index;
        let start_index = current_page * max_visible_items;
        let total_pages = total_items.div_ceil(max_visible_items);

        let has_prev_page = current_page > 0;
        let has_next_page = current_page < total_pages.saturating_sub(1);

        if let Some(action) = &self.close_action {
            let text = if let Action::ClearSelectedFriend = action {
                "Clear"
            } else if let Action::SendMessage(_) = action {
                "Send"
            } else {
                "X"
            };
            let button_bounds = Rectangle::new(
                Point::new(
                    self.bounds.top_left.x + self.bounds.size.width as i32 - 60,
                    self.bounds.top_left.y + 5,
                ),
                Size::new(50, 28),
            );
            let button = Button::new(
                text,
                button_bounds,
                self.style,
                action.clone(),
                ButtonConfig::default(),
            );
            button.draw(display, ui_actions);
        }

        Label::new(
            self.title,
            self.bounds.top_left + Point::new(10, 20),
            self.style.normal_text,
        )
        .draw(display);

        // Draw pagination indicators
        let indicator_x = self.bounds.top_left.x + self.bounds.size.width as i32 - 17;
        let indicator_y_center = self.bounds.top_left.y + (self.bounds.size.height as i32 / 2);
        let up_arrow_y = indicator_y_center - 50;
        let down_arrow_y = indicator_y_center + 50;
        let up_arrow_bounds = Rectangle::new(
            Point::new(indicator_x - 20, up_arrow_y - 20),
            Size::new(40, 40),
        );
        let down_arrow_bounds = Rectangle::new(
            Point::new(indicator_x - 20, down_arrow_y - 20),
            Size::new(40, 40),
        );

        if has_prev_page {
            ui_actions
                .push(UiAction::new(
                    up_arrow_bounds,
                    self.prev_page_action.clone(),
                ))
                .ok();
        }
        if has_next_page {
            ui_actions
                .push(UiAction::new(
                    down_arrow_bounds,
                    self.next_page_action.clone(),
                ))
                .ok();
        }

        self.draw_triangle(
            display,
            Point::new(indicator_x, up_arrow_y),
            1, // Flipped from -1
            has_prev_page,
        );
        self.draw_triangle(
            display,
            Point::new(indicator_x, down_arrow_y),
            -1, // Flipped from 1
            has_next_page,
        );

        if self.render_reversed {
            for (i, item) in self
                .items
                .iter()
                .rev()
                .filter(|&item| (self.filter)(item))
                .skip(start_index)
                .take(max_visible_items)
                .enumerate()
            {
                let overall_item_index = start_index + i;
                let original_index = total_items
                    .saturating_sub(1)
                    .saturating_sub(overall_item_index);
                let y_pos = list_start_y + (i as i32 * item_height);
                let is_selected = if self.disable_highlight {
                    false
                } else {
                    self.options.selection_index == original_index
                };
                let item_bounds = Rectangle::new(
                    Point::new(self.bounds.top_left.x + 10, y_pos),
                    Size::new(self.bounds.size.width - 40, item_height as u32),
                );
                self.renderer.draw(
                    item,
                    display,
                    item_bounds,
                    is_selected,
                    self.style,
                    ui_actions,
                    self.my_location,
                    self.friend_locations,
                    self.unit_system,
                );
            }
        } else {
            for (i, item) in self
                .items
                .iter()
                .filter(|&item| (self.filter)(item))
                .skip(start_index)
                .take(max_visible_items)
                .enumerate()
            {
                let item_index = start_index + i;
                let y_pos = list_start_y + (i as i32 * item_height);
                let is_selected = if self.disable_highlight {
                    false
                } else {
                    self.options.selection_index == item_index
                };
                let item_bounds = Rectangle::new(
                    Point::new(self.bounds.top_left.x + 10, y_pos),
                    Size::new(self.bounds.size.width - 40, item_height as u32),
                );
                self.renderer.draw(
                    item,
                    display,
                    item_bounds,
                    is_selected,
                    self.style,
                    ui_actions,
                    self.my_location,
                    self.friend_locations,
                    self.unit_system,
                );
            }
        }
    }

    fn draw_triangle(
        &self,
        display: &mut EInkDisplay,
        center: Point,
        direction: i32,
        filled: bool,
    ) {
        let style = if filled {
            PrimitiveStyle::with_fill(self.style.on_color)
        } else {
            PrimitiveStyle::with_stroke(self.style.on_color, 1)
        };
        let size = 20;
        let p1 = center + Point::new(-size / 2, direction * size / 2);
        let p2 = center + Point::new(size / 2, direction * size / 2);
        let p3 = center + Point::new(0, direction * -size / 2);
        Triangle::new(p1, p2, p3)
            .into_styled(style)
            .draw(display)
            .unwrap();
    }
}
