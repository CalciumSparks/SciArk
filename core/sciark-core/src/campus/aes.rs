//! Minimal AES-128 encryption plus CFB128 mode, used only for the wengine WebVPN
//! token scheme.
//!
//! The core deliberately has no crypto dependency: the token only needs
//! `hex(key) + hex(AES-128-CFB(key = iv = key, plaintext = target_host))`, and the
//! implementation below is validated against the FIPS-197 AES-128 vector and the two
//! WebVPN reference vectors in `tests/m2_4.rs`.

/// Standard AES S-box (FIPS-197, Figure 7).
const SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

/// Round constants for AES-128 key expansion.
const RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

fn xtime(value: u8) -> u8 {
    (value << 1) ^ if value & 0x80 != 0 { 0x1b } else { 0x00 }
}

fn sub_bytes(state: &mut [u8; 16]) {
    for byte in state.iter_mut() {
        *byte = SBOX[*byte as usize];
    }
}

fn shift_rows(state: &mut [u8; 16]) {
    let copy = *state;
    // Row `r` (indices r, r+4, r+8, r+12) rotates left by `r` columns.
    for row in 1..4 {
        for column in 0..4 {
            state[row + 4 * column] = copy[row + 4 * ((column + row) % 4)];
        }
    }
}

fn mix_columns(state: &mut [u8; 16]) {
    for column in 0..4 {
        let index = column * 4;
        let a0 = state[index];
        let a1 = state[index + 1];
        let a2 = state[index + 2];
        let a3 = state[index + 3];
        let all = a0 ^ a1 ^ a2 ^ a3;
        state[index] ^= all ^ xtime(a0 ^ a1);
        state[index + 1] ^= all ^ xtime(a1 ^ a2);
        state[index + 2] ^= all ^ xtime(a2 ^ a3);
        state[index + 3] ^= all ^ xtime(a3 ^ a0);
    }
}

fn add_round_key(state: &mut [u8; 16], round_key: &[u8]) {
    for (byte, key) in state.iter_mut().zip(round_key.iter()) {
        *byte ^= key;
    }
}

/// FIPS-197 key schedule: 11 round keys of 16 bytes each.
fn expand_key(key: &[u8; 16]) -> [u8; 176] {
    let mut words = [0u8; 176];
    words[..16].copy_from_slice(key);
    for word in 4..44 {
        let mut temp = [
            words[(word - 1) * 4],
            words[(word - 1) * 4 + 1],
            words[(word - 1) * 4 + 2],
            words[(word - 1) * 4 + 3],
        ];
        if word % 4 == 0 {
            temp.rotate_left(1);
            for byte in temp.iter_mut() {
                *byte = SBOX[*byte as usize];
            }
            temp[0] ^= RCON[word / 4 - 1];
        }
        for index in 0..4 {
            words[word * 4 + index] = words[(word - 4) * 4 + index] ^ temp[index];
        }
    }
    words
}

/// Encrypt one 16-byte block with AES-128.
pub fn encrypt_block(key: &[u8; 16], block: &[u8; 16]) -> [u8; 16] {
    let round_keys = expand_key(key);
    let mut state = *block;
    add_round_key(&mut state, &round_keys[..16]);
    for round in 1..10 {
        sub_bytes(&mut state);
        shift_rows(&mut state);
        mix_columns(&mut state);
        add_round_key(&mut state, &round_keys[round * 16..(round + 1) * 16]);
    }
    sub_bytes(&mut state);
    shift_rows(&mut state);
    add_round_key(&mut state, &round_keys[160..176]);
    state
}

/// CFB128 encryption with `iv = key`; returns the ciphertext bytes.
pub fn encrypt_cfb(key: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
    let mut feedback = *key;
    let mut ciphertext = Vec::with_capacity(plaintext.len());
    for chunk in plaintext.chunks(16) {
        let keystream = encrypt_block(key, &feedback);
        let mut block = [0u8; 16];
        for (index, byte) in chunk.iter().enumerate() {
            block[index] = byte ^ keystream[index];
        }
        ciphertext.extend_from_slice(&block[..chunk.len()]);
        if chunk.len() == 16 {
            feedback = block;
        }
    }
    ciphertext
}

/// Hex-encode bytes with lowercase digits (Node's `Buffer.toString('hex')`).
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/// wengine token: `hex(key) + hex(AES-128-CFB(key = iv = key, plaintext = host))`.
pub fn webvpn_token(key: &[u8; 16], host: &str) -> String {
    let mut token = hex(key);
    token.push_str(&hex(&encrypt_cfb(key, host.as_bytes())));
    token
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(hex_str: &str) -> Vec<u8> {
        assert_eq!(hex_str.len() % 2, 0, "odd hex length");
        (0..hex_str.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex_str[index..index + 2], 16).expect("hex"))
            .collect()
    }

    fn block(hex_str: &str) -> [u8; 16] {
        bytes(hex_str).try_into().expect("16 bytes")
    }

    #[test]
    fn fips_197_aes_128_vector() {
        let key = block("000102030405060708090a0b0c0d0e0f");
        let plaintext = block("00112233445566778899aabbccddeeff");
        assert_eq!(
            hex(&encrypt_block(&key, &plaintext)),
            "69c4e0d86a7b0430d8cdb78070b4c55a"
        );
    }

    #[test]
    fn cfb128_matches_the_webvpn_reference_tokens() {
        let key = b"wrdvpnisthebest!";
        assert_eq!(
            webvpn_token(key, "www.webofscience.com"),
            "77726476706e69737468656265737421e7e056d230356a5f781b8aa59d5b20301c1db852"
        );
        assert_eq!(
            webvpn_token(key, "library.qust.edu.cn"),
            "77726476706e69737468656265737421fcfe438e2622711e6f1d9ab8d6502720771750"
        );
    }
}
