use crate::model::{Action, UiAction, MAX_UI_ACTIONS};
use crate::presenter::Style;
use embedded_graphics::{
    mono_font::MonoTextStyle,
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle, RoundedRectangle},
    text::{Alignment, Text},
};
use heapless::Vec;

pub struct ButtonConfig {
    pub draw_border: bool,
    pub draw_background: bool,
    pub inverted: bool,
}

impl Default for ButtonConfig {
    fn default() -> Self {
        Self {
            draw_border: true,
            draw_background: false,
            inverted: false,
        }
    }
}

pub struct Button<'a, 'b> {
    text: &'a str,
    bounds: Rectangle,
    style: &'b Style<'b>,
    action: Action,
    config: ButtonConfig,
}

impl<'a, 'b> Button<'a, 'b> {
    pub fn new(
        text: &'a str,
        bounds: Rectangle,
        style: &'b Style,
        action: Action,
        config: ButtonConfig,
    ) -> Self {
        Self {
            text,
            bounds,
            style,
            action,
            config,
        }
    }

    pub fn draw<D: DrawTarget<Color = BinaryColor>>(
        &self,
        display: &mut D,
        ui_actions: &mut Vec<UiAction, MAX_UI_ACTIONS>,
    ) where
        <D as DrawTarget>::Error: core::fmt::Debug,
    {
        let text_color = if self.config.inverted {
            self.style.on_color
        } else if self.config.draw_background {
            self.style.off_color
        } else {
            self.style.on_color
        };

        let rounded_rect = RoundedRectangle::with_equal_corners(self.bounds, Size::new(5, 5));

        if self.config.draw_background {
            let style = PrimitiveStyle::with_fill(if self.config.inverted {
                self.style.off_color
            } else {
                self.style.on_color
            });
            rounded_rect.into_styled(style).draw(display).unwrap();
        }

        if self.config.draw_border {
            rounded_rect
                .into_styled(PrimitiveStyle::with_stroke(self.style.on_color, 1))
                .draw(display)
                .unwrap();
        }

        Text::with_alignment(
            self.text,
            self.bounds.center() + Point::new(0, 5),
            MonoTextStyle::new(&embedded_graphics::mono_font::ascii::FONT_8X13, text_color),
            Alignment::Center,
        )
        .draw(display)
        .unwrap();

        ui_actions
            .push(UiAction::new(self.bounds, self.action.clone()))
            .ok();
    }
}
