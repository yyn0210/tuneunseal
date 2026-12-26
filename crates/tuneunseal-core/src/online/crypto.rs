//! Crypto primitives used by built-in online sources.
//!
//! Protocol algorithms and constants are ported from LenoMusic (Apache-2.0):
//! NetEase weapi (AES-128-CBC x2 + RSA), Kuwo's DES variant, MD5 (Kugou CDN key)
//! and standard base64. Only what is needed for online search/direct-link
//! resolution is included; no runtime, scripts or account credentials.

// ------------------------------------------------------------------ base64

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 encoding with `=` padding.
pub(crate) fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

// ------------------------------------------------------------------ MD5

/// Compute the lowercase hex MD5 digest of `data`.
pub(crate) fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20,
        5, 9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    for block in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            *word = u32::from_le_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

// ------------------------------------------------------------------ AES-128-CBC

const AES_SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab,
    0x76, 0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4,
    0x72, 0xc0, 0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71,
    0xd8, 0x31, 0x15, 0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2,
    0xeb, 0x27, 0xb2, 0x75, 0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6,
    0xb3, 0x29, 0xe3, 0x2f, 0x84, 0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb,
    0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf, 0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45,
    0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8, 0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5,
    0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2, 0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44,
    0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73, 0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a,
    0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb, 0xe0, 0x32, 0x3a, 0x0a, 0x49,
    0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79, 0xe7, 0xc8, 0x37, 0x6d,
    0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08, 0xba, 0x78, 0x25,
    0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a, 0x70, 0x3e,
    0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e, 0xe1,
    0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb,
    0x16,
];

const AES_RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

fn aes_xtime(x: u8) -> u8 {
    (x << 1) ^ if x & 0x80 != 0 { 0x1b } else { 0 }
}

fn aes_expand_key(key: &[u8; 16]) -> [u8; 176] {
    let mut w = [0u8; 176];
    w[..16].copy_from_slice(key);
    for i in 4..44 {
        let prev = i - 1;
        let mut temp = [w[prev * 4], w[prev * 4 + 1], w[prev * 4 + 2], w[prev * 4 + 3]];
        if i % 4 == 0 {
            temp.rotate_left(1);
            for byte in &mut temp {
                *byte = AES_SBOX[*byte as usize];
            }
            temp[0] ^= AES_RCON[i / 4 - 1];
        }
        for j in 0..4 {
            w[i * 4 + j] = w[(i - 4) * 4 + j] ^ temp[j];
        }
    }
    w
}

fn aes_encrypt_block(block: &[u8; 16], round_keys: &[u8; 176]) -> [u8; 16] {
    let mut state = *block;
    for i in 0..16 {
        state[i] ^= round_keys[i];
    }
    for round in 1..=10 {
        for byte in &mut state {
            *byte = AES_SBOX[*byte as usize];
        }
        // ShiftRows (state index = row + 4 * col)
        let copy = state;
        for row in 1..4 {
            for col in 0..4 {
                state[row + 4 * col] = copy[row + 4 * ((col + row) % 4)];
            }
        }
        if round != 10 {
            // MixColumns
            for col in 0..4 {
                let i = col * 4;
                let (a0, a1, a2, a3) = (state[i], state[i + 1], state[i + 2], state[i + 3]);
                state[i] = aes_xtime(a0) ^ aes_xtime(a1) ^ a1 ^ a2 ^ a3;
                state[i + 1] = a0 ^ aes_xtime(a1) ^ aes_xtime(a2) ^ a2 ^ a3;
                state[i + 2] = a0 ^ a1 ^ aes_xtime(a2) ^ aes_xtime(a3) ^ a3;
                state[i + 3] = aes_xtime(a0) ^ a0 ^ a1 ^ a2 ^ aes_xtime(a3);
            }
        }
        let offset = round * 16;
        for i in 0..16 {
            state[i] ^= round_keys[offset + i];
        }
    }
    state
}

