use crate::model::{BatteryState, CallSign};
use crate::presenter::Style;
use crate::view::label::Label;
use core::fmt::Write;
use embedded_graphics::{
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use t_deck_pro_epd_async::EInkDisplay;
use t_deck_pro_gps_async::Time;

pub struct TopBar<'a, 'b> {
    callsign: &'a CallSign,
    has_gps_fix: bool,
    battery_state: Option<&'a BatteryState>,
    fix_time: Option<Time>,
    timezone_offset: Option<i8>,
    style: &'b Style<'b>,
    bounds: Rectangle,
}

impl<'a, 'b> TopBar<'a, 'b> {
    pub fn new(
        callsign: &'a CallSign,
        has_gps_fix: bool,
        battery_state: Option<&'a BatteryState>,
        fix_time: Option<Time>,
        timezone_offset: Option<i8>,
        style: &'b Style,
        bounds: Rectangle,
    ) -> Self {
        Self {
            callsign,
            has_gps_fix,
            battery_state,
            fix_time,
            timezone_offset,
            style,
            bounds,
        }
    }

    pub fn draw(&self, display: &mut EInkDisplay) {
        self.bounds
            .into_styled(PrimitiveStyle::with_fill(self.style.on_color))
            .draw(display)
            .unwrap();

        let mut top_bar_text = heapless::String::<32>::new();
        top_bar_text.push_str(self.callsign.name.as_str()).unwrap();

        if let Some(battery) = self.battery_state {
            let mut battery_str = heapless::String::<8>::new();
            write!(battery_str, " {}%", battery.state_of_charge_percent()).unwrap();
            top_bar_text.push_str(&battery_str).unwrap();
        }

        top_bar_text
            .push_str(if self.has_gps_fix { " GPS" } else { " No-GPS" })
            .unwrap();

        if let (Some(time), Some(offset)) = (self.fix_time, self.timezone_offset) {
            let mut hour = time.hour as i8 + offset;
            if hour < 0 {
                hour += 24;
            }
            hour %= 24;

            let mut time_str = heapless::String::<8>::new();
            write!(time_str, " {:02}:{:02}", hour, time.minute).unwrap();
            top_bar_text.push_str(&time_str).unwrap();
        }

        Label::new(
            &top_bar_text,
            self.bounds.top_left + Point::new(5, 19),
            self.style.header_text,
        )
        .draw(display);
    }
}
