//! KMST 1208 hash primitives, ported from WzComparerR2 `Pkg2Kmst1208Hash`
//! and `WzVersionHasher.ComputePkg2HashVersion1208`.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::sync::LazyLock;

pub const KMST1208_HEADER_SIZE: usize = 383;

pub const KMST1208_VERSION_STRING: &str = "v410_260106_1_A1F3C9E2";

const MAGIC1: u64 = 0x348E_9CFE_0D83_3B4B;
const MAGIC2: u64 = 0x03D8_71A9_03B6_DBB7;
const MAGIC3: u64 = 0xA552_1FD3_FCB4_057B;
const MAGIC4: u64 = 0x5C8E_961F_7B7B_A523;
const MAGIC5: u64 = 0x8B5A_DDDC_C28F_4A1F;
const MAGIC6: u64 = 0xBF2F_2B4E_FECC_7BE1;
const MAGIC7: u64 = 0x0D64_EE10_3D36_E75B;
const MAGIC8: u64 = 0x35EE_B102_56AA_6BD7;
const MAGIC9: u64 = 0xDADB_824F_046C_2EFF;
const MAGIC10: u64 = 0x0020_7B38_132A_02EC;

/// KMST1208 derives its hash version with two chained HMAC-SHA256 operations,
/// then folds the 256-bit result into 64 bits.
pub fn compute_pkg2_hash_version_1208(version: &str) -> u64 {
    const KEY1: [u8; 32] = [
        0x34, 0xD0, 0xF4, 0x29, 0x59, 0x3B, 0xE8, 0xAF, 0xA4, 0x96, 0x9F, 0x14, 0xCF, 0x4E, 0x66,
        0xF0, 0x25, 0x76, 0x6D, 0x24, 0xE0, 0x2C, 0x54, 0x2F, 0xCE, 0x40, 0x0E, 0xDC, 0x18, 0xB3,
        0xB3, 0x55,
    ];
    const KEY2: [u8; 17] = [
        0x95, 0xB3, 0xDD, 0x88, 0x4A, 0xE3, 0xE4, 0x7A, 0x3B, 0xD6, 0x4A, 0xE5, 0xB0, 0x38, 0xB4,
        0x97, 0x01,
    ];

    let utf16_le: Vec<u8> = version.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut first = Hmac::<Sha256>::new_from_slice(&KEY1).expect("fixed HMAC key");
    first.update(&utf16_le);
    let first_hash = first.finalize().into_bytes();

    let mut second = Hmac::<Sha256>::new_from_slice(&first_hash).expect("SHA-256 HMAC key");
    second.update(&KEY2);
    let second_hash = second.finalize().into_bytes();

    let low = u64::from_le_bytes(second_hash[..8].try_into().expect("SHA-256 output"));
    let high = u64::from_le_bytes(second_hash[8..16].try_into().expect("SHA-256 output"));
    low ^ high.rotate_left(29)
}

pub fn kmst1208_hash_version() -> u64 {
    static HASH_VERSION: LazyLock<u64> =
        LazyLock::new(|| compute_pkg2_hash_version_1208(KMST1208_VERSION_STRING));
    *HASH_VERSION
}

#[inline(always)]
fn xor_shift_right(value: u64, shift: u32) -> u64 {
    value ^ (value >> shift)
}

#[inline(always)]
fn xor_shift_right_u32(value: u32, shift: u32) -> u32 {
    value ^ (value >> shift)
}

#[inline(always)]
fn multiply_xor_right(value: u64, multiplier: u64, shift: u32) -> u64 {
    multiplier.wrapping_mul(xor_shift_right(value, shift))
}

#[inline(always)]
fn multiply_rotate_xor_right_27_44(value: u64) -> u64 {
    MAGIC1.wrapping_mul(value ^ value.rotate_right(27) ^ value.rotate_right(44))
}

#[inline(always)]
fn multiply_xor_right_34_32(value: u64) -> u64 {
    let value = multiply_xor_right(value, MAGIC2, 34);
    multiply_xor_right(value, MAGIC3, 32)
}

#[inline(always)]
fn mix_xor_right_31_rotate_right_27(value: u64) -> u64 {
    let value = multiply_xor_right(value, MAGIC4, 31).rotate_right(27);
    multiply_xor_right(value, MAGIC5, 31)
}

#[inline(always)]
fn mix_rotate_xor_left_18_41(value: u64) -> u64 {
    let value = MAGIC6.wrapping_mul(value ^ value.rotate_left(18) ^ value.rotate_left(41));
    multiply_xor_right(value, MAGIC7, 34)
}

