use crate::model::{
    unix_to_datetime, Action, Message, MessageStatus, Sender, UiAction, MAX_RETRY_COUNT,
    MAX_UI_ACTIONS,
};
use crate::presenter::Style;
use core::fmt::Write;
use embedded_graphics::{
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Alignment, Text, TextStyleBuilder},
};
use heapless::{String, Vec};
use t_deck_pro_epd_async::EInkDisplay;

pub struct MessageDialog<'a, 'b> {
    message: &'a Message,
    style: &'b Style<'b>,
}

impl<'a, 'b> MessageDialog<'a, 'b> {
    pub fn new(message: &'a Message, style: &'b Style) -> Self {
        Self { message, style }
    }

    pub fn draw(&self, display: &mut EInkDisplay, ui_actions: &mut Vec<UiAction, MAX_UI_ACTIONS>) {
        let dialog_bounds = Rectangle::new(Point::new(20, 40), Size::new(200, 240));
        let style = PrimitiveStyle::with_fill(self.style.on_color);
        dialog_bounds.into_styled(style).draw(display).unwrap();

        let mut title = heapless::String::<32>::new();
        match &self.message.sender {
            Sender::Me => {
                if let Some(Sender::Friend(recipient)) = &self.message.recipient {
                    write!(title, "To: {}", recipient.name).unwrap();
                } else {
                    write!(title, "To: Unknown").unwrap();
                }
            }
            Sender::Friend(friend) => {
                write!(title, "{}", friend.name).unwrap();
            }
            Sender::Stranger(stranger) => {
                write!(title, "{}", stranger.name).unwrap();
            }
        }

        let text_style = TextStyleBuilder::new().alignment(Alignment::Left).build();

        Text::with_text_style(
            &title,
            dialog_bounds.top_left + Point::new(10, 20),
            self.style.dialog_text_large,
            text_style,
        )
        .draw(display)
        .unwrap();

        let mut formatted_datetime = heapless::String::<32>::new();
        if self.message.timestamp == 0 {
            write!(formatted_datetime, "date/time N/A").unwrap();
        } else {
            let datetime = unix_to_datetime(self.message.timestamp);
            write!(
                formatted_datetime,
                "{:02}:{:02} - {:04}-{:02}-{:02}",
                datetime.hour, datetime.minute, datetime.year, datetime.month, datetime.day
            )
            .unwrap();
        }

        Text::with_text_style(
            &formatted_datetime,
            dialog_bounds.top_left + Point::new(10, 40),
            self.style.dialog_text_small,
            text_style,
        )
        .draw(display)
        .unwrap();

        let mut status_text = String::<39>::new();
        match self.message.status {
            MessageStatus::Sending { retry_count } => {
                if retry_count > 0 {
                    write!(status_text, "Retrying... ({retry_count}/{MAX_RETRY_COUNT})").unwrap();
                } else {
                    write!(status_text, "Sending...").unwrap();
                }
            }
            MessageStatus::Acnowledged => {
                write!(status_text, "Sent").unwrap();
            }
            MessageStatus::Failed => {
                write!(status_text, "Failed").unwrap();
            }
            _ => {}
        };

        if !status_text.is_empty() {
            Text::with_text_style(
                status_text.as_str(),
                dialog_bounds.top_left + Point::new(10, 60),
                self.style.dialog_text_small,
                text_style,
            )
            .draw(display)
            .unwrap();
        }

        if let Some(content) = &self.message.content {
            let content_str = core::str::from_utf8(content).unwrap_or("[non-UTF8 content]");
            let wrapped_text = self.wrap_text(content_str, 18);
            Text::with_text_style(
                &wrapped_text,
                dialog_bounds.top_left + Point::new(10, 80),
                self.style.dialog_text_large,
                text_style,
            )
            .draw(display)
            .unwrap();
        }

        let button_style = PrimitiveStyle::with_fill(self.style.off_color);
        let select_friend_button_bounds = Rectangle::new(
            dialog_bounds.top_left + Point::new(10, 190),
            Size::new(80, 40),
        );
        select_friend_button_bounds
            .into_styled(button_style)
            .draw(display)
            .unwrap();
        Text::with_alignment(
            "Select",
            select_friend_button_bounds.center() + Point::new(0, 5),
            self.style.normal_text,
            Alignment::Center,
        )
        .draw(display)
        .unwrap();

        let close_button_bounds = Rectangle::new(
            dialog_bounds.top_left + Point::new(110, 190),
            Size::new(80, 40),
        );
        close_button_bounds
            .into_styled(button_style)
            .draw(display)
            .unwrap();
        Text::with_alignment(
            "Close",
            close_button_bounds.center() + Point::new(0, 5),
            self.style.normal_text,
            Alignment::Center,
        )
        .draw(display)
        .unwrap();

        let select_action = match &self.message.sender {
            Sender::Me => {
                if let Some(Sender::Friend(recipient)) = &self.message.recipient {
                    Some(Action::SelectFriendFromMessage(recipient.clone()))
                } else {
                    None
                }
            }
            Sender::Friend(friend) => Some(Action::SelectFriendFromMessage(friend.clone())),
            Sender::Stranger(_) => None,
        };

        if let Some(action) = select_action {
            ui_actions
                .push(UiAction::new(select_friend_button_bounds, action))
                .ok();
        }

        ui_actions
            .push(UiAction::new(
                close_button_bounds,
                Action::CloseMessageDialog,
            ))
            .ok();

        if self.message.status == MessageStatus::Failed {
            let retry_button_bounds = Rectangle::new(
                dialog_bounds.top_left + Point::new(10, 140),
                Size::new(80, 40),
            );
            retry_button_bounds
                .into_styled(button_style)
                .draw(display)
                .unwrap();
            Text::with_alignment(
                "Retry",
                retry_button_bounds.center() + Point::new(0, 5),
                self.style.normal_text,
                Alignment::Center,
            )
            .draw(display)
            .unwrap();
            ui_actions
                .push(UiAction::new(
                    retry_button_bounds,
                    Action::RetrySendMessage(self.message.id),
                ))
                .ok();
        }
    }

    fn wrap_text(&self, text: &str, max_chars_per_line: usize) -> heapless::String<256> {
        let mut wrapped = heapless::String::new();
        let mut current_line = heapless::String::<32>::new();

        for word in text.split_whitespace() {
            if current_line.len() + word.len() + 1 > max_chars_per_line {
                writeln!(wrapped, "{current_line}").unwrap();
                current_line.clear();
            }
            if !current_line.is_empty() {
                current_line.push(' ').unwrap();
            }
            current_line.push_str(word).unwrap();
        }
        writeln!(wrapped, "{current_line}").unwrap();

        wrapped
    }
}
