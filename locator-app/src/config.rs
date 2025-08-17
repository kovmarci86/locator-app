use crate::model::CallSign;
use embassy_time::Instant;
use embedded_storage::{ReadStorage, Storage};
use postcard::{from_bytes_cobs, to_slice_cobs};
use serde::{Deserialize, Serialize};

const MAGIC: u32 = 0xDEADBEEF;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Config {
    pub callsign: CallSign,
    pub use_metric: bool,
    pub demo_simulation_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        use oorandom::Rand32;
        let mut rng = Rand32::new(Instant::now().as_micros()); // we can use a fixed seed here, it will be overwritten
        let random_char = (b'A' + (rng.rand_u32() % 26) as u8) as char;
        let mut my_name = heapless::String::try_from("Dusty_").unwrap();
        my_name.push(random_char).unwrap();
        let mac = esp_hal::efuse::Efuse::mac_address();
        let id: u16 =
            u16::from_be_bytes([mac[0], mac[1].wrapping_add((rng.rand_u32() % 255u32) as _)]);
        Self {
            callsign: CallSign { name: my_name, id },
            use_metric: true,
            demo_simulation_enabled: true,
        }
    }
}

pub struct ConfigManager<S>
where
    S: Storage,
    S: ReadStorage,
{
    storage: S,
    storage_addr: u32,
}

impl<S> ConfigManager<S>
where
    S: Storage + ReadStorage,
{
    pub fn new(mut storage: S) -> Self
    where
        <S as ReadStorage>::Error: core::fmt::Debug,
    {
        let mut buffer = [0u8; esp_bootloader_esp_idf::partitions::PARTITION_TABLE_MAX_LEN];
        let pt =
            esp_bootloader_esp_idf::partitions::read_partition_table(&mut storage, &mut buffer)
                .unwrap();

        let mut nvs_partition = None;
        for i in 0..pt.len() {
            let p = pt.get_partition(i).unwrap();
            if p.label().starts_with(b"data") {
                nvs_partition = Some(p);
            }
        }

        let nvs_partition = nvs_partition.expect("Data partition not found");
        let storage_addr = nvs_partition.offset();
        log::info!("Storage address: 0x{:x}", storage_addr);

        Self {
            storage,
            storage_addr,
        }
    }

    pub fn load(&mut self) -> Result<Config, ()> {
        let mut config_buf = [0u8; 512];
        self.storage
            .read(self.storage_addr, &mut config_buf)
            .map_err(|_| ())?;

        if u32::from_le_bytes(config_buf[0..4].try_into().unwrap()) == MAGIC {
            log::info!("Found magic, loading config");
            let config = from_bytes_cobs(&mut config_buf[4..]).map_err(|_| ())?;
            Ok(config)
        } else {
            log::info!("Magic not found, creating default config");
            let config = Config::default();
            self.save(&config)?;
            Ok(config)
        }
    }

    pub fn save(&mut self, config: &Config) -> Result<(), ()> {
        let mut config_buf = [0u8; 512];
        config_buf[0..4].copy_from_slice(&MAGIC.to_le_bytes());
        let encoded_len = to_slice_cobs(config, &mut config_buf[4..])
            .map_err(|_| ())?
            .len();
        self.storage
            .write(self.storage_addr, &config_buf[..encoded_len + 4])
            .map_err(|_| ())
    }
}
