//! A simple XOR-based encryption module.

const XOR_KEY: &[u8] = b"a_very_secret_key";

/// Encrypts or decrypts the given data using a repeating XOR cipher.
///
/// # Arguments
///
/// * `data` - The data to be encrypted or decrypted.
///
/// # Returns
///
/// The encrypted or decrypted data as a `heapless::String`.
pub fn xor_cipher(data: &[u8]) -> heapless::Vec<u8, 128> {
    let mut result = heapless::Vec::<u8, 128>::new();
    for (i, byte) in data.iter().enumerate() {
        let key_byte = XOR_KEY[i % XOR_KEY.len()];
        result.push(byte ^ key_byte).unwrap();
    }
    result
}
