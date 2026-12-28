//! scrypt (RFC 7914): a key from something short that a person can type, slow and in need of
//! much memory on purpose, so that trying them all takes longer than anybody has. Held to the
//! RFC's own test vectors. HMAC (RFC 2104) is here with it.

use crate::hash::Sha256;

/// How slow: `n` blocks of `128 * r` bytes are filled and read again.
#[derive(Debug, Clone, Copy)]
pub struct Cost {
    /// A power of two.
    pub n: usize,
    pub r: usize,
    pub p: usize,
}

/// 128 MB and about half a second: OWASP's first choice for scrypt.
pub const SLOW: Cost = Cost { n: 1 << 17, r: 8, p: 1 };

pub fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&digest(&[key]));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let pad = |with: u8| k.map(|b| b ^ with);
    let inner = digest(&[&[&pad(0x36)[..]], parts].concat());
    digest(&[&pad(0x5c), &inner])
}

fn digest(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    parts.iter().for_each(|p| h.update(p));
    h.finalize()
}

/// PBKDF2 with one round, which is all scrypt asks of it.
fn stretch(password: &[u8], salt: &[u8], out: &mut [u8]) {
    for (i, block) in (1u32..).zip(out.chunks_mut(32)) {
        block.copy_from_slice(&hmac(password, &[salt, &i.to_be_bytes()])[..block.len()]);
    }
}

/// Fill `out` with the key that belongs to `password` and `salt`.
pub fn scrypt(password: &[u8], salt: &[u8], cost: Cost, out: &mut [u8]) {
    let mut mixed = vec![0u8; 128 * cost.r * cost.p];
    stretch(password, salt, &mut mixed);
    for lane in mixed.chunks_mut(128 * cost.r) {
        fill_and_read(lane, cost.n);
    }
    stretch(password, &mixed, out);
}

type Words = [u32; 16];

/// scryptROMix.
fn fill_and_read(lane: &mut [u8], n: usize) {
    let mut x: Vec<Words> = lane.chunks(64).map(words_of).collect();
    let wide = x.len();
    let mut kept: Vec<Words> = Vec::with_capacity(n * wide);
    for _ in 0..n {
        kept.extend_from_slice(&x);
        x = mix(&x);
    }
    for _ in 0..n {
        // The last block's first words, little end first; `n` is a power of two.
        let at = (x[wide - 1][0] as usize) & (n - 1);
        for (a, b) in x.iter_mut().zip(&kept[at * wide..]) {
            xor(a, b);
        }
        x = mix(&x);
    }
    for (bytes, w) in lane.chunks_mut(4).zip(x.iter().flatten()) {
        bytes.copy_from_slice(&w.to_le_bytes());
    }
}

fn words_of(bytes: &[u8]) -> Words {
    let mut w = [0; 16];
    for (w, b) in w.iter_mut().zip(bytes.chunks_exact(4)) {
        *w = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    }
    w
}

fn xor(a: &mut Words, b: &Words) {
    a.iter_mut().zip(b).for_each(|(a, b)| *a ^= b);
}

/// scryptBlockMix: the even blocks first, then the odd ones.
fn mix(blocks: &[Words]) -> Vec<Words> {
    let mut out = vec![[0; 16]; blocks.len()];
    let mut x = blocks[blocks.len() - 1];
    for (i, b) in blocks.iter().enumerate() {
        xor(&mut x, b);
        salsa(&mut x);
        out[i / 2 + (i % 2) * blocks.len() / 2] = x;
    }
    out
}

/// Salsa20/8.
fn salsa(b: &mut Words) {
    const ROUNDS: [[usize; 4]; 8] = [
        [0, 4, 8, 12],
        [5, 9, 13, 1],
        [10, 14, 2, 6],
        [15, 3, 7, 11],
        [0, 1, 2, 3],
        [5, 6, 7, 4],
        [10, 11, 8, 9],
        [15, 12, 13, 14],
    ];
    let mut x = *b;
    for _ in 0..4 {
        for [a, b, c, d] in ROUNDS {
            x[b] ^= x[a].wrapping_add(x[d]).rotate_left(7);
            x[c] ^= x[b].wrapping_add(x[a]).rotate_left(9);
            x[d] ^= x[c].wrapping_add(x[b]).rotate_left(13);
            x[a] ^= x[d].wrapping_add(x[c]).rotate_left(18);
        }
    }
    b.iter_mut().zip(x).for_each(|(b, x)| *b = b.wrapping_add(x));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::hex;

    #[test]
    fn hmac_is_the_one_of_rfc_4231() {
        let of = |key: &[u8], data: &[u8]| hex(&hmac(key, &[data]));
        assert_eq!(of(&[0x0b; 20], b"Hi There"), "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7");
        assert_eq!(
            of(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First"),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn scrypt_is_the_one_of_rfc_7914() {
        let of = |password: &str, salt: &str, n, r, p| {
            let mut out = [0; 64];
            scrypt(password.as_bytes(), salt.as_bytes(), Cost { n, r, p }, &mut out);
            hex(&out)
        };
        assert_eq!(
            of("", "", 16, 1, 1),
            "77d6576238657b203b19ca42c18a0497f16b4844e3074ae8dfdffa3fede21442\
             fcd0069ded0948f8326a753a0fc81f17e8d3e0fb2e0d3628cf35e20c38d18906"
        );
        assert_eq!(
            of("password", "NaCl", 1024, 8, 16),
            "fdbabe1c9d3472007856e7190d01e9fe7c6ad7cbc8237830e77376634b373162\
             2eaf30d92e22a3886ff109279d9830dac727afb94a83ee6d8360cbdfa2cc0640"
        );
    }
}