/// AES-128-CBC encryption with PKCS#7 padding.
pub(crate) fn aes128_cbc_encrypt(key: &[u8; 16], iv: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
    let round_keys = aes_expand_key(key);
    let pad = 16 - (plaintext.len() % 16);
    let mut data = plaintext.to_vec();
    data.extend(std::iter::repeat(pad as u8).take(pad));
    let mut prev = *iv;
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks_exact(16) {
        let mut block = [0u8; 16];
        for i in 0..16 {
            block[i] = chunk[i] ^ prev[i];
        }
        let encrypted = aes_encrypt_block(&block, &round_keys);
        out.extend_from_slice(&encrypted);
        prev = encrypted;
    }
    out
}

// ------------------------------------------------------------------ big integer / RSA

#[derive(Clone, Debug, PartialEq, Eq)]
struct Big(Vec<u32>);

impl Big {
    fn from_be_bytes(bytes: &[u8]) -> Self {
        let mut limbs = Vec::new();
        let mut end = bytes.len();
        while end > 0 {
            let start = end.saturating_sub(4);
            let mut value = 0u32;
            for byte in &bytes[start..end] {
                value = (value << 8) | *byte as u32;
            }
            limbs.push(value);
            end = start;
        }
        let mut out = Self(limbs);
        out.normalize();
        out
    }

    fn from_u32(value: u32) -> Self {
        if value == 0 {
            Self(Vec::new())
        } else {
            Self(vec![value])
        }
    }

    fn normalize(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn cmp_big(&self, other: &Self) -> std::cmp::Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }

    fn sub_assign(&mut self, other: &Self) {
        let mut borrow: i64 = 0;
        for i in 0..self.0.len() {
            let rhs = *other.0.get(i).unwrap_or(&0) as i64;
            let mut value = self.0[i] as i64 - rhs - borrow;
            if value < 0 {
                value += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            self.0[i] = value as u32;
        }
        self.normalize();
    }

    fn shift_left_one_add_bit(&mut self, bit: u32) {
        let mut carry = bit;
        for limb in &mut self.0 {
            let next = *limb >> 31;
            *limb = (*limb << 1) | carry;
            carry = next;
        }
        if carry != 0 {
            self.0.push(carry);
        }
    }

    fn mul(&self, other: &Self) -> Self {
        if self.0.is_empty() || other.0.is_empty() {
            return Self(Vec::new());
        }
        let mut out = vec![0u32; self.0.len() + other.0.len()];
        for (i, &a) in self.0.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.0.iter().enumerate() {
                let cur = out[i + j] as u64 + a as u64 * b as u64 + carry;
                out[i + j] = cur as u32;
                carry = cur >> 32;
            }
            let mut k = i + other.0.len();
            while carry != 0 {
                if k == out.len() {
                    out.push(0);
                }
                let cur = out[k] as u64 + carry;
                out[k] = cur as u32;
                carry = cur >> 32;
                k += 1;
            }
        }
        let mut result = Self(out);
        result.normalize();
        result
    }

    fn modulo(&self, modulus: &Self) -> Self {
        if modulus.0.is_empty() {
            return Self(Vec::new());
        }
        let mut rem = Self(Vec::new());
        let total_bits = self.0.len() * 32;
        for bit_index in (0..total_bits).rev() {
            let bit = (self.0[bit_index / 32] >> (bit_index % 32)) & 1;
            rem.shift_left_one_add_bit(bit);
            if rem.cmp_big(modulus) != std::cmp::Ordering::Less {
                rem.sub_assign(modulus);
            }
        }
        rem
    }

    fn modpow(base: &Self, exponent: u64, modulus: &Self) -> Self {
        let mut result = Self::from_u32(1).modulo(modulus);
        let mut base = base.modulo(modulus);
        let mut exp = exponent;
        while exp > 0 {
            if exp & 1 == 1 {
                result = result.mul(&base).modulo(modulus);
            }
            exp >>= 1;
            if exp > 0 {
                base = base.mul(&base).modulo(modulus);
            }
        }
        result
    }

    fn to_hex_padded(&self, width: usize) -> String {
        let mut hex = String::new();
        for limb in self.0.iter().rev() {
            hex.push_str(&format!("{limb:08x}"));
        }
        let trimmed = hex.trim_start_matches('0');
        let trimmed = if trimmed.is_empty() { "0" } else { trimmed };
        if trimmed.len() >= width {
            trimmed.to_string()
        } else {
            format!("{}{}", "0".repeat(width - trimmed.len()), trimmed)
        }
    }
}

