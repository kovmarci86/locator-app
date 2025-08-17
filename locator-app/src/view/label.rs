use embedded_graphics::{
    mono_font::MonoTextStyle, pixelcolor::BinaryColor, prelude::*, text::Text,
};
use t_deck_pro_epd_async::EInkDisplay;

pub struct Label<'a> {
    text: &'a str,
    position: Point,
    style: MonoTextStyle<'a, BinaryColor>,
}

impl<'a> Label<'a> {
    pub fn new(text: &'a str, position: Point, style: MonoTextStyle<'a, BinaryColor>) -> Self {
        Self {
            text,
            position,
            style,
        }
    }

    pub fn draw(&self, display: &mut EInkDisplay) {
        Text::new(self.text, self.position, self.style)
            .draw(display)
            .unwrap();
    }
}
