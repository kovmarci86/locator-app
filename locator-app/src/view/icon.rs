use crate::bitmaps::Bitmap;
use embedded_graphics::image::{GetPixel, ImageDrawable, ImageRaw};
use embedded_graphics::pixelcolor::raw::LittleEndian;
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};
use t_deck_pro_epd_async::EInkDisplay;

pub struct Icon<'a> {
    name: &'a str,
    color: BinaryColor,
    bounds: Rectangle,
}

impl<'a> Icon<'a> {
    pub fn new(name: &'a str, color: BinaryColor, bounds: Rectangle) -> Self {
        Self {
            name,
            color,
            bounds,
        }
    }

    pub fn draw(&self, display: &mut EInkDisplay) {
        match self.name {
            "Map" => self.draw_map_icon(display, self.bounds.top_left),
            "Friends" => self.draw_friends_icon(display, self.bounds.top_left),
            "Msg" => self.draw_messages_icon(display, self.bounds.top_left),
            "Settings" => self.draw_settings_icon(display, self.bounds.top_left),
            _ => {}
        }
    }

    fn draw_map_icon(&self, display: &mut EInkDisplay, top_left: Point) {
        self.draw_bitmap(display, top_left, crate::bitmaps::MAP);
    }

    fn draw_bitmap(&self, display: &mut EInkDisplay, top_left: Point, bitmap: Bitmap) {
        let raw: InvertibleImage = InvertibleImage::new(
            bitmap.data(),
            bitmap.width(),
            self.color == BinaryColor::Off,
        );
        let mut translated_display = display.translated(top_left);
        raw.draw(&mut translated_display)
            .expect("Cannot draw bitmap");
    }

    fn draw_friends_icon(&self, display: &mut EInkDisplay, top_left: Point) {
        self.draw_bitmap(display, top_left, crate::bitmaps::GROUP);
    }

    fn draw_messages_icon(&self, display: &mut EInkDisplay, top_left: Point) {
        self.draw_bitmap(display, top_left, crate::bitmaps::STACKED);
    }

    fn draw_settings_icon(&self, display: &mut EInkDisplay, top_left: Point) {
        self.draw_bitmap(display, top_left, crate::bitmaps::SETTINGS);
    }
}

pub struct InvertibleImage<'a> {
    image: ImageRaw<'a, BinaryColor, LittleEndian>,
    inverse: bool,
}

impl<'a> InvertibleImage<'a> {
    #[allow(dead_code)]
    pub fn new(data: &'a [u8], width: u32, inverse: bool) -> Self {
        Self {
            image: ImageRaw::new(data, width),
            inverse,
        }
    }
}

impl<'a> OriginDimensions for InvertibleImage<'a> {
    fn size(&self) -> Size {
        self.image.size()
    }
}

impl<'a> ImageDrawable for InvertibleImage<'a> {
    type Color = BinaryColor;

    fn draw<D>(&self, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        self.draw_sub_image(target, &self.bounding_box())
    }

    fn draw_sub_image<D>(&self, target: &mut D, _area: &Rectangle) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        for y in 0..self.image.size().height {
            for x in 0..self.image.size().width {
                let p = Point::new(x as i32, y as i32);
                if let Some(c) = self.image.pixel(p) {
                    let color = if self.inverse { c.invert() } else { c };
                    Pixel(p, color).draw(target)?;
                }
            }
        }
        Ok(())
    }
}
