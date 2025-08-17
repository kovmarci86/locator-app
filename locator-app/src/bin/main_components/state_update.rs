use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use heapless::Vec;
use locator_app::model::{
    AppState, GpsStatus, GpsTaskEvent, KeyboardControl, Message, MessageStatus, StateChange,
};
use locator_app::vibrator::VibratorClient;
use oorandom::Rand32;
use t_deck_pro_battery_async::BatteryData;

use crate::state_handlers::{battery, gesture, gps, keyboard, location, lora};
use locator_app::gestures::Gesture;

pub enum Event {
    Gesture(Gesture),
    Keyboard(Vec<char, 12>),
    GpsEvent(GpsTaskEvent),
    Battery(BatteryData),
    Lora(Message),
    LocationUpdate,
}

pub async fn handle_event<'a>(
    state: &mut AppState,
    event: Event,
    lora_tx_channel: &Channel<CriticalSectionRawMutex, Message, 10>,
    rng: &mut Rand32,
    vibrator_client: &VibratorClient<'a>,
    keyboard_control_channel: &Channel<CriticalSectionRawMutex, KeyboardControl, 1>,
) {
    match event {
        Event::Gesture(g) => {
            gesture::handle_gesture(
                state,
                g,
                vibrator_client,
                keyboard_control_channel,
                lora_tx_channel,
                rng,
            )
            .await
        }
        Event::Keyboard(keys) => {
            if !state.locked {
                keyboard::handle_keyboard_event(state, keys, vibrator_client, rng, lora_tx_channel)
                    .await
            }
        }
        Event::GpsEvent(gps_event) => match gps_event {
            GpsTaskEvent::Data(gps_data) => gps::handle_gps_event(state, gps_data),
            GpsTaskEvent::Status(gps_status) => {
                if state.gps_status == GpsStatus::Initializing
                    && gps_status != GpsStatus::Initializing
                {
                    log::info!("GPS ended initializing, triggering a full redraw.");
                    state.state_changed = StateChange::Full;
                }
                state.gps_status = gps_status;
            }
        },
        Event::Battery(battery_data) => battery::handle_battery_event(state, battery_data),
        Event::Lora(message) => {
            // TODO: improve this. we should return something more meaningful than the message status.
            if let Some(MessageStatus::Acnowledged) = lora::handle_lora_event(state, message) {
                vibrator_client.vibrate_sent("Message got ack.").await;
            }
        }
        Event::LocationUpdate => location::handle_location_update(state, lora_tx_channel),
    }
}
