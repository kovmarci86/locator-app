use crate::main_components::{GPS_ACTIVE_UPDATE_DELAY_MS, GPS_SLOW_UPDATE_DELAY_MS};
use embassy_futures::select::{select, Either};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
use embassy_time::{with_timeout, Duration, Instant, Ticker, Timer};
use embedded_bus_async::i2c::RwLockI2cDevice;
use esp_hal::i2c::master::I2c;
use esp_hal::spi::master::SpiDmaBus;
use esp_hal::timer::OneShotTimer;
use esp_hal::Async;
use heapless::Vec;
use locator_app::gestures::{Gesture, GestureRecognizer};
use locator_app::model::{
    CallSign, DeepSleepState, GpsPowerState, GpsStatus, GpsTaskEvent, KeyboardControl, Message,
    MessageStatus, Sender, MAX_RETRY_COUNT,
};
use locator_app::spibus::RwLockDevice;
use locator_app::vibrator::{Vibrator, VibratorEvent};
use t_deck_pro_battery_async::{BatteryData, BatteryService};
use t_deck_pro_gps_async::{Gps, PowerMode};
use t_deck_pro_keyboard_async::keyboard::{KeyState, KeyboardController, ENTER};
use t_deck_pro_lora_async::lora::LoraRadio;
use t_deck_pro_touch_async::touch::TouchController;

#[embassy_executor::task]
pub async fn vibrator_task(
    mut vibrator: Vibrator<'static>,
    channel: &'static Channel<CriticalSectionRawMutex, VibratorEvent, 10>,
) {
    loop {
        let event = channel.receive().await;
        match event {
            VibratorEvent::Touch => vibrator.vibrate_touch().await,
            VibratorEvent::Message => vibrator.vibrate_message().await,
            VibratorEvent::Alert => vibrator.vibrate_alert().await,
            VibratorEvent::Sent => vibrator.vibrate_sent().await,
            VibratorEvent::Call => vibrator.vibrate_call().await,
            VibratorEvent::SetEnabled(enabled) => vibrator.set_enabled(enabled),
        }
    }
}

