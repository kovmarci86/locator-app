#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those     holding buffers for the duration of a data transfer."
)]

use alloc::rc::Rc;
use embassy_executor::Spawner;
use embassy_futures::select::{select, Either};
use embassy_sync::rwlock::RwLock;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
use embassy_time::{Duration, Instant, Ticker, Timer};
use esp_backtrace as _;
use esp_hal::gpio::Pin;
use esp_hal::{
    clock::CpuClock,
    dma::{DmaRxBuf, DmaTxBuf},
    dma_buffers,
    gpio::{Input, InputConfig, Level, Output, OutputConfig},
    i2c::master::I2c,
    spi::{
        master::{Config, Spi},
        Mode,
    },
    time::Rate,
    timer::{systimer::SystemTimer, timg::TimerGroup, OneShotTimer},
};

use log::info;
use t_deck_pro_lora_async::lora::{LoraConfig, LoraRadio};

use embedded_bus_async::i2c::RwLockI2cDevice;
use locator_app::config::{Config as AppConfig, ConfigManager};
use locator_app::spibus::RwLockDevice;
use locator_app::{
    model::{
        AppState, AppView, BatteryState, CallSign, Friend, GpsPowerState, GpsTaskEvent,
        KeyboardControl, Message, Sender,
    },
    presenter::Presenter,
    vibrator::{Vibrator, VibratorClient, VibratorEvent},
};
use t_deck_pro_battery_async::{BatteryData, BatteryService};
use t_deck_pro_epd_async::EInkDisplay;
use t_deck_pro_gps_async::Gps;
use t_deck_pro_keyboard_async::keyboard::KeyboardController;
use t_deck_pro_touch_async::touch::TouchController;

extern crate alloc;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

pub mod main_components;
pub mod state_handlers;
use main_components::{drawing, state_update, tasks};
use sx126x_async::op::{LoRaBandWidth, LoRaSpreadFactor, LoraCodingRate};