fn hex_to_bytes(hex: &str) -> Vec<u8> {
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i + 1 < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16).unwrap_or(0) as u8;
        let lo = (bytes[i + 1] as char).to_digit(16).unwrap_or(0) as u8;
        out.push((hi << 4) | lo);
        i += 2;
    }
    out
}

// ------------------------------------------------------------------ NetEase weapi

const NETEASE_IV: &[u8; 16] = b"0102030405060708";
const NETEASE_KEY_ONE: &[u8; 16] = b"0CoJUm6Qyw8W8jud";
const NETEASE_KEY_TWO: &[u8; 16] = b"xYz9Kq2LmN8pR4sT";
const NETEASE_MODULUS_HEX: &str = "e0b509f6259df8642dbc35662901477df22677ec152b5ff68ace615bb7b725152b3ab17a876aea8a5aa76d2e417629ec4ee341f56135fccf695280104e0312ecbda92557c93870114af6c9d05c4f7f0c3685b7a46bee255932575cce10b424d813cfe4875d3e82047b97ddef52741d546b8e289dc6935b3ece0462db0a22b8e7";

fn netease_aes_once(text: &str, key: &[u8; 16]) -> String {
    base64_encode(&aes128_cbc_encrypt(key, NETEASE_IV, text.as_bytes()))
}

/// Encrypted `params` field for NetEase weapi requests.
pub(crate) fn netease_weapi_params(json: &str) -> String {
    netease_aes_once(&netease_aes_once(json, NETEASE_KEY_ONE), NETEASE_KEY_TWO)
}

/// Encrypted `encSecKey` field: RSA(reverse(key)) as 256 hex chars.
pub(crate) fn netease_enc_sec_key() -> String {
    let reversed: Vec<u8> = NETEASE_KEY_TWO.iter().rev().copied().collect();
    let modulus = Big::from_be_bytes(&hex_to_bytes(NETEASE_MODULUS_HEX));
    let message = Big::from_be_bytes(&reversed);
    let encrypted = Big::modpow(&message, 65537, &modulus);
    encrypted.to_hex_padded(256)
}

fn urlsafe_base64(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    for ch in value.chars() {
        match ch {
            '+' => out.push_str("%2B"),
            '/' => out.push_str("%2F"),
            '=' => out.push_str("%3D"),
            other => out.push(other),
        }
    }
    out
}

/// Form-encoded POST body (`params=...&encSecKey=...`) for NetEase weapi.
pub(crate) fn netease_weapi_body(json: &str) -> String {
    let params = netease_weapi_params(json);
    format!(
        "params={}&encSecKey={}",
        urlsafe_base64(&params),
        netease_enc_sec_key()
    )
}

// ------------------------------------------------------------------ Kuwo DES variant

const KUWO_MASK32: u64 = 0xFFFF_FFFF;
const KUWO_MASK64: u64 = u64::MAX;
const KUWO_SECRET_KEY: &str = "ylzsxkwm";
const KUWO_ROTLS: [u32; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];
const KUWO_ROTMASK: [u64; 3] = [0, 0x100001, 0x300003];

const KUWO_E: [i32; 64] = [
    31, 0, 1, 2, 3, 4, -1, -1, 3, 4, 5, 6, 7, 8, -1, -1, 7, 8, 9, 10, 11, 12, -1, -1, 11, 12,
    13, 14, 15, 16, -1, -1, 15, 16, 17, 18, 19, 20, -1, -1, 19, 20, 21, 22, 23, 24, -1, -1,
    23, 24, 25, 26, 27, 28, -1, -1, 27, 28, 29, 30, 31, 30, -1, -1,
];

const KUWO_IP1: [i32; 64] = [
    39, 7, 47, 15, 55, 23, 63, 31, 38, 6, 46, 14, 54, 22, 62, 30, 37, 5, 45, 13, 53, 21, 61, 29,
    36, 4, 44, 12, 52, 20, 60, 28, 35, 3, 43, 11, 51, 19, 59, 27, 34, 2, 42, 10, 50, 18, 58, 26,
    33, 1, 41, 9, 49, 17, 57, 25, 32, 0, 40, 8, 48, 16, 56, 24,
];