pub fn compute_shared_hash(hash1: u64, hash_version: u64) -> u64 {
    let mut header_hash =
        multiply_rotate_xor_right_27_44(hash1.wrapping_sub(0x716D_61B4_4622_4A6D));
    header_hash = xor_shift_right(header_hash, 28);
    let version_value = (hash_version ^ 0x1E1F_8E71_B938_A7E1).rotate_left(28);
    let version_hash = xor_shift_right(multiply_xor_right_34_32(version_value), 31);
    let mixed = mix_xor_right_31_rotate_right_27(header_hash ^ version_hash ^ MAGIC8);
    let mut value = version_hash ^ mixed ^ header_hash.rotate_right(19) ^ (mixed >> 30);
    value = multiply_xor_right(value, 0x71E6_EFA7_890B_49D7, 28);
    xor_shift_right(value, 34)
}

pub fn compute_hash2(hash1: u64, hash_version: u64) -> u64 {
    let shared_hash = compute_shared_hash(hash1, hash_version);
    let mixed = mix_rotate_xor_left_18_41(shared_hash ^ 0xC565_BDCD_03A9_8872);
    let mut rotated = (shared_hash ^ MAGIC10).rotate_left(28);
    rotated = xor_shift_right(multiply_xor_right_34_32(rotated), 31);
    mixed ^ rotated.rotate_left(29) ^ (mixed >> 27)
}

pub fn compute_directory_count_key(hash_version: u64, hash1: u64) -> u64 {
    let header_hash = mix_rotate_xor_left_18_41(hash1 ^ MAGIC9);
    let version_value = (hash_version ^ MAGIC10).rotate_left(28);
    let version_hash = multiply_xor_right_34_32(version_value);
    let mixed = header_hash ^ version_hash ^ ((header_hash ^ (version_hash >> 4)) >> 27);
    let mut value =
        (hash1 ^ hash_version ^ 0x067F_5742_CA97_D7F9).wrapping_add(0x7797_9B71_3DBB_074A);
    value = multiply_rotate_xor_right_27_44(value);
    value = xor_shift_right(value, 28) ^ mixed.wrapping_add(mixed.rotate_right(28));
    xor_shift_right(value, 28)
}

/// Directory entry name key, `file_pos` is relative to the end of the header.
pub fn compute_dir_entry_name_key(shared_hash: u64, file_pos: u32) -> u64 {
    let mut position_hash = 0xE415_0772_966F_4E81_u64.wrapping_mul(file_pos as u64);
    position_hash ^= position_hash.rotate_right(25);
    let mixed = mix_xor_right_31_rotate_right_27(position_hash.wrapping_add(shared_hash) ^ MAGIC8);
    let rotated = mix_rotate_xor_left_18_41(shared_hash ^ position_hash.rotate_left(32) ^ MAGIC9);
    let value =
        0x56E9_5F80_4A4C_D699_u64.wrapping_mul(mixed ^ rotated ^ ((rotated ^ (mixed >> 3)) >> 27));
    xor_shift_right(value, 31)
}

/// Key used to decrypt entry size/checksum fields, `file_pos` is relative to the end of the header.
pub fn compute_entry_field_key(
    hash_version: u64,
    hash1: u64,
    shared_hash: u64,
    file_pos: i32,
) -> u32 {
    let mixed = ((shared_hash >> 7) ^ (shared_hash >> 32)) as u32;
    let mut key = mixed
        .wrapping_add((hash1 ^ (hash_version >> 32)) as u32)
        .wrapping_add(xor_shift_right_u32(
            294_617_447_i32.wrapping_mul(file_pos) as u32,
            12,
        ));
    key = key.rotate_right((((hash1 >> 32) as u32) ^ (mixed >> 5)) & 0x1F);
    key = 1_021_519_063_u32.wrapping_mul(key);
    let value = 277_150_939_u32
        .wrapping_mul(mixed)
        .wrapping_add(xor_shift_right_u32(key, 13));
    value ^ value.rotate_left(16)
}

pub fn decrypt_node_type(
    hash_version: u64,
    hash1: u64,
    shared_hash: u64,
    file_pos: i32,
    encrypted_node_type: u8,
) -> u8 {
    let key = compute_entry_field_key(hash_version, hash1, shared_hash, file_pos);
    encrypted_node_type ^ ((key >> 11) & 0xFF) as u8
}