#[embassy_executor::task]
pub async fn gps_task(
    mut gps: Gps<'static>,
    gps_event_channel: &'static Channel<CriticalSectionRawMutex, GpsTaskEvent, 10>,
    gps_power_state_channel: &'static Channel<CriticalSectionRawMutex, GpsPowerState, 1>,
) {
    Timer::after(Duration::from_secs(1)).await;
    log::info!("GPS task started");
    let mut current_power_state = GpsPowerState::Locked; // Start in locked state

    // Initial position acquisition
    log::info!("GPS: Initializing...");
    gps_event_channel
        .send(GpsTaskEvent::Status(GpsStatus::Initializing))
        .await;
    if let Err(e) = gps
        .set_power_mode(PowerMode::Eco {
            update_rate_ms: 2000,
        })
        .await
    {
        log::error!(
            "Failed to set GPS to normal mode for initialization: {:?}",
            e
        );
    }
    for i in 0..3 {
        match with_timeout(Duration::from_secs(100), gps.read_message()).await {
            Ok(Ok(gps_data)) => {
                log::info!("Initial GPS reading {}/3: {:?}", i + 1, gps_data);
                if i == 2 {
                    log::info!("Sending initial GPS data to main task");
                    gps_event_channel.send(GpsTaskEvent::Data(gps_data)).await;
                }
            }
            _ => {
                log::warn!("Failed to get initial GPS reading.");
                if let Err(_err) = gps.recovery().await {
                    log::warn!("Error reported during GPS recovery.");
                }
            }
        }
    }
    log::info!("GPS: Initialization complete");

    loop {
        match current_power_state {
            GpsPowerState::Unlocked => {
                log::info!("GPS: Entering Unlocked state");
                gps_event_channel
                    .send(GpsTaskEvent::Status(GpsStatus::Unlocked))
                    .await;
                if let Err(e) = gps
                    .set_power_mode(PowerMode::Eco {
                        update_rate_ms: GPS_ACTIVE_UPDATE_DELAY_MS,
                    })
                    .await
                {
                    log::error!("Failed to set GPS to unlocked mode: {:?}", e);
                }
                match select(gps.read_message(), gps_power_state_channel.receive()).await {
                    Either::First(gps_result) => {
                        if let Ok(gps_data) = gps_result {
                            log::info!("GPS: Sending data from unlocked state");
                            gps_event_channel.send(GpsTaskEvent::Data(gps_data)).await;
                        }
                    }
                    Either::Second(new_state) => {
                        log::info!("GPS: Received new power state: {:?}", new_state);
                        current_power_state = new_state;
                    }
                }
            }
            GpsPowerState::Locked => {
                log::info!("GPS: Entering Locked state");
                gps_event_channel
                    .send(GpsTaskEvent::Status(GpsStatus::Locked))
                    .await;
                if let Err(e) = gps
                    .set_power_mode(PowerMode::Eco {
                        update_rate_ms: GPS_SLOW_UPDATE_DELAY_MS,
                    })
                    .await
                {
                    log::error!("Failed to set GPS to locked mode: {:?}", e);
                }
                match select(gps.read_message(), gps_power_state_channel.receive()).await {
                    Either::First(gps_result) => {
                        if let Ok(gps_data) = gps_result {
                            log::info!("GPS: Sending data from locked state");
                            gps_event_channel.send(GpsTaskEvent::Data(gps_data)).await;
                        }
                    }
                    Either::Second(new_state) => {
                        log::info!("GPS: Received new power state: {:?}", new_state);
                        current_power_state = new_state;
                    }
                }
            }
            GpsPowerState::LockedDeepSleep => {
                log::info!("GPS: Entering Deep Sleep state");
                gps_event_channel
                    .send(GpsTaskEvent::Status(GpsStatus::DeepSleep(
                        DeepSleepState::Sleeping,
                    )))
                    .await;
                if let Err(e) = gps.set_power_mode(PowerMode::SoftwareStandby).await {
                    log::error!("Failed to set GPS to standby: {:?}", e);
                }

                let mut deep_sleep_ticker = Ticker::every(Duration::from_secs(10 * 60));
                loop {
                    match select(deep_sleep_ticker.next(), gps_power_state_channel.receive()).await
                    {
                        Either::First(_) => {
                            log::info!("GPS: Waking from deep sleep to acquire fix");
                            gps_event_channel
                                .send(GpsTaskEvent::Status(GpsStatus::DeepSleep(
                                    DeepSleepState::AcquiringFix,
                                )))
                                .await;
                            if let Err(e) = gps.set_power_mode(PowerMode::Normal).await {
                                log::error!("Failed to wake GPS from standby: {:?}", e);
                            }

                            for i in 0..3 {
                                match with_timeout(Duration::from_secs(5), gps.read_message()).await
                                {
                                    Ok(Ok(gps_data)) => {
                                        if i == 2 {
                                            log::info!("GPS: Sending data from deep sleep");
                                            gps_event_channel
                                                .send(GpsTaskEvent::Data(gps_data))
                                                .await;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            log::info!("GPS: Going back to deep sleep");
                            gps_event_channel
                                .send(GpsTaskEvent::Status(GpsStatus::DeepSleep(
                                    DeepSleepState::Sleeping,
                                )))
                                .await;
                            if let Err(e) = gps.set_power_mode(PowerMode::SoftwareStandby).await {
                                log::error!("Failed to put GPS back to standby: {:?}", e);
                            }
                        }
                        Either::Second(new_state) => {
                            log::info!("GPS: Received new power state: {:?}", new_state);
                            current_power_state = new_state;
                            break;
                        }
                    }
                }
            }
        }
    }
}

pub type AppLoraRadio<'a> =
    LoraRadio<'a, RwLockDevice<'a, SpiDmaBus<'a, Async>, OneShotTimer<'a, Async>>>;

#[embassy_executor::task]
pub async fn i2c_service_task(
    mut battery_service: BatteryService<
        RwLockI2cDevice<I2c<'static, Async>, esp_hal::i2c::master::Error>,
        esp_hal::i2c::master::Error,
    >,
    battery_channel: &'static Channel<CriticalSectionRawMutex, BatteryData, 1>,
    mut touch_controller: TouchController<
        'static,
        RwLockI2cDevice<I2c<'static, Async>, esp_hal::i2c::master::Error>,
        esp_hal::i2c::master::Error,
    >,
    gesture_channel: &'static Channel<CriticalSectionRawMutex, Gesture, 5>,
    mut keyboard_controller: KeyboardController<
        'static,
        RwLockI2cDevice<I2c<'static, Async>, esp_hal::i2c::master::Error>,
        esp_hal::i2c::master::Error,
    >,
    key_buffer_channel: &'static Channel<CriticalSectionRawMutex, Vec<char, 12>, 5>,
    keyboard_control_channel: &'static Channel<CriticalSectionRawMutex, KeyboardControl, 1>,
) {
    let _ = keyboard_controller.init().await;

    let battery_fut = async {
        let mut battery_ticker = Ticker::every(Duration::from_secs(60));
        loop {
            battery_ticker.next().await;

            log::trace!("Enabling battery ADC for measurement");
            if let Err(e) = battery_service.enable_adc().await {
                log::error!("Failed to enable battery ADC: {:?}", e);
                Timer::after(Duration::from_secs(5)).await;
                continue;
            }

            Timer::after(Duration::from_secs(5)).await;

            match battery_service.measure().await {
                Ok(status) => {
                    log::trace!("Battery status: {:?}", status);
                    if let Err(err) = battery_channel.try_send(status) {
                        log::warn!("Error delivering battery update: {err:?}");
                    }
                }
                Err(e) => {
                    log::error!("Failed to read battery status: {:?}", e);
                }
            }

            log::trace!("Disabling battery ADC");
            if let Err(e) = battery_service.disable_adc().await {
                log::error!("Failed to disable battery ADC: {:?}", e);
            }
        }
    };

    let touch_fut = async {
        let mut gesture_recognizer = GestureRecognizer::new();
        loop {
            match touch_controller.read_touches().await {
                Ok(touches) => {
                    if let Some(gesture) = gesture_recognizer.update(&touches) {
                        if let Err(err) = gesture_channel.try_send(gesture) {
                            log::debug!("Error delivering gesture: {err:?}");
                        }
                    }
                }
                Err(e) => log::warn!("Failed to read touches: {:?}", e),
            }
        }
    };

    let keyboard_fut = async {
        loop {
            let mut keys: Vec<char, 12> = Vec::new();

            loop {
                let timer = Timer::after(Duration::from_millis(700));
                let key_event_fut = keyboard_controller.read_key_events();
                let control_fut = keyboard_control_channel.receive();

                match select(select(key_event_fut, control_fut), timer).await {
                    Either::First(Either::First(Ok(events))) => {
                        for event in events {
                            if event.state == KeyState::Up {
                                keys.push(event.key).ok();
                                if event.key == ENTER || keys.is_full() {
                                    break;
                                }
                            }
                        }
                        if !keys.is_empty() && keys.contains(&ENTER) || keys.is_full() {
                            break;
                        }
                    }
                    Either::First(Either::Second(control_event)) => {
                        let KeyboardControl::Flush = control_event;
                        keys.push(ENTER).ok();
                        break;
                    }
                    _ => {
                        // Timer elapsed or error
                        break;
                    }
                }
            }

            if !keys.is_empty() {
                if let Err(err) = key_buffer_channel.try_send(keys) {
                    log::debug!("Error delivering key buffer: {err:?}");
                }
            }
        }
    };

    embassy_futures::join::join3(touch_fut, keyboard_fut, battery_fut).await;
}

#[embassy_executor::task]
pub async fn lora_task(
    mut lora: AppLoraRadio<'static>,
    tx_channel: &'static Channel<CriticalSectionRawMutex, Message, 10>,
    rx_channel: &'static Channel<CriticalSectionRawMutex, Message, 10>,
    my_callsign: CallSign,
) {
    struct SentMessage {
        message: Message,
        sent_at: Instant,
    }
    let mut sent_messages: Vec<SentMessage, 10> = Vec::new();
    let mut buffer = [0u8; 255];

    loop {
        let mut received_message = None;
        let mut sent_message = None;

        match select(tx_channel.receive(), lora.receive(&mut buffer)).await {
            Either::First(message) => sent_message = Some(message),
            Either::Second(receive_result) => match receive_result {
                Ok(_) => {
                    log::trace!("Received bytes: {:?}", buffer);
                    match postcard::from_bytes::<Message>(&buffer) {
                        Ok(message) => received_message = Some(message),
                        Err(e) => log::error!("Failed to deserialize lora message: {:?}", e),
                    }
                }
                Err(e) => log::error!("Error receiving LoRa message: {:?}", e),
            },
        }

        if let Some(mut message) = sent_message {
            log::info!("Received message from TX channel: {:?}", message);
            if message.sender == Sender::Me {
                message.sender = Sender::Friend(my_callsign.clone());
            }

            if message.status == MessageStatus::PleaseAck {
                if !sent_messages.iter().any(|m| m.message.id == message.id) {
                    let mut msg_to_store = message.clone();
                    msg_to_store.status = MessageStatus::Sending { retry_count: 0 };
                    sent_messages
                        .push(SentMessage {
                            message: msg_to_store,
                            sent_at: Instant::now(),
                        })
                        .ok();
                }
            }

            log::info!("Sending LoRa message: {:?}", &message);
            match postcard::to_slice(&message, &mut buffer) {
                Ok(encoded) => {
                    log::info!(
                        "Serialized message: {:?}. length: {:?}",
                        encoded,
                        encoded.len()
                    );
                    if let Err(result) = lora.send(encoded).await {
                        log::warn!("Error sending lora message: {:?}", result);
                    } else {
                        log::info!("LoRa message sent");
                    }
                }
                Err(e) => log::error!("Failed to serialize lora message: {:?}", e),
            }
        }

        if let Some(mut message) = received_message {
            if let Sender::Friend(callsign) = &message.sender {
                if *callsign == my_callsign {
                    log::info!("Dropping received message from self: {:?}", &message);
                    continue;
                }
            }

            if message.status == MessageStatus::Acnowledged {
                sent_messages.retain(|m| m.message.id != message.id);
            }

            if message.status == MessageStatus::PleaseAck {
                let ack_message = Message {
                    id: message.id,
                    status: MessageStatus::Acnowledged,
                    content: None,
                    sender: Sender::Friend(my_callsign.clone()),
                    recipient: Some(message.sender.clone()),
                    timestamp: 0,
                    location: None,
                };
                if message
                    .recipient
                    .as_ref()
                    .map(|recipient| {
                        if let Sender::Friend(call_sign) = recipient {
                            &my_callsign == call_sign
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false)
                {
                    let mut ack_buffer = [0u8; 255];
                    match postcard::to_slice(&ack_message, &mut ack_buffer) {
                        Ok(encoded) => {
                            if let Err(e) = lora.send(encoded).await {
                                log::error!("Failed to send ACK: {:?}", e);
                            } else {
                                log::info!("Sent ACK for message {}", message.id);
                            }
                        }
                        Err(e) => log::error!("Failed to serialize ACK: {:?}", e),
                    }
                    message.status = MessageStatus::Received;
                } else {
                    log::debug!("Not sending ACK for message {:?}", message);
                }
            }

            if let Err(err) = rx_channel.try_send(message) {
                log::warn!("Error forwarding received LoRa message: {:?}", err);
            }
        }

        let mut messages_to_resend = Vec::<Message, 10>::new();
        let mut messages_to_fail = Vec::<Message, 10>::new();
        sent_messages.retain_mut(|sent_message| {
            if sent_message.sent_at.elapsed() > Duration::from_secs(15) {
                if let MessageStatus::Sending {
                    ref mut retry_count,
                } = sent_message.message.status
                {
                    if *retry_count < MAX_RETRY_COUNT {
                        *retry_count += 1;
                        sent_message.sent_at = Instant::now();
                        messages_to_resend.push(sent_message.message.clone()).ok();
                        true
                    } else {
                        messages_to_fail.push(sent_message.message.clone()).ok();
                        false
                    }
                } else {
                    true
                }
            } else {
                true
            }
        });

        for mut message in messages_to_resend {
            let mut status_update_message = message.clone();
            status_update_message.content = None;
            if let Err(e) = rx_channel.try_send(status_update_message) {
                log::error!("Failed to send status update to main task: {:?}", e);
            }

            message.status = MessageStatus::PleaseAck;
            if let Err(e) = tx_channel.try_send(message) {
                log::error!("Failed to resend message: {:?}", e);
            }
        }

        for mut message in messages_to_fail {
            message.status = MessageStatus::Failed;
            if let Err(e) = rx_channel.try_send(message) {
                log::error!("Failed to notify main task of failed message: {:?}", e);
            }
        }
    }
}
