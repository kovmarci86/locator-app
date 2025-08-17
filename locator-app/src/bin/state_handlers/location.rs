use crate::state_handlers::celestial::update_celestial_position;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Instant};
use locator_app::model::{AppState, Message, MessageStatus, Sender};

pub fn handle_location_update(
    state: &mut AppState,
    lora_tx_channel: &Channel<CriticalSectionRawMutex, Message, 10>,
) {
    if state.locked {
        if let Some(last_broadcast) = state.last_location_broadcast {
            if last_broadcast.elapsed() < Duration::from_secs(60) {
                return; // Don't broadcast if locked and last broadcast was less than a minute ago
            }
        }
    }

    if let Some(location) = state.my_location {
        let message = Message {
            id: 0, // This should be a real ID
            content: None,
            status: MessageStatus::Broadcast,
            sender: Sender::Me,
            recipient: None,
            timestamp: 0, // This should be a real timestamp
            location: Some(location),
        };
        if let Err(e) = lora_tx_channel.try_send(message) {
            log::error!("Failed to send location update to lora task: {:?}", e);
        } else {
            state.last_location_broadcast = Some(Instant::now());
        }
        update_celestial_position(state);
    }
}
