use locator_app::{
    encryption::xor_cipher,
    model::{AppState, Friend, Message, MessageStatus, Sender, StateChange},
};
use log::{info, warn};

pub fn handle_lora_event(state: &mut AppState, mut message: Message) -> Option<MessageStatus> {
    info!("Received lora message: {:?}", message);
    let mut result = None;
    match message.status {
        MessageStatus::Acnowledged => {
            if let Some(m) = state.messages.iter_mut().find(|m| m.id == message.id) {
                if m.status != MessageStatus::Acnowledged {
                    info!(
                        "Found message with id {}, updating status to Acknowledged",
                        message.id
                    );
                    result = Some(MessageStatus::Acnowledged);
                    m.status = MessageStatus::Acnowledged;
                    if let Some(open_msg) = &mut state.open_message {
                        if open_msg.id == message.id {
                            open_msg.status = MessageStatus::Acnowledged;
                        }
                    }

                    let is_messages_view =
                        matches!(state.current_view, locator_app::model::AppView::Messages);
                    let is_correct_dialog_open = state
                        .open_message
                        .as_ref()
                        .map_or(false, |open_msg| open_msg.id == message.id);

                    if is_messages_view || is_correct_dialog_open {
                        state.state_changed = StateChange::Full;
                    }
                }
            }
            return result;
        }
        MessageStatus::Sending { .. } | MessageStatus::Failed => {
            if let Some(m) = state.messages.iter_mut().find(|m| m.id == message.id) {
                if m.status != message.status {
                    info!(
                        "Found message with id {}, updating status to {:?}",
                        message.id, message.status
                    );
                    m.status = message.status.clone();
                    if let Some(open_msg) = &mut state.open_message {
                        if open_msg.id == message.id {
                            open_msg.status = message.status.clone();
                        }
                    }

                    let is_messages_view =
                        matches!(state.current_view, locator_app::model::AppView::Messages);
                    let is_correct_dialog_open = state
                        .open_message
                        .as_ref()
                        .map_or(false, |open_msg| open_msg.id == message.id);

                    if is_messages_view || is_correct_dialog_open {
                        state.state_changed = StateChange::Full;
                    }
                }
            }
            return result;
        }
        _ => {}
    }

    if let Some(location) = message.location {
        let sender_callsign = match &message.sender {
            Sender::Me => state.my_callsign.clone(),
            Sender::Friend(callsign) => callsign.clone(),
            Sender::Stranger(callsign) => callsign.clone(),
        };

        if !state.friends.iter().any(|f| f.id == sender_callsign) {
            let new_friend = Friend {
                id: sender_callsign.clone(),
                distance: 0, // Will be updated below
            };
            state.add_friend(new_friend).unwrap();
        }

        state.update_friend_location(locator_app::model::FriendLocation {
            friend_id: sender_callsign.clone(),
            latitude: location.latitude,
            longitude: location.longitude,
        });

        if let Some(my_location) = state.my_location {
            if let Some(friend) = state.friends.iter_mut().find(|f| f.id == sender_callsign) {
                friend.distance = locator_app::model::haversine_distance_internal(
                    my_location.latitude,
                    my_location.longitude,
                    location.latitude,
                    location.longitude,
                ) as u32;
            }
        }
        state.friends_location_updated = true;
    }

    let mut should_save_message = false;
    if let Some(recipient) = &message.recipient {
        let recipient_callsign = match recipient {
            Sender::Friend(callsign) => Some(callsign),
            Sender::Stranger(callsign) => Some(callsign),
            Sender::Me => Some(&state.my_callsign),
        };

        if recipient_callsign == Some(&state.my_callsign) {
            message.recipient = Some(Sender::Me);
            if message.content.is_some() && !message.content.as_ref().unwrap().is_empty() {
                should_save_message = true;
            }
        } else {
            warn!("Received message for another recipient, dropping from message list.");
        }
    }

    if should_save_message {
        if let Some(content) = &mut message.content {
            *content = xor_cipher(content);
        }
        if state
            .messages
            .iter()
            .any(|m| m.id == message.id && m.sender == message.sender)
        {
            info!("Dropping duplicate message: {:?}", message);
        } else {
            info!("ALERT: message received: {:?}", message);
            state.add_message(message).unwrap();
            state.state_changed = StateChange::Alert;
        }
    }
    result
}
