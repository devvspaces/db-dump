use anyhow::Result;
use bzip2::write::BzEncoder;
use bzip2::Compression as BzCompression;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use crate::db::models::CompressionType;

pub struct CompressionHandler;

impl CompressionHandler {
    /// Creates a compressed writer based on the compression type
    pub fn create_writer(
        path: &Path,
        compression: &CompressionType,
    ) -> Result<Box<dyn Write>> {
        let file = File::create(path)?;

        let writer: Box<dyn Write> = match compression {
            CompressionType::Gzip => Box::new(GzEncoder::new(file, Compression::default())),
            CompressionType::Bzip2 => Box::new(BzEncoder::new(file, BzCompression::default())),
            CompressionType::None => Box::new(file),
        };

        Ok(writer)
    }

    /// Compresses data and writes to file
    pub fn compress_to_file(
        data: &[u8],
        path: &Path,
        compression: &CompressionType,
    ) -> Result<()> {
        let mut writer = Self::create_writer(path, compression)?;
        writer.write_all(data)?;
        writer.flush()?;
        Ok(())
    }

    /// Creates a pipe writer that can be used with subprocess output
    pub fn create_pipe_writer(
        path: &Path,
        compression: &CompressionType,
    ) -> Result<impl Write> {
        let file = File::create(path)?;

        match compression {
            CompressionType::Gzip => Ok(CompressWriter::Gzip(GzEncoder::new(
                file,
                Compression::default(),
            ))),
            CompressionType::Bzip2 => Ok(CompressWriter::Bzip2(BzEncoder::new(
                file,
                BzCompression::default(),
            ))),
            CompressionType::None => Ok(CompressWriter::None(file)),
        }
    }
}

/// A unified writer that handles different compression types
pub enum CompressWriter {
    Gzip(GzEncoder<File>),
    Bzip2(BzEncoder<File>),
    None(File),
}

impl Write for CompressWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            CompressWriter::Gzip(encoder) => encoder.write(buf),
            CompressWriter::Bzip2(encoder) => encoder.write(buf),
            CompressWriter::None(file) => file.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            CompressWriter::Gzip(encoder) => encoder.flush(),
            CompressWriter::Bzip2(encoder) => encoder.flush(),
            CompressWriter::None(file) => file.flush(),
        }
    }
}

impl Drop for CompressWriter {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn test_gzip_compression() {
        let temp_dir = std::env::temp_dir();
        let path = temp_dir.join("test_gzip.sql.gz");

        let data = b"SELECT * FROM users;";
        CompressionHandler::compress_to_file(data, &path, &CompressionType::Gzip).unwrap();

        assert!(path.exists());
        assert!(path.metadata().unwrap().len() > 0);

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn test_no_compression() {
        let temp_dir = std::env::temp_dir();
        let path = temp_dir.join("test_none.sql");

        let data = b"SELECT * FROM users;";
        CompressionHandler::compress_to_file(data, &path, &CompressionType::None).unwrap();

        assert!(path.exists());

        let mut file = File::open(&path).unwrap();
        let mut contents = Vec::new();
        file.read_to_end(&mut contents).unwrap();

        assert_eq!(contents, data);

        std::fs::remove_file(path).unwrap();
    }
}
