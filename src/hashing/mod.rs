//! File hashing module

use anyhow::Result;
use sha2::{Digest, Sha256};
use std::path::Path;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, BufReader};

/// File hashes
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FileHashes {
    /// SHA-256 hash
    pub sha256: String,
    /// File size in bytes
    pub size: u64,
}

impl FileHashes {
    /// Calculate SHA-256 hash of a file
    pub async fn calculate(path: &Path) -> Result<Self> {
        let file = File::open(path).await?;
        let metadata = file.metadata().await?;
        let size = metadata.len();

        let mut hasher = Sha256::new();
        let mut reader = BufReader::new(file);
        let mut buffer = vec![0u8; 8192];

        loop {
            let bytes_read = reader.read(&mut buffer).await?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }

        let hash = hasher.finalize();
        let sha256 = hex::encode(hash);

        Ok(Self { sha256, size })
    }

    /// Verify file against a known hash
    pub fn verify(&self, expected_hash: &str) -> bool {
        self.sha256.eq_ignore_ascii_case(expected_hash)
    }

    /// Format hash for display (truncated)
    pub fn format_short(&self) -> String {
        if self.sha256.len() < 16 {
            self.sha256.clone()
        } else {
            format!(
                "{}...{}",
                &self.sha256[..8],
                &self.sha256[self.sha256.len() - 8..]
            )
        }
    }
}

/// Calculate hash with progress callback
pub async fn calculate_with_progress<F>(path: &Path, mut progress: F) -> Result<FileHashes>
where
    F: FnMut(u64, u64) + Send,
{
    let file = File::open(path).await?;
    let metadata = file.metadata().await?;
    let size = metadata.len();

    let mut hasher = Sha256::new();
    let mut reader = BufReader::new(file);
    let mut buffer = vec![0u8; 8192];
    let mut total_read = 0u64;

    loop {
        let bytes_read = reader.read(&mut buffer).await?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
        total_read += bytes_read as u64;
        progress(total_read, size);
    }

    let hash = hasher.finalize();
    let sha256 = hex::encode(hash);

    Ok(FileHashes { sha256, size })
}

#[cfg(test)]
mod tests {
    use super::FileHashes;

    #[test]
    fn format_short_handles_uncomputed_hash() {
        let hashes = FileHashes {
            sha256: String::new(),
            size: 0,
        };
        assert_eq!(hashes.format_short(), "");
    }
}