#[esp_hal_embassy::main]
async fn main(spawner: Spawner) {
    esp_println::logger::init_logger(log::LevelFilter::Debug);
    info!("Logger initialized");

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::_160MHz);
    let peripherals = esp_hal::init(config);
    info!("Peripherals initialized");
    esp_alloc::heap_allocator!(size: 64 * 1024);

    let timer0 = SystemTimer::new(peripherals.SYSTIMER);
    esp_hal_embassy::init(timer0.alarm0);

    let timer_group0 = TimerGroup::new(peripherals.TIMG0);
    let epd_dc = Output::new(peripherals.GPIO35, Level::Low, OutputConfig::default());
    let epd_busy = Input::new(peripherals.GPIO37, InputConfig::default());
    let shared_rst = Output::new(peripherals.GPIO45, Level::High, OutputConfig::default());

    let i2c_scl = peripherals.GPIO14;
    let i2c_sda = peripherals.GPIO13;
    let touch_int = Input::new(peripherals.GPIO12, InputConfig::default());

    let sclk = peripherals.GPIO36;
    let mosi = peripherals.GPIO33;
    let miso = peripherals.GPIO47;
    let epd_cs = Output::new(peripherals.GPIO34, Level::High, OutputConfig::default());
    let sd_mmc_cs = Output::new(peripherals.GPIO48, Level::High, OutputConfig::default());

    let dma_channel = peripherals.DMA_CH0;
    let (rx_buffer, rx_descriptors, tx_buffer, tx_descriptors) = dma_buffers!(32000);
    let dma_rx_buf = DmaRxBuf::new(rx_descriptors, rx_buffer).unwrap();
    let dma_tx_buf = DmaTxBuf::new(tx_descriptors, tx_buffer).unwrap();

    let storage = esp_storage::FlashStorage::new();
    let mut config_manager = ConfigManager::new(storage);
    let app_config = config_manager.load().unwrap_or_else(|_err| {
        log::error!("Failed to load config, using default.");
        let config = AppConfig::default();
        if config_manager.save(&config).is_err() {
            log::error!("Failed to save default config.");
        }
        config
    });

    let spi = Spi::new(
        peripherals.SPI2,
        Config::default()
            .with_frequency(Rate::from_mhz(4))
            .with_mode(Mode::_0),
    )
    .unwrap()
    .with_sck(sclk)
    .with_mosi(mosi)
    .with_miso(miso)
    .with_dma(dma_channel)
    .with_buffers(dma_rx_buf, dma_tx_buf)
    .into_async();
    let rwlock_spi_bus = Rc::new(RwLock::new(spi));
    // Using alarm1 instead of alarm0
    let mut epd_spi = RwLockDevice::new(
        rwlock_spi_bus.clone(),
        epd_cs,
        OneShotTimer::new(timer_group0.timer1).into_async(),
    );

    let _sdmmc_spi = RwLockDevice::new(
        rwlock_spi_bus.clone(),
        sd_mmc_cs,
        OneShotTimer::new(timer_group0.timer0).into_async(),
    );
    // let mut bus = Bus::new(sdmmc_spi, ).map_err(|e| format!("{:?}", e))?;
    // let mut sd = SD::init(sdmmc_spi, card).await.map_err(|e| format!("{:?}", e))?;

    let i2c_config = esp_hal::i2c::master::Config::default().with_frequency(Rate::from_khz(100));

    let i2c = I2c::new(peripherals.I2C0, i2c_config)
        .unwrap()
        .with_sda(i2c_sda)
        .with_scl(i2c_scl)
        .into_async();
    let i2c_refcell = Rc::new(RwLock::new(i2c));
    let touch_i2c = RwLockI2cDevice::new(i2c_refcell.clone());
    let gps_tx = peripherals.GPIO43.degrade();
    let gps_rx = peripherals.GPIO44.degrade();
    let gps_enable_pin = Output::new(peripherals.GPIO39, Level::High, OutputConfig::default());
    let gps = Gps::new(peripherals.UART1, gps_tx, gps_rx, gps_enable_pin);

    static GPS_EVENT_CHANNEL: Channel<CriticalSectionRawMutex, GpsTaskEvent, 10> = Channel::new();
    static GPS_POWER_STATE_CHANNEL: Channel<CriticalSectionRawMutex, GpsPowerState, 1> =
        Channel::new();
    spawner
        .spawn(tasks::gps_task(
            gps,
            &GPS_EVENT_CHANNEL,
            &GPS_POWER_STATE_CHANNEL,
        ))
        .unwrap();

    let keyboard_i2c = RwLockI2cDevice::new(i2c_refcell.clone());
    let keyboard_int = Input::new(peripherals.GPIO15, InputConfig::default());
    let keyboard_controller = KeyboardController::new(keyboard_i2c, keyboard_int, None);

    let battery_i2c = RwLockI2cDevice::new(i2c_refcell);
    let mut battery_service = BatteryService::new(battery_i2c);
    static BATTERY_CHANNEL: Channel<CriticalSectionRawMutex, BatteryData, 1> = Channel::new();
    static GESTURE_CHANNEL: Channel<CriticalSectionRawMutex, locator_app::gestures::Gesture, 5> =
        Channel::new();
    static KEY_BUFFER_CHANNEL: Channel<CriticalSectionRawMutex, heapless::Vec<char, 12>, 5> =
        Channel::new();
    static KEYBOARD_CONTROL_CHANNEL: Channel<CriticalSectionRawMutex, KeyboardControl, 1> =
        Channel::new();
    static LORA_RX_CHANNEL: Channel<CriticalSectionRawMutex, Message, 10> = Channel::new();
    static LORA_TX_CHANNEL: Channel<CriticalSectionRawMutex, Message, 10> = Channel::new();
    static VIBRATOR_CHANNEL: Channel<CriticalSectionRawMutex, VibratorEvent, 10> = Channel::new();

    Timer::after(Duration::from_millis(10)).await;

    let mut touch_controller = TouchController::new(touch_i2c, touch_int, Some(shared_rst));
    match touch_controller.init().await {
        Ok(_) => log::debug!("Touch controller initialized."),
        Err(_) => log::warn!("Error initializing touch controller."),
    };
    let battery_data = battery_service.measure().await.ok();

    spawner
        .spawn(tasks::i2c_service_task(
            battery_service,
            &BATTERY_CHANNEL,
            touch_controller,
            &GESTURE_CHANNEL,
            keyboard_controller,
            &KEY_BUFFER_CHANNEL,
            &KEYBOARD_CONTROL_CHANNEL,
        ))
        .unwrap();

    let lora_cs = Output::new(peripherals.GPIO3, Level::High, OutputConfig::default());
    let lora_busy = Input::new(peripherals.GPIO6, InputConfig::default());
    let lora_rst = Output::new(peripherals.GPIO4, Level::High, OutputConfig::default());
    let lora_int = Input::new(peripherals.GPIO5, InputConfig::default());
    let lora_en = Output::new(peripherals.GPIO46, Level::High, OutputConfig::default());
    let timer_group1 = TimerGroup::new(peripherals.TIMG1);
    let lora_spi = RwLockDevice::new(
        rwlock_spi_bus,
        lora_cs,
        OneShotTimer::new(timer_group1.timer0).into_async(),
    );
    let mut lora = LoraRadio::new(lora_spi, lora_rst, lora_int, lora_busy, lora_en);
    if let Err(err) = lora
        .init(&LoraConfig {
            spreading_factor: LoRaSpreadFactor::SF11,
            bandwidth: LoRaBandWidth::BW125,
            coding_rate: LoraCodingRate::CR4_8,
            pa_duty_cycle: 0x04,
            hp_max: 0x07,
            sync_word: 0x1424, // private network
        })
        .await
    {
        log::error!("Lora error: {err:?}");
    } else {
        info!("LoRa initialized successfully.");
    }

    let mut display = EInkDisplay::new(epd_dc, epd_busy, None, 240, 320, true);
    let _ = display.init(&mut epd_spi).await.ok();

    use bm_data::BOUNDING_BOX;
    use oorandom::Rand32;
    let mut rng = Rand32::new(Instant::now().as_ticks());

    spawner
        .spawn(tasks::lora_task(
            lora,
            &LORA_TX_CHANNEL,
            &LORA_RX_CHANNEL,
            app_config.callsign.clone(),
        ))
        .unwrap();

    Timer::after(Duration::from_millis(100)).await;

    let mut state = AppState::new(&app_config, battery_data.map(|it| BatteryState::new(it)));
    if state.settings.demo_simulation_enabled {
        let friends = [
            ("ALICE", 0x1111),
            ("BOB", 0x2222),
            ("CHARLIE", 0x3333),
            ("DAVID", 0x4444),
            ("EVE", 0x5555),
            ("FRANK", 0x6666),
            ("GRACE", 0x7777),
            ("HEIDI", 0x8888),
            ("IVAN", 0x9999),
            ("JUDY", 0xAAAA),
        ];

        for (name, id) in friends.iter() {
            let callsign = CallSign {
                name: heapless::String::try_from(*name).unwrap(),
                id: *id,
            };
            let lat =
                BOUNDING_BOX.min_y + rng.rand_float() * (BOUNDING_BOX.max_y - BOUNDING_BOX.min_y);
            let lon =
                BOUNDING_BOX.min_x + rng.rand_float() * (BOUNDING_BOX.max_x - BOUNDING_BOX.min_x);
            let distance = locator_app::model::haversine_distance_internal(
                40.786351,
                -119.206501,
                lat as f64,
                lon as f64,
            );
            state
                .add_friend(Friend {
                    id: callsign.clone(),
                    distance: distance as u32,
                })
                .unwrap();
            state.update_friend_location(locator_app::model::FriendLocation {
                friend_id: callsign,
                latitude: lat as f64,
                longitude: lon as f64,
            });
        }

        let messages = [
            ("ALICE", "Hey, are you at the effigy?"),
            ("BOB", "Let's meet at the temple at 9."),
            ("CHARLIE", "The man burns in 24 hours!"),
            ("DAVID", "I'm heading to the trash fence."),
            ("EVE", "Lost my keys, have you seen them?"),
            ("FRANK", "The sound system at DISTRIKT is amazing."),
            ("GRACE", "Sunrise at Robot Heart was magical."),
            ("HEIDI", "Let's go on an art car adventure!"),
            ("IVAN", "I'm at the center camp cafe."),
            ("JUDY", "The stars are so clear tonight."),
            ("ALICE", "This dust is something else!"),
        ];

        for (i, (sender_name, content)) in messages.iter().enumerate() {
            let sender_callsign = state
                .friends
                .iter()
                .find(|f| f.id.name == *sender_name)
                .map(|f| f.id.clone())
                .unwrap();
            let message = Message {
                id: i as u32,
                status: locator_app::model::MessageStatus::Received,
                content: Some(heapless::String::try_from(*content).unwrap().into_bytes()),
                sender: Sender::Friend(sender_callsign.clone()),
                recipient: Some(Sender::Me),
                timestamp: 1722528000 + (i as u64 * 3600 * 6),
                location: None,
            };
            state.add_message(message).unwrap();
        }
    }

    state.set_view(AppView::Map);

    let presenter = Presenter::new();
    state.ui_actions = presenter.draw(&mut display, &mut state);

    let motor_pin = Output::new(peripherals.GPIO2, Level::Low, OutputConfig::default());
    let vibrator = Vibrator::new(motor_pin);
    let vibrator_client = VibratorClient::new(&VIBRATOR_CHANNEL);
    spawner
        .spawn(tasks::vibrator_task(vibrator, &VIBRATOR_CHANNEL))
        .unwrap();
    vibrator_client.vibrate_touch("Initial vibration").await;

    let _ = display.refresh_display(&mut epd_spi).await.ok();
    info!("Drawing complete. Entering main loop.");

    let mut last_saved_config = app_config;
    let mut location_update_ticker = Ticker::every(Duration::from_secs(30));
    let mut last_locked_state = state.locked;
    let mut last_gps_power_state = state.gps_power_state;

    loop {
        if state.locked != last_locked_state {
            if state.locked {
                state.screen_locked_at = Some(Instant::now());
                state.gps_power_state = GpsPowerState::Locked;
                location_update_ticker = Ticker::every(Duration::from_secs(120));
            } else {
                state.screen_locked_at = None;
                state.gps_power_state = GpsPowerState::Unlocked;
                location_update_ticker = Ticker::every(Duration::from_secs(30));
            }
            last_locked_state = state.locked;
        }

        if state.locked {
            if let Some(locked_at) = state.screen_locked_at {
                if locked_at.elapsed() > Duration::from_secs(60 * 60) {
                    state.gps_power_state = GpsPowerState::LockedDeepSleep;
                }
            }
        }

        if state.gps_power_state != last_gps_power_state {
            if let Err(e) = GPS_POWER_STATE_CHANNEL.try_send(state.gps_power_state) {
                log::warn!("Failed to send GPS power state command: {:?}", e);
            }
            last_gps_power_state = state.gps_power_state;
        }

        let event = select(
            select(GESTURE_CHANNEL.receive(), KEY_BUFFER_CHANNEL.receive()),
            select(
                GPS_EVENT_CHANNEL.receive(),
                select(
                    BATTERY_CHANNEL.receive(),
                    select(LORA_RX_CHANNEL.receive(), location_update_ticker.next()),
                ),
            ),
        )
        .await;

        let app_event = match event {
            Either::First(gesture_or_key) => match gesture_or_key {
                Either::First(gesture) => state_update::Event::Gesture(gesture),
                Either::Second(keys) => state_update::Event::Keyboard(keys),
            },
            Either::Second(gps_or_battery_or_lora) => match gps_or_battery_or_lora {
                Either::First(gps_event) => state_update::Event::GpsEvent(gps_event),
                Either::Second(battery_or_lora) => match battery_or_lora {
                    Either::First(battery_data) => state_update::Event::Battery(battery_data),
                    Either::Second(lora_or_ticker) => match lora_or_ticker {
                        Either::First(message) => state_update::Event::Lora(message),
                        Either::Second(_) => state_update::Event::LocationUpdate,
                    },
                },
            },
        };

        state_update::handle_event(
            &mut state,
            app_event,
            &LORA_TX_CHANNEL,
            &mut rng,
            &vibrator_client,
            &KEYBOARD_CONTROL_CHANNEL,
        )
        .await;

        if !state.locked && state.last_interaction.elapsed() > Duration::from_secs(180) {
            state.locked = true;
            state.state_changed = locator_app::model::StateChange::Full;
        }

        let current_config = AppConfig {
            callsign: state.my_callsign.clone(),
            use_metric: state.settings.unit_system == locator_app::model::UnitSystem::Metric,
            demo_simulation_enabled: state.settings.demo_simulation_enabled,
        };

        if current_config != last_saved_config {
            info!("Config changed, saving to flash");
            if let Err(err) = config_manager.save(&current_config) {
                log::error!("Failed to save config: {:?}", err);
            }
            last_saved_config = current_config;
        }

        drawing::draw_and_refresh(
            &mut state,
            &presenter,
            &mut display,
            &mut epd_spi,
            &GESTURE_CHANNEL,
            &vibrator_client,
        )
        .await;
    }
}
