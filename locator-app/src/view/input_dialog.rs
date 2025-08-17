use crate::model::{Action, DialogAction, InputDialogState, UiAction, MAX_UI_ACTIONS};
use crate::presenter::Style;
use embedded_graphics::{
    mono_font::{ascii::FONT_10X20, MonoTextStyle},
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Alignment, Text},
};
use embedded_text::{style::TextBoxStyleBuilder, TextBox};
use heapless::Vec;
use t_deck_pro_epd_async::EInkDisplay;

pub struct InputDialog<'a, 'b> {
    state: &'a InputDialogState,
    style: &'b Style<'b>,
}

impl<'a, 'b> InputDialog<'a, 'b> {
    pub fn new(state: &'a InputDialogState, style: &'b Style) -> Self {
        Self { state, style }
    }

    pub fn draw(&self, display: &mut EInkDisplay, ui_actions: &mut Vec<UiAction, MAX_UI_ACTIONS>) {
        let dialog_bounds = Rectangle::new(Point::new(20, 40), Size::new(200, 240));
        let border_bounds = dialog_bounds.offset(2);
        let border_style = PrimitiveStyle::with_stroke(self.style.off_color, 2);
        border_bounds
            .into_styled(border_style)
            .draw(display)
            .unwrap();

        let style = PrimitiveStyle::with_fill(self.style.on_color);
        dialog_bounds.into_styled(style).draw(display).unwrap();

        Text::with_alignment(
            &self.state.title,
            dialog_bounds.top_left + Point::new(100, 20),
            self.style.dialog_text_large,
            Alignment::Center,
        )
        .draw(display)
        .unwrap();

        if let Some(message) = &self.state.message {
            Text::with_alignment(
                message,
                dialog_bounds.top_left + Point::new(100, 40),
                self.style.dialog_text_large,
                Alignment::Center,
            )
            .draw(display)
            .unwrap();
        }

        let input_box_bounds = Rectangle::new(
            dialog_bounds.top_left + Point::new(10, 60),
            Size::new(180, 120),
        );
        let input_box_style = PrimitiveStyle::with_stroke(self.style.off_color, 1);
        input_box_bounds
            .into_styled(input_box_style)
            .draw(display)
            .unwrap();

        let text_container_bounds = Rectangle::new(
            input_box_bounds.top_left + Point::new(3, 3),
            input_box_bounds.size - Size::new(6, 6),
        );

        let textbox_style = TextBoxStyleBuilder::new()
            .vertical_alignment(embedded_text::alignment::VerticalAlignment::Top)
            .build();

        let mut text_box = TextBox::new(
            &self.state.input,
            text_container_bounds,
            self.style.dialog_text_large,
        );
        text_box.style = textbox_style;
        text_box.draw(display).unwrap();

        let cancel_button_bounds = Rectangle::new(
            dialog_bounds.top_left + Point::new(10, 190),
            Size::new(80, 40),
        );
        let button_style = PrimitiveStyle::with_stroke(self.style.off_color, 1);
        cancel_button_bounds
            .into_styled(button_style)
            .draw(display)
            .unwrap();
        Text::with_alignment(
            "Cancel",
            cancel_button_bounds.center() + Point::new(0, 5),
            self.style.normal_text_off,
            Alignment::Center,
        )
        .draw(display)
        .unwrap();

        let ok_button_bounds = Rectangle::new(
            dialog_bounds.top_left + Point::new(110, 190),
            Size::new(80, 40),
        );
        let ok_button_style = PrimitiveStyle::with_fill(self.style.off_color);
        ok_button_bounds
            .into_styled(ok_button_style)
            .draw(display)
            .unwrap();
        let ok_button_text_style = MonoTextStyle::new(&FONT_10X20, self.style.on_color);
        Text::with_alignment(
            "Send",
            ok_button_bounds.center() + Point::new(0, 5),
            ok_button_text_style,
            Alignment::Center,
        )
        .draw(display)
        .unwrap();

        ui_actions
            .push(UiAction::new(
                cancel_button_bounds,
                Action::CloseInputDialog,
            ))
            .ok();

        ui_actions
            .push(UiAction::new(
                ok_button_bounds,
                Action::Dialog(DialogAction::Ok),
            ))
            .ok();
    }
}