const KUWO_IP2: [i32; 64] = [
    57, 49, 41, 33, 25, 17, 9, 1, 59, 51, 43, 35, 27, 19, 11, 3, 61, 53, 45, 37, 29, 21, 13, 5,
    63, 55, 47, 39, 31, 23, 15, 7, 56, 48, 40, 32, 24, 16, 8, 0, 58, 50, 42, 34, 26, 18, 10, 2,
    60, 52, 44, 36, 28, 20, 12, 4, 62, 54, 46, 38, 30, 22, 14, 6,
];

const KUWO_PBOX: [i32; 32] = [
    15, 6, 19, 20, 28, 11, 27, 16, 0, 14, 22, 25, 4, 17, 30, 9, 1, 7, 23, 13, 31, 26, 2, 8, 18,
    12, 29, 5, 21, 10, 3, 24,
];

const KUWO_PC1: [i32; 56] = [
    56, 48, 40, 32, 24, 16, 8, 0, 57, 49, 41, 33, 25, 17, 9, 1, 58, 50, 42, 34, 26, 18, 10, 2,
    59, 51, 43, 35, 62, 54, 46, 38, 30, 22, 14, 6, 61, 53, 45, 37, 29, 21, 13, 5, 60, 52, 44, 36,
    28, 20, 12, 4, 27, 19, 11, 3,
];

const KUWO_PC2: [i32; 64] = [
    13, 16, 10, 23, 0, 4, -1, -1, 2, 27, 14, 5, 20, 9, -1, -1, 22, 18, 11, 3, 25, 7, -1, -1,
    15, 6, 26, 19, 12, 1, -1, -1, 40, 51, 30, 36, 46, 54, -1, -1, 29, 39, 50, 44, 32, 47, -1, -1,
    43, 48, 38, 55, 33, 52, -1, -1, 45, 41, 49, 35, 28, 31, -1, -1,
];