/// Image/directory offset, `file_pos` is relative to the end of the header.
pub fn compute_image_offset(
    header_len: u32,
    hash_version: u64,
    hash1: u64,
    shared_hash: u64,
    file_pos: i32,
    hashed_offset: u32,
) -> u32 {
    let mixed = (shared_hash >> 17) as u32;
    let mut key = mixed.wrapping_add((hash_version >> 16) as u32)
        ^ (-1_918_831_151_i32).wrapping_mul(file_pos) as u32;
    key = key.rotate_left((mixed ^ ((hash1 >> 40) & 0xFF) as u32) & 0x1F);
    key = 1_442_009_253_u32.wrapping_mul(key);
    let offset = hashed_offset.rotate_right(11)
        ^ xor_shift_right_u32(key, 15)
        ^ 1_030_949_161_u64.wrapping_mul(hash1) as u32;
    header_len.wrapping_add(offset)
}

/// Decrypt a directory entry name (UTF-16LE payload): every code unit uses its own rotation of the name key.
pub fn decrypt_dir_entry_name(data: &mut [u8], name_key: u64) {
    for (i, chunk) in data.chunks_exact_mut(2).enumerate() {
        let key = name_key.rotate_right(((31 + 11 * i) & 0x3F) as u32) as u16;
        let decrypted = u16::from_le_bytes([chunk[0], chunk[1]]) ^ key;
        chunk.copy_from_slice(&decrypted.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH1: u64 = 0x0123_4567_89AB_CDEF;
    // reference values were generated with WzComparerR2's `Pkg2Kmst1208Hash`
    const HASH_VERSION: u64 = 0x62D3_5AC4_8C7A_7391;
    const SHARED_HASH: u64 = 0xDC34_E93F_3175_1FDB;

    #[test]
    fn compute_pkg2_hash_version_1208_yields_known_seed() {
        assert_eq!(
            compute_pkg2_hash_version_1208(KMST1208_VERSION_STRING),
            HASH_VERSION
        );
        assert_eq!(kmst1208_hash_version(), HASH_VERSION);
        assert_ne!(
            compute_pkg2_hash_version_1208("v410_260106_1_A1F3C9E3"),
            HASH_VERSION
        );
    }

    #[test]
    fn computes_shared_hash_and_verification_hash() {
        assert_eq!(compute_shared_hash(HASH1, HASH_VERSION), SHARED_HASH);
        assert_eq!(compute_hash2(HASH1, HASH_VERSION), 0x7866_8DF0_CDFC_590E);
        assert_eq!(
            compute_directory_count_key(HASH_VERSION, HASH1),
            0x18B7_88CB_0AAC_CD4D
        );
    }

    #[test]
    fn computes_dir_entry_name_keys() {
        assert_eq!(
            compute_dir_entry_name_key(SHARED_HASH, 0),
            0x1EDE_AE67_49F5_6F45
        );
        assert_eq!(
            compute_dir_entry_name_key(SHARED_HASH, 123),
            0x95DE_3DC5_E998_5C65
        );
        assert_eq!(
            compute_dir_entry_name_key(SHARED_HASH, 0x12345),
            0x6A19_595D_3A86_8A6C
        );
    }

    #[test]
    fn computes_entry_field_keys_and_node_types() {
        for (file_pos, key, node_type) in [
            (0, 0xBE41_BE41, 0x9C),
            (5, 0x2983_2983, 0xCE),
            (1000, 0x0DDB_0DDB, 0xCA),
            (123_456, 0x54F3_54F3, 0xC1),
        ] {
            assert_eq!(
                compute_entry_field_key(HASH_VERSION, HASH1, SHARED_HASH, file_pos),
                key
            );
            assert_eq!(
                decrypt_node_type(HASH_VERSION, HASH1, SHARED_HASH, file_pos, 0xAB),
                node_type
            );
        }
    }

    #[test]
    fn computes_image_offsets() {
        for (file_pos, hashed_offset, expected) in [
            (0, 0x0000_0000, 0xC9DA_F60C),
            (7, 0xDEAD_BEEF, 0xB643_6C5A),
            (4096, 0x1234_5678, 0x87F0_69D3),
        ] {
            assert_eq!(
                compute_image_offset(
                    KMST1208_HEADER_SIZE as u32,
                    HASH_VERSION,
                    HASH1,
                    SHARED_HASH,
                    file_pos,
                    hashed_offset
                ),
                expected
            );
        }
    }

    #[test]
    fn decrypt_dir_entry_name_round_trips() {
        let key = 0x0123_4567_89AB_CDEF;
        let mut data: Vec<u8> = "Item.img"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let original = data.clone();
        decrypt_dir_entry_name(&mut data, key);
        assert_ne!(data, original);
        decrypt_dir_entry_name(&mut data, key);
        assert_eq!(data, original);
    }

    #[test]
    fn decrypt_dir_entry_name_keeps_trailing_byte() {
        let mut data = [1, 2, 3];
        decrypt_dir_entry_name(&mut data, 0);
        assert_eq!(data[2], 3);
    }
}
