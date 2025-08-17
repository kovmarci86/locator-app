use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use heapless::Vec;
use locator_app::encryption::xor_cipher;
use locator_app::model::{
    AppState, CallSign, DialogType, InputDialogState, Message, MessageStatus, Sender, StateChange,
    CALL_SIGN_NAME_LEN, MAX_INPUT_DIALOG_LEN,
};
use locator_app::vibrator::VibratorClient;
use oorandom::Rand32;
use t_deck_pro_keyboard_async::keyboard::BACKSPACE;

pub async fn handle_keyboard_event<'a>(
    state: &mut AppState,
    keys: Vec<char, 12>,
    vibrator_client: &VibratorClient<'a>,
    rng: &mut Rand32,
    lora_tx_channel: &Channel<CriticalSectionRawMutex, Message, 10>,
) {
    vibrator_client.vibrate_touch("Keyboard event").await;

    let mut close_dialog = false;
    let mut dialog_submission: Option<(DialogType, heapless::String<MAX_INPUT_DIALOG_LEN>)> = None;

    if let Some(dialog) = &mut state.input_dialog {
        for c in &keys {
            if *c == BACKSPACE {
                dialog.input.pop();
            } else if *c == '\n' {
                dialog_submission = Some((dialog.dialog_type.clone(), dialog.input.clone()));
                close_dialog = true;
                break; // Exit the loop once enter is pressed
            } else {
                dialog.input.push(*c).ok();
            }
        }
        state.state_changed = StateChange::Full;
    }

    if let Some((dialog_type, input)) = dialog_submission {
        match dialog_type {
            DialogType::Message => {
                if let Some(friend) = &state.selected_friend {
                    let message = Message {
                        id: rng.rand_u32(),
                        status: MessageStatus::Sending { retry_count: 0 },
                        content: Some(
                            heapless::String::try_from(input.as_str())
                                .unwrap()
                                .into_bytes(),
                        ),
                        sender: Sender::Me,
                        recipient: Some(Sender::Friend(friend.clone())),
                        timestamp: 0, // This should be a real timestamp
                        location: state.my_location,
                    };
                    state.add_message(message.clone()).unwrap();

                    let mut message_to_send = message.clone();
                    message_to_send.status = MessageStatus::PleaseAck;
                    if let Some(content) = &mut message_to_send.content {
                        *content = xor_cipher(content);
                    }

                    if let Err(e) = lora_tx_channel.try_send(message_to_send) {
                        log::error!("Failed to send message to lora task: {:?}", e);
                        // Update message state to Failed
                        if let Some(m) = state.messages.iter_mut().find(|m| m.id == message.id) {
                            m.status = MessageStatus::Failed;
                        }
                    }
                }
            }
            DialogType::CallSign => {
                let len = input.len();
                if len >= 2 && len <= CALL_SIGN_NAME_LEN {
                    state.my_callsign.name = heapless::String::try_from(input.as_str()).unwrap();
                }
            }
            DialogType::CallSignId => {
                if let Ok(id) = input.parse::<u16>() {
                    state.my_callsign.id = id;
                }
            }
        }
    }

    if close_dialog {
        state.input_dialog = None;
        state.state_changed = StateChange::Full;
    } else if state.input_dialog.is_none() {
        let recipient_callsign: Option<CallSign> = if let Some(open_msg) = &state.open_message {
            match &open_msg.sender {
                Sender::Me => {
                    if let Some(Sender::Friend(recipient)) = &open_msg.recipient {
                        Some(recipient.clone())
                    } else {
                        None
                    }
                }
                Sender::Friend(sender_callsign) => Some(sender_callsign.clone()),
                Sender::Stranger(_) => None,
            }
        } else {
            state.selected_friend.clone()
        };

        if let Some(friend) = &recipient_callsign {
            let mut new_input = heapless::String::new();
            for c in &keys {
                if *c != BACKSPACE {
                    new_input.push(*c).ok();
                }
            }

            if !new_input.is_empty() {
                state.selected_friend = Some(friend.clone());
                state.input_dialog = Some(InputDialogState {
                    dialog_type: DialogType::Message,
                    title: heapless::String::try_from("Send Message").unwrap(),
                    message: Some(heapless::String::try_from(friend.name.as_str()).unwrap()),
                    input: new_input,
                });
                state.state_changed = StateChange::Full;
            }
        }
    }
    log::info!("Key buffer received: {:?}", keys);
}