const KUWO_SBOX: [[u8; 64]; 8] = [
    [
        14, 4, 3, 15, 2, 13, 5, 3, 13, 14, 6, 9, 11, 2, 0, 5, 4, 1, 10, 12, 15, 6, 9, 10, 1, 8,
        12, 7, 8, 11, 7, 0, 0, 15, 10, 5, 14, 4, 9, 10, 7, 8, 12, 3, 13, 1, 3, 6, 15, 12, 6, 11,
        2, 9, 5, 0, 4, 2, 11, 14, 1, 7, 8, 13,
    ],
    [
        15, 0, 9, 5, 6, 10, 12, 9, 8, 7, 2, 12, 3, 13, 5, 2, 1, 14, 7, 8, 11, 4, 0, 3, 14, 11,
        13, 6, 4, 1, 10, 15, 3, 13, 12, 11, 15, 3, 6, 0, 4, 10, 1, 7, 8, 4, 11, 14, 13, 8, 0, 6,
        2, 15, 9, 5, 7, 1, 10, 12, 14, 2, 5, 9,
    ],
    [
        10, 13, 1, 11, 6, 8, 11, 5, 9, 4, 12, 2, 15, 3, 2, 14, 0, 6, 13, 1, 3, 15, 4, 10, 14,
        9, 7, 12, 5, 0, 8, 7, 13, 1, 2, 4, 3, 6, 12, 11, 0, 13, 5, 14, 6, 8, 15, 2, 7, 10, 8,
        15, 4, 9, 11, 5, 9, 0, 14, 3, 10, 7, 1, 12,
    ],
    [
        7, 10, 1, 15, 0, 12, 11, 5, 14, 9, 8, 3, 9, 7, 4, 8, 13, 6, 2, 1, 6, 11, 12, 2, 3, 0,
        5, 14, 10, 13, 15, 4, 13, 3, 4, 9, 6, 10, 1, 12, 11, 0, 2, 5, 0, 13, 14, 2, 8, 15, 7,
        4, 15, 1, 10, 7, 5, 6, 12, 11, 3, 8, 9, 14,
    ],
    [
        2, 4, 8, 15, 7, 10, 13, 6, 4, 1, 3, 12, 11, 7, 14, 0, 12, 2, 5, 9, 10, 13, 0, 3, 1, 11,
        15, 5, 6, 8, 9, 14, 14, 11, 5, 6, 4, 1, 3, 10, 2, 12, 15, 0, 13, 2, 8, 5, 11, 8, 0, 15,
        7, 14, 9, 4, 12, 7, 10, 9, 1, 13, 6, 3,
    ],
    [
        12, 9, 0, 7, 9, 2, 14, 1, 10, 15, 3, 4, 6, 12, 5, 11, 1, 14, 13, 0, 2, 8, 7, 13, 15, 5,
        4, 10, 8, 3, 11, 6, 10, 4, 6, 11, 7, 9, 0, 6, 4, 2, 13, 1, 9, 15, 3, 8, 15, 3, 1, 14,
        12, 5, 11, 0, 2, 12, 14, 7, 5, 10, 8, 13,
    ],
    [
        4, 1, 3, 10, 15, 12, 5, 0, 2, 11, 9, 6, 8, 7, 6, 9, 11, 4, 12, 15, 0, 3, 10, 5, 14, 13,
        7, 8, 13, 14, 1, 2, 13, 6, 14, 9, 4, 1, 2, 14, 11, 13, 5, 0, 1, 10, 8, 3, 0, 11, 3, 5,
        9, 4, 15, 2, 7, 8, 12, 15, 10, 7, 6, 12,
    ],
    [
        13, 7, 10, 0, 6, 9, 5, 15, 8, 4, 3, 10, 11, 14, 12, 5, 2, 11, 9, 6, 15, 12, 0, 3, 4, 1,
        14, 13, 1, 2, 7, 8, 1, 2, 12, 15, 10, 4, 0, 3, 13, 14, 6, 9, 7, 8, 9, 6, 15, 1, 5, 12,
        3, 10, 14, 5, 8, 7, 11, 0, 4, 13, 2, 11,
    ],
];

fn kuwo_shuffle(table: &[i32], bits: usize, value: u64) -> u64 {
    let mut out: u64 = 0;
    for (p, &src) in table.iter().take(bits).enumerate() {
        if src >= 0 && ((value >> src) & 1) != 0 {
            out |= 1u64 << p;
        }
    }
    out & KUWO_MASK64
}

fn kuwo_make_subkeys(key: u64, mode: i32) -> Vec<u64> {
    let mut cv = kuwo_shuffle(&KUWO_PC1, 56, key);
    let mut keys = Vec::with_capacity(16);
    for &amt in KUWO_ROTLS.iter() {
        let mask = KUWO_ROTMASK[amt as usize];
        cv = (((cv & mask) << (28 - amt)) | ((cv & (KUWO_MASK64 - mask)) >> amt)) & KUWO_MASK64;
        keys.push(kuwo_shuffle(&KUWO_PC2, 64, cv));
    }
    if mode == 1 {
        keys.reverse();
    }
    keys
}

fn kuwo_des64(keys: &[u64], block: u64) -> u64 {
    let permuted = kuwo_shuffle(&KUWO_IP2, 64, block);
    let mut left = permuted & KUWO_MASK32;
    let mut right = (permuted >> 32) & KUWO_MASK32;
    for key in keys.iter().take(16) {
        let mixed = kuwo_shuffle(&KUWO_E, 64, right) ^ *key;
        let mut bits: u64 = 0;
        for b in (0..8).rev() {
            let idx = ((mixed >> (b * 8)) & 0xFF) as usize;
            bits = (bits << 4) | (KUWO_SBOX[b][idx] & 15) as u64;
        }
        let new_right = (left ^ kuwo_shuffle(&KUWO_PBOX, 32, bits)) & KUWO_MASK32;
        left = right;
        right = new_right;
    }
    let pre = ((left & KUWO_MASK32) << 32) | (right & KUWO_MASK32);
    kuwo_shuffle(&KUWO_IP1, 64, pre) & KUWO_MASK64
}

