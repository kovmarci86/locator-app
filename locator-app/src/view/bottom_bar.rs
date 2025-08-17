use crate::bitmaps::{GROUP, MAP, SETTINGS, STACKED};
use crate::model::{Action, AppState, AppView, AppViewType, UiAction, MAX_UI_ACTIONS};
use crate::presenter::Style;
use crate::view::icon::Icon;
use embedded_graphics::{
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Alignment, Text},
};
use heapless::Vec;
use t_deck_pro_epd_async::EInkDisplay;

pub struct BottomBar<'a, 'b> {
    state: &'a AppState,
    style: &'b Style<'b>,
    bounds: Rectangle,
}

impl<'a, 'b> BottomBar<'a, 'b> {
    pub fn new(state: &'a AppState, style: &'b Style, bounds: Rectangle) -> Self {
        Self {
            state,
            style,
            bounds,
        }
    }

    pub fn draw(
        &mut self,
        display: &mut EInkDisplay,
        ui_actions: &mut Vec<UiAction, MAX_UI_ACTIONS>,
    ) {
        self.bounds
            .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 1))
            .draw(display)
            .unwrap();

        if self.state.locked {
            let slider_bounds = Rectangle::new(
                self.bounds.top_left + Point::new(10, 10),
                Size::new(40, self.bounds.size.height - 20),
            );
            slider_bounds
                .into_styled(PrimitiveStyle::with_fill(self.style.on_color))
                .draw(display)
                .unwrap();
            Text::with_alignment(
                ">> swipe to unlock >>",
                self.bounds.center() + Point::new(0, 5),
                self.style.normal_text,
                Alignment::Center,
            )
            .draw(display)
            .unwrap();
            ui_actions
                .push(UiAction::new(self.bounds, Action::Unlock))
                .ok();
        } else {
            let views = ["Map", "Friends", "Msg", "Settings"];
            let view_width = self.bounds.size.width as i32 / views.len() as i32;

            for (i, view_name) in views.iter().enumerate() {
                let is_selected = match self.state.current_view {
                    AppView::Map { .. } if *view_name == "Map" => true,
                    AppView::Friends if *view_name == "Friends" => true,
                    AppView::Messages if *view_name == "Msg" => true,
                    AppView::Settings(_) if *view_name == "Settings" => true,
                    _ => false,
                };

                let tab_bounds = Rectangle::new(
                    self.bounds.top_left + Point::new(i as i32 * view_width, 0),
                    Size::new(view_width as u32, self.bounds.size.height),
                );

                if is_selected {
                    tab_bounds
                        .into_styled(PrimitiveStyle::with_fill(self.style.on_color))
                        .draw(display)
                        .unwrap();
                }
                let view_type = match *view_name {
                    "Map" => AppViewType::Map,
                    "Friends" => AppViewType::Friends,
                    "Msg" => AppViewType::Messages,
                    "Settings" => AppViewType::Settings,
                    _ => unreachable!(),
                };
                ui_actions
                    .push(UiAction::new(
                        tab_bounds,
                        Action::SelectAppView(view_type.clone()),
                    ))
                    .ok();

                let icon_color = if is_selected {
                    self.style.off_color
                } else {
                    self.style.on_color
                };

                let icon = match *view_name {
                    "Map" => MAP,
                    "Friends" => GROUP,
                    "Msg" => STACKED,
                    "Settings" => SETTINGS,
                    _ => unreachable!(),
                };
                let icon_size = Size::new(icon.width(), icon.height());
                let icon_bounds = Rectangle::new(
                    tab_bounds.top_left + (tab_bounds.size - icon_size) / 2,
                    icon_size,
                );
                Icon::new(view_name, icon_color, icon_bounds).draw(display);
            }
        }
    }
}
