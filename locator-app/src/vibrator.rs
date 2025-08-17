use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::{Channel, Sender};
use embassy_time::{Duration, Timer};
use esp_hal::gpio::Output;

#[derive(Clone, Copy, Debug)]
pub enum VibratorEvent {
    Touch,
    Message,
    Alert,
    Sent,
    Call,
    SetEnabled(bool),
}

#[derive(Clone)]
pub struct VibratorClient<'a> {
    sender: Sender<'a, CriticalSectionRawMutex, VibratorEvent, 10>,
}

impl<'a> VibratorClient<'a> {
    pub fn new(channel: &'a Channel<CriticalSectionRawMutex, VibratorEvent, 10>) -> Self {
        Self {
            sender: channel.sender(),
        }
    }

    pub async fn vibrate_touch(&self, msg: &str) {
        log::info!("Vibration (touch): {}", msg);
        self.sender.send(VibratorEvent::Touch).await;
    }

    pub async fn vibrate_message(&self, msg: &str) {
        log::info!("Vibration (message): {}", msg);
        self.sender.send(VibratorEvent::Message).await;
    }

    pub async fn vibrate_alert(&self, msg: &str) {
        log::info!("Vibration (alert): {}", msg);
        self.sender.send(VibratorEvent::Alert).await;
    }

    pub async fn vibrate_sent(&self, msg: &str) {
        log::info!("Vibration (sent): {}", msg);
        self.sender.send(VibratorEvent::Sent).await;
    }

    pub async fn vibrate_call(&self, msg: &str) {
        log::info!("Vibration (call): {}", msg);
        self.sender.send(VibratorEvent::Call).await;
    }

    pub async fn set_enabled(&self, enabled: bool) {
        self.sender.send(VibratorEvent::SetEnabled(enabled)).await;
    }
}

/// Represents a vibration motor connected to a GPIO pin.
pub struct Vibrator<'a> {
    pin: Output<'a>,
    enabled: bool,
}

impl<'a> Vibrator<'a> {
    /// Creates a new Vibrator.
    /// The pin should be configured as a push-pull output.
    pub fn new(pin: Output<'a>) -> Self {
        Self { pin, enabled: true }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    async fn buzz(&mut self, duration_ms: u64) {
        if self.enabled {
            self.pin.set_high();
            Timer::after(Duration::from_millis(duration_ms)).await;
            self.pin.set_low();
        }
    }

    /// A short, single buzz for haptic feedback on touch.
    pub async fn vibrate_touch(&mut self) {
        self.buzz(13).await;
    }

    /// A pattern for a new message notification.
    pub async fn vibrate_message(&mut self) {
        self.buzz(100).await;
        Timer::after(Duration::from_millis(100)).await;
        self.buzz(100).await;
    }

    /// A more insistent pattern for a general alert.
    pub async fn vibrate_alert(&mut self) {
        for _ in 0..3 {
            self.buzz(100).await;
            Timer::after(Duration::from_millis(100)).await;
        }
    }

    /// A short, triple buzz for message sent confirmation.
    pub async fn vibrate_sent(&mut self) {
        for _ in 0..3 {
            self.buzz(20).await;
            Timer::after(Duration::from_millis(40)).await;
        }
    }

    /// A continuous, repeating pattern for an incoming call.
    /// This will run for 5 seconds.
    pub async fn vibrate_call(&mut self) {
        for _ in 0..5 {
            self.buzz(500).await;
            Timer::after(Duration::from_millis(500)).await;
        }
    }
}