fn kuwo_key_from_string(key: &str) -> u64 {
    let mut value: u64 = 0;
    for (i, &byte) in key.as_bytes().iter().take(8).enumerate() {
        value |= (byte as u64) << (i * 8);
    }
    value & KUWO_MASK64
}

fn kuwo_crypt_bytes(msg: &[u8], mode: i32) -> Vec<u8> {
    let keys = kuwo_make_subkeys(kuwo_key_from_string(KUWO_SECRET_KEY), mode);
    let mut out = Vec::new();
    let full_blocks = msg.len() / 8;
    for block_index in 0..full_blocks {
        let mut block: u64 = 0;
        for i in 0..8 {
            block |= ((msg[block_index * 8 + i] & 0xFF) as u64) << (i * 8);
        }
        let value = kuwo_des64(&keys, block);
        for k in 0..8 {
            out.push(((value >> (k * 8)) & 0xFF) as u8);
        }
    }
    let rem = msg.len() % 8;
    if rem != 0 || mode == 0 {
        let mut tail: u64 = 0;
        for i in 0..rem {
            tail |= ((msg[full_blocks * 8 + i] & 0xFF) as u64) << (i * 8);
        }
        let value = kuwo_des64(&keys, tail);
        for k in 0..8 {
            out.push(((value >> (k * 8)) & 0xFF) as u8);
        }
    }
    out
}

/// Kuwo legacy `encryptquery`: base64 of the Kuwo DES variant in encrypt mode.
pub(crate) fn kuwo_encrypt_query(query: &str) -> String {
    base64_encode(&kuwo_crypt_bytes(query.as_bytes(), 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_and_md5_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"),
            "d174ab98d277d9f5a5611c2c9f419d9f"
        );
    }

    #[test]
    fn netease_weapi_matches_leno_golden_vector() {
        // Golden vector from LenoMusic netease_crypto.leno.
        assert_eq!(
            netease_weapi_params("{\"a\":1}"),
            "YAwRl+G2bY1p+OPVaNP5X8s9Uhpi3XTuYj7MQLpJqic="
        );
        assert_eq!(
            netease_enc_sec_key(),
            "140045a002b91307e676d6ffa2aeb6db1ebf4fb93efbb4b5bcb4130cbbf58f0492d8beae356e0797f638618aff2b6874c4cc55ccc3c150c63d7acb1f3219533599ff220fe2c0c8d2e0fc04e3d8b0a1734028169acee3d66f14eb41453b746236c6ed368f7de91ab749474d540f5744497849353f7dc2c05d4461fdb9b5de86d2"
        );
        let body = netease_weapi_body("{\"a\":1}");
        assert!(body.starts_with("params=YAwRl%2BG2bY1p%2BOPVaNP5X8s9Uhpi3XTuYj7MQLpJqic%3D&encSecKey="));
    }

    #[test]
    fn kuwo_des_matches_leno_golden_vectors() {
        // Golden vectors from LenoMusic kuwo_des.leno.
        assert_eq!(kuwo_encrypt_query("A"), "lRB6F4cFq24=");
        assert_eq!(kuwo_encrypt_query("ABCDEFG"), "c728gu5BkTk=");
        assert_eq!(kuwo_encrypt_query("ABCDEFGH"), "oPA67H8m9vRqY0iIU+Qd0Q==");
        assert_eq!(kuwo_encrypt_query("ABCDEFGHI"), "oPA67H8m9vSBuxSWuOFBNQ==");
        assert_eq!(
            kuwo_encrypt_query("0123456789abcdef"),
            "dH2+2xud1kpIPHpNmEyB+2pjSIhT5B3R"
        );
    }

    #[test]
    fn big_integer_modpow_basic() {
        let m = Big::from_u32(1000);
        assert_eq!(Big::modpow(&Big::from_u32(2), 10, &m).to_hex_padded(1), "18");
        let m = Big::from_u32(1_000_000_007);
        let r = Big::modpow(&Big::from_u32(123_456), 65537, &m);
        assert!(!r.0.is_empty());
    }
}
