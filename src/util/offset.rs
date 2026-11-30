use crate::{
    directory,
    reader::Error,
    util::version::{pkg2_kmst1205, pkg2_kmst1208},
    WzHeader,
};

type Result<T> = std::result::Result<T, Error>;
type EntryCountResult<T> = std::result::Result<T, directory::Error>;

static WZ_OFFSET: u32 = 0x581C3F6D;

#[derive(Debug, Clone, Copy, Default)]
pub enum WzOffsetVersion {
    #[default]
    Pkg1,
    Pkg2V1,
    Pkg2V2,
    Pkg2V3,
    Pkg2_64V1,
    Pkg2_64V2,
    Pkg2_64V3,
}

impl WzOffsetVersion {
    pub fn get_calculator(&self) -> OffsetCalculator {
        match self {
            WzOffsetVersion::Pkg1 => read_wz_offset,
            WzOffsetVersion::Pkg2V1 => read_wz_offset_pkg2,
            WzOffsetVersion::Pkg2V2 => read_wz_offset_pkg2_v2,
            WzOffsetVersion::Pkg2V3 => read_wz_offset_pkg2_v3,
            WzOffsetVersion::Pkg2_64V1 => read_wz_offset_pkg2_64_v1,
            WzOffsetVersion::Pkg2_64V2 => read_wz_offset_pkg2_64_v2,
            WzOffsetVersion::Pkg2_64V3 => read_wz_offset_pkg2_64_v3,
        }
    }
    pub fn get_entry_count_calculator(&self) -> EntryCountCalculator {
        match self {
            WzOffsetVersion::Pkg2_64V1 => decrypt_pkg2_entry_count_64_v1,
            WzOffsetVersion::Pkg2_64V2 => decrypt_pkg2_entry_count_64_v2,
            WzOffsetVersion::Pkg2_64V3 => decrypt_pkg2_entry_count_64_v3,
            _ => decrypt_pkg2_entry_count_ident,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WzOffsetMeta {
    pub hash: u64,
    pub encrypted_offset: u32,
    pub offset: usize,
}

impl WzOffsetMeta {
    #[inline]
    pub fn hash_u32(&self) -> u32 {
        self.hash as u32
    }
}

pub type OffsetCalculator = fn(&WzHeader, &WzOffsetMeta) -> Result<usize>;
pub type EntryCountCalculator = fn(&WzHeader, u64, i64) -> EntryCountResult<usize>;

/// calculate the offset of the specific data like wz image/directory in wz file,
/// only work in pkg1
#[inline]
pub fn read_wz_offset(header: &WzHeader, meta: &WzOffsetMeta) -> Result<usize> {
    let header_size = header.fstart;
    let offset = meta.offset;
    let hash = meta.hash_u32() as usize;

    let offset = offset.wrapping_sub(header_size) ^ 0xFFFFFFFF;
    let offset = offset.wrapping_mul(hash) & 0xFFFFFFFF;
    let offset = offset.wrapping_sub(WZ_OFFSET as usize);
    // it's pretty important need to cast to i32 first usize.rotate_left will give wrong result
    let offset = (offset as i32).rotate_left((offset as u32) & 0x1F) as usize & 0xFFFFFFFF;

    let offset = (offset ^ (meta.encrypted_offset as usize)) & 0xFFFFFFFF;
    let offset = offset.wrapping_add(header_size * 2) & 0xFFFFFFFF;

    Ok(offset)
}

/// calculate the offset of the specific data like wz image/directory in wz file,
/// only work in pkg2 with version 1196-1197
#[inline]
pub fn read_wz_offset_pkg2(header: &WzHeader, meta: &WzOffsetMeta) -> Result<usize> {
    let offset = meta.offset as u32;
    let header_size = header.fstart as u32;
    let hash = meta.hash_u32();
    let hash1 = header.hash1_u32();

    let distance = ((hash ^ hash1) & 0x1F) as u8;

    let offset = offset.wrapping_sub(header_size);
    let offset = !offset;
    let offset = offset.wrapping_mul(hash);
    let offset = offset.wrapping_sub(WZ_OFFSET);
    let offset = offset ^ hash1.wrapping_mul(0x01010101);
    let offset = offset.rotate_left(distance as u32);

    let offset = offset ^ meta.encrypted_offset;
    let offset = offset.wrapping_add(header_size);

    Ok(offset as usize)
}

/// calculate the offset of the specific data like wz image/directory in wz file,
/// only work in pkg2 with version 1198
#[inline]
pub fn read_wz_offset_pkg2_v2(header: &WzHeader, meta: &WzOffsetMeta) -> Result<usize> {
    let offset = meta.offset as u32;
    let header_size = header.fstart as u32;
    let hash = meta.hash_u32();
    let hash1 = header.hash1_u32();

    let distance = ((hash ^ hash1) & 0x1F) as u8 as u32;

    let offset = offset.wrapping_sub(header_size);
    let offset = !offset;
    let offset = offset.wrapping_mul(hash ^ hash1);
    let offset = offset.wrapping_sub(WZ_OFFSET);
    let offset = offset ^ hash1.wrapping_mul(0x01010101);
    let offset = offset.rotate_left(distance);

    let offset = offset ^ !meta.encrypted_offset;
    let offset = offset.wrapping_add(header_size);

    Ok(offset as usize)
}

/// calculate the offset of the specific data like wz image/directory in wz file,
/// only work in pkg2 with version 1199-1200
#[inline]
pub fn read_wz_offset_pkg2_v3(header: &WzHeader, meta: &WzOffsetMeta) -> Result<usize> {
    let offset = meta.offset as u32;
    let header_size = header.fstart as u32;
    let hash = meta.hash_u32();
    let hash1 = header.hash1_u32();
    let pre_hash = hash1 ^ hash;
    let mixed_hash =
        crate::util::string_decryptor::pkg2_decryptor::mix_kmst1199(pre_hash ^ 0x6D4C3B2A)
            ^ 0x91E10DA5;
    let distance = (pre_hash ^ mixed_hash) & 0x1F;

    let offset = offset.wrapping_sub(header_size);
    let offset = !offset;
    let offset = offset.wrapping_mul(pre_hash.wrapping_add(mixed_hash ^ 0xA7E3C093));
    let offset = offset.wrapping_sub(WZ_OFFSET);
    let offset = offset ^ hash1.wrapping_mul(0x01010101);
    let offset = offset ^ mixed_hash.wrapping_mul(0x9E3779B9);
    let offset = offset.rotate_left(distance);
    let offset = offset ^ !meta.encrypted_offset;
    let offset = offset.wrapping_add(header_size);

    Ok(offset as usize)
}

/// Shared key used by KMST1202/1204 offset and length decryption.
#[inline]
pub fn calc_pkg2_64_v1_shared_key(header: &WzHeader, hash: u64, file_pos: u32) -> u32 {
    let header_size = header.fstart as u32;
    let pre_hash = header.hash1_u32() ^ (hash as u32);
    let mixed_hash = pre_hash ^ 0x33BBBB33;

    let mut key = file_pos.wrapping_sub(header_size);
    key = !key;
    key = key.wrapping_mul(pre_hash.wrapping_add(mixed_hash ^ 0xA7E3C093));
    key = key.wrapping_sub(WZ_OFFSET);
    key ^= header.hash1_u32().wrapping_mul(0x01010101);
    key ^= mixed_hash.wrapping_mul(0x9E3779B9);
    key.rotate_left(19)
}

/// KMST1204 encrypts directory entry size/checksum with the shared offset key.
#[inline]
pub fn calc_pkg2_64_v1_length(
    header: &WzHeader,
    hash: u64,
    file_pos: u32,
    encrypted_value: i32,
) -> i32 {
    encrypted_value ^ (calc_pkg2_64_v1_shared_key(header, hash, file_pos) as i32)
}

/// calculate the offset of the specific data like wz image/directory in wz file,
/// only work in pkg2 with version 1202-1204
#[inline]
pub fn read_wz_offset_pkg2_64_v1(header: &WzHeader, meta: &WzOffsetMeta) -> Result<usize> {
    let header_size = header.fstart as u32;
    let offset = calc_pkg2_64_v1_shared_key(header, meta.hash, meta.offset as u32);
    let offset = offset ^ !meta.encrypted_offset;
    let offset = offset.wrapping_add(header_size);

    Ok(offset as usize)
}

#[inline]
pub fn decrypt_pkg2_entry_count_64_v1(
    header: &WzHeader,
    hash: u64,
    encrypted_entry_count: i64,
) -> EntryCountResult<usize> {
    let dir_count =
        (encrypted_entry_count ^ header.hash1 as i64 ^ hash as i64 ^ 0x550EC4DD02C468EC) >> 16;
    if dir_count > i32::MAX as i64 {
        return Err(directory::Error::InvalidEntryCount);
    }
    Ok(dir_count as usize)
}

#[inline]
fn calc_pkg2_64_v2_shared_key(header: &WzHeader, hash: u64, file_pos: u32) -> u32 {
    pkg2_kmst1205::compute_entry_field_key(
        header.hash1,
        hash,
        file_pos.wrapping_sub(header.fstart as u32),
    )
}

/// KMST1205 encrypts directory entry size/checksum with its new shared key.
#[inline]
pub fn calc_pkg2_64_v2_length(
    header: &WzHeader,
    hash: u64,
    file_pos: u32,
    encrypted_value: i32,
) -> i32 {
    encrypted_value ^ calc_pkg2_64_v2_shared_key(header, hash, file_pos) as i32
}

/// Calculate an image/directory offset for KMST1205.
#[inline]
pub fn read_wz_offset_pkg2_64_v2(header: &WzHeader, meta: &WzOffsetMeta) -> Result<usize> {
    Ok(pkg2_kmst1205::compute_image_offset(
        header.hash1,
        meta.hash,
        header.fstart as u32,
        meta.offset as u32,
        meta.encrypted_offset,
    ) as usize)
}

#[inline]
pub fn decrypt_pkg2_entry_count_64_v2(
    header: &WzHeader,
    hash: u64,
    encrypted_entry_count: i64,
) -> EntryCountResult<usize> {
    let dir_count = (encrypted_entry_count as u64
        ^ pkg2_kmst1205::compute_directory_count_key(header.hash1, hash))
        >> 16;
    if dir_count > i32::MAX as u64 {
        return Err(directory::Error::InvalidEntryCount);
    }
    Ok(dir_count as usize)
}

#[inline]
fn pkg2_64_v3_relative_pos(header: &WzHeader, file_pos: u32) -> i32 {
    file_pos.wrapping_sub(header.fstart as u32) as i32
}

#[inline]
pub fn calc_pkg2_64_v3_length(
    header: &WzHeader,
    hash: u64,
    file_pos: u32,
    encrypted_value: i32,
) -> i32 {
    let shared_hash = pkg2_kmst1208::compute_shared_hash(header.hash1, hash);
    encrypted_value
        ^ pkg2_kmst1208::compute_entry_field_key(
            hash,
            header.hash1,
            shared_hash,
            pkg2_64_v3_relative_pos(header, file_pos),
        ) as i32
}

#[inline]
pub fn decrypt_pkg2_64_v3_node_type(
    header: &WzHeader,
    hash: u64,
    file_pos: u32,
    encrypted_node_type: u8,
) -> u8 {
    let shared_hash = pkg2_kmst1208::compute_shared_hash(header.hash1, hash);
    pkg2_kmst1208::decrypt_node_type(
        hash,
        header.hash1,
        shared_hash,
        pkg2_64_v3_relative_pos(header, file_pos),
        encrypted_node_type,
    )
}

#[inline]
pub fn read_wz_offset_pkg2_64_v3(header: &WzHeader, meta: &WzOffsetMeta) -> Result<usize> {
    let shared_hash = pkg2_kmst1208::compute_shared_hash(header.hash1, meta.hash);
    Ok(pkg2_kmst1208::compute_image_offset(
        header.fstart as u32,
        meta.hash,
        header.hash1,
        shared_hash,
        pkg2_64_v3_relative_pos(header, meta.offset as u32),
        meta.encrypted_offset,
    ) as usize)
}

#[inline]
pub fn decrypt_pkg2_entry_count_64_v3(
    header: &WzHeader,
    hash: u64,
    encrypted_entry_count: i64,
) -> EntryCountResult<usize> {
    let key = pkg2_kmst1208::compute_directory_count_key(hash, header.hash1);
    // the reference implementation keeps only the low 32 bits of the shifted value
    let dir_count = ((key ^ encrypted_entry_count as u64) >> 20) as u32;
    if dir_count > i32::MAX as u32 {
        return Err(directory::Error::InvalidEntryCount);
    }
    Ok(dir_count as usize)
}

pub fn decrypt_pkg2_entry_count_ident(
    _header: &WzHeader,
    _hash: u64,
    _encrypted_entry_count: i64,
) -> EntryCountResult<usize> {
    Err(directory::Error::InvalidEntryCount)
}
