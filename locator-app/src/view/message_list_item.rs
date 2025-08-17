use crate::model::{
    Action, FriendLocation, Location, Message, MessageStatus, Sender, UiAction, UnitSystem,
    MAX_RETRY_COUNT, MAX_UI_ACTIONS,
};
use crate::presenter::{Style, MESSAGE_LIST_ITEM_HEIGHT};
use crate::view::api::ListItemRenderer;
use crate::view::label::Label;
use core::fmt::Write;
use embedded_graphics::{
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use heapless::{String, Vec};
use t_deck_pro_epd_async::EInkDisplay;

pub struct MessageListItemRenderer;
impl ListItemRenderer for MessageListItemRenderer {
    type Item = Message;
    fn draw(
        &self,
        item: &Self::Item,
        display: &mut EInkDisplay,
        bounds: Rectangle,
        is_selected: bool,
        style: &Style,
        ui_actions: &mut Vec<UiAction, { MAX_UI_ACTIONS }>,
        _my_location: Option<Location>,
        _friend_locations: &[FriendLocation],
        _unit_system: UnitSystem,
    ) {
        let item_style = if is_selected {
            PrimitiveStyle::with_fill(style.on_color)
        } else {
            PrimitiveStyle::with_stroke(style.on_color, 1)
        };

        bounds.into_styled(item_style).draw(display).unwrap();
        ui_actions
            .push(UiAction::new(
                bounds,
                Action::SelectMessage(item.id as usize),
            ))
            .ok();

        let text_style = if is_selected {
            style.selected_text
        } else {
            style.normal_text
        };

        let mut sender_name = String::<32>::new();
        match &item.sender {
            Sender::Me => {
                if let Some(Sender::Friend(recipient)) = &item.recipient {
                    write!(sender_name, "> {}", recipient.name).unwrap();
                } else {
                    write!(sender_name, "> Unknown").unwrap();
                }
            }
            Sender::Friend(callsign) => {
                write!(sender_name, "{}", callsign.name).unwrap();
            }
            Sender::Stranger(callsign) => {
                write!(sender_name, "{}", callsign.name).unwrap();
            }
        }

        Label::new(
            sender_name.as_str(),
            bounds.top_left + Point::new(5, 15),
            text_style,
        )
        .draw(display);

        let content: String<24> = item
            .content
            .as_ref()
            .map(|s| {
                let s_str = core::str::from_utf8(s).unwrap_or("[non-UTF8 content]");
                if s_str.len() > 21 {
                    let mut truncated = String::<24>::new();
                    truncated.push_str(&s_str[..21]).unwrap();
                    truncated.push_str("...").unwrap();
                    truncated
                } else {
                    String::try_from(s_str).unwrap()
                }
            })
            .unwrap_or_else(|| String::try_from("No content").unwrap());

        Label::new(
            content.as_str(),
            bounds.top_left + Point::new(5, 35),
            text_style,
        )
        .draw(display);

        let mut status_text = String::<16>::new();
        match item.status {
            MessageStatus::Sending { retry_count } => {
                if retry_count > 0 {
                    write!(status_text, "Rtry.. ({retry_count}/{MAX_RETRY_COUNT})").unwrap();
                } else {
                    write!(status_text, "Snd..").unwrap();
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
            let text_width = status_text.len() as i32 * 8; // Assuming 8px wide characters
            let x_pos = bounds.top_left.x + bounds.size.width as i32 - text_width - 5;
            Label::new(
                status_text.as_str(),
                Point::new(x_pos, bounds.top_left.y + 15),
                text_style,
            )
            .draw(display);
        }
    }
    fn item_height(&self) -> i32 {
        MESSAGE_LIST_ITEM_HEIGHT
    }
}
