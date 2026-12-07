// use std::{
//     error::Error,
//     fs::File,
//     io::{BufWriter, Read},
// };

// use flate2::{Compression, write::GzEncoder};
// use sha2::{Digest, Sha256};
// // use tokio::{io::BufWriter};

// pub async fn compres(
//     target_path: &str,
//     output_path: &str,
// ) -> Result<(String, u64), Box<dyn Error + Send + Sync>> {
//     let target_dir = target_path.to_string();
//     let output_dir = output_path.to_string();

//     let (sha256_hash, file_size) = tokio::task::spawn_blocking(move || {
//         let tar_file = File::create(&output_dir)?;
//         let enc = GzEncoder::new(BufWriter::new(tar_file), Compression::default());

//         let mut tar_builder = tar::Builder::new(enc);

//         tar_builder.append_dir_all(".", target_dir)?;
//         tar_builder.finish()?;

//         let enc = tar_builder.into_inner()?;
//         enc.finish()?;

//         let mut file = File::open(&output_dir)?;
//         let mut hasher = Sha256::new();
//         let mut buffer = [0u8; 8192];
//         let mut size = 0u64;

//         loop {
//             let count = file.read(&mut buffer)?;
//             if count == 0 {
//                 break;
//             }
//             hasher.update(&buffer[..count]);
//             size += count as u64;
//         }

//         let result = hasher.finalize();
//         let result_hex: String = result.iter().map(|b| format!("{:02x}", b)).collect();
//         let hash_string = format!("sha256:{}", result_hex);

//         Ok::<(String, u64), Box<dyn Error + Send + Sync>>((hash_string, size))
//     })
//     .await??;

//     Ok((sha256_hash, file_size))
// }

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::error::Error;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use tar::Archive;
use tokio::fs;

use crate::utils::IMAGES_PATH;

struct HashingWriter<W: Write> {
    inner: W,
    hasher: Sha256,
    written: u64,
}

impl<W: Write> HashingWriter<W> {
    fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
            written: 0,
        }
    }

    fn finalize(self) -> (W, String, u64) {
        let hex: String = self
            .hasher
            .finalize()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        (self.inner, format!("sha256:{}", hex), self.written)
    }
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hasher.update(&buf[..n]);
        self.written += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

pub async fn compres(
    target_path: &str,
    output_path: &str,
) -> Result<(String, String, u64), Box<dyn Error + Send + Sync>> {
    let target_dir = target_path.to_string();
    let output_dir = output_path.to_string();

    let result = tokio::task::spawn_blocking(move || {
        let tar_file = File::create(&output_dir)?;
        let buf_writer = BufWriter::new(tar_file);

        let compressed_writer = HashingWriter::new(buf_writer);
        let gz_encoder = GzEncoder::new(compressed_writer, Compression::fast());
        let uncompressed_writer = HashingWriter::new(gz_encoder);

        let mut tar_builder = tar::Builder::new(uncompressed_writer);
        tar_builder.follow_symlinks(false);

        let base_path = Path::new(&target_dir);
        let mut seen_inodes = std::collections::HashMap::new();
        append_dir_safe(&mut tar_builder, base_path, base_path, &mut seen_inodes)?;
        tar_builder.finish()?;

        let uncompressed_writer = tar_builder.into_inner()?;
        let (gz_encoder, diff_id, _uncompressed_size) = uncompressed_writer.finalize();

        let compressed_writer = gz_encoder.finish()?;
        let (mut buf_writer, digest, compressed_size) = compressed_writer.finalize();
        buf_writer.flush()?;

        Ok::<(String, String, u64), Box<dyn Error + Send + Sync>>((
            digest,
            diff_id,
            compressed_size,
        ))
    })
    .await??;

    Ok(result)
}

fn append_dir_safe<W: Write>(
    tar_builder: &mut tar::Builder<W>,
    base_dir: &Path,
    current_dir: &Path,
    seen_inodes: &mut HashMap<(u64, u64), PathBuf>, // Menyimpan (dev, ino) -> path pertama di arsip
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(current_dir)? {
        let entry = entry?;
        let path = entry.path();
        let rel_path = path
            .strip_prefix(base_dir)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        let meta = std::fs::symlink_metadata(&path)?;
        let file_type = meta.file_type();

        if file_type.is_dir() {
            tar_builder.append_dir(rel_path, &path)?;
            append_dir_safe(tar_builder, base_dir, &path, seen_inodes)?;
        } else if file_type.is_file() {
            // Cek apakah file ini adalah HARDLINK (nlink > 1) yang inode-nya sudah pernah diarsipkan
            let inode_key = (meta.dev(), meta.ino());
            if meta.nlink() > 1 {
                if let Some(first_rel_path) = seen_inodes.get(&inode_key) {
                    // Tulis sebagai HARDLINK (0 byte!) menunjuk ke file pertama di dalam arsip tar
                    let mut header = tar::Header::new_gnu();
                    header.set_metadata(&meta);
                    header.set_size(0);
                    header.set_entry_type(tar::EntryType::Link);
                    tar_builder.append_link(&mut header, rel_path, first_rel_path)?;
                    continue;
                } else {
                    seen_inodes.insert(inode_key, rel_path.to_path_buf());
                }
            }

            // File reguler biasa (atau kemunculan pertama dari hardlink)
            tar_builder.append_path_with_name(&path, rel_path)?;
        } else if file_type.is_symlink() {
            let link_target = std::fs::read_link(&path)?;
            let mut header = tar::Header::new_gnu();
            header.set_metadata(&meta);
            tar_builder.append_link(&mut header, rel_path, link_target)?;
        }
    }
    Ok(())
}

// helper auto unpack image build
pub async fn auto_unpack(
    image_name: String,
    image_tag: String,
    layer_digests: &[String],
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let blobs_path = format!("{}/blobs", IMAGES_PATH);
    let folder_name = format!("{}_{}", image_name.replace('/', "_"), image_tag);
    let rootfs_path = format!("{}/{}/rootfs", IMAGES_PATH, folder_name);

    if fs::try_exists(&rootfs_path).await.unwrap_or(false) {
        fs::remove_dir_all(&rootfs_path).await?;
    }
    fs::create_dir_all(&rootfs_path).await?;

    for (index, digest) in layer_digests.iter().enumerate() {
        let clean_name = digest.replace("sha256:", "");
        let cached_blob_path = format!("{}/{}", blobs_path, clean_name);

        if !fs::try_exists(&cached_blob_path).await.unwrap_or(false) {
            return Err(format!("Blob layer tidak ditemukan: {}", cached_blob_path).into());
        }

        println!(
            "Extracting layer [{}/{}]: {}",
            index + 1,
            layer_digests.len(),
            digest
        );

        let tarball_clone = cached_blob_path.clone();
        let rootfs_clone = rootfs_path.clone();

        tokio::task::spawn_blocking(move || -> Result<(), Box<dyn Error + Send + Sync>> {
            let tar_gz = std::fs::File::open(&tarball_clone)?;
            let tar = GzDecoder::new(BufReader::new(tar_gz));
            let mut archive = Archive::new(tar);
            archive.set_preserve_permissions(true);
            archive.set_unpack_xattrs(true);
            archive.unpack(&rootfs_clone)?;
            Ok(())
        })
        .await??;
    }
    Ok(())
}
