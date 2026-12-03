//! Zero-dependency 16-bit stereo PCM WAV file writer.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

/// Writes interleaved 16-bit stereo PCM audio to a RIFF/WAVE file.
pub fn write_wav_file<P: AsRef<Path>>(
    path: P,
    sample_rate: u32,
    left: &[f32],
    right: &[f32],
) -> io::Result<()> {
    let num_samples = left.len().min(right.len());
    let mut file = File::create(path)?;

    let num_channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * (num_channels as u32) * ((bits_per_sample / 8) as u32);
    let block_align = num_channels * (bits_per_sample / 8);
    let data_chunk_size = (num_samples as u32) * (block_align as u32);
    let riff_chunk_size = 36 + data_chunk_size;

    // RIFF header
    file.write_all(b"RIFF")?;
    file.write_all(&riff_chunk_size.to_le_bytes())?;
    file.write_all(b"WAVE")?;

    // fmt chunk
    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?; // Subchunk1Size (16 for PCM)
    file.write_all(&1u16.to_le_bytes())?; // AudioFormat (1 for PCM)
    file.write_all(&num_channels.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&bits_per_sample.to_le_bytes())?;

    // data chunk
    file.write_all(b"data")?;
    file.write_all(&data_chunk_size.to_le_bytes())?;

    // Interleaved 16-bit PCM samples
    let mut buffer = Vec::with_capacity(num_samples * 4);
    for i in 0..num_samples {
        let sample_l = (left[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        let sample_r = (right[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        buffer.extend_from_slice(&sample_l.to_le_bytes());
        buffer.extend_from_slice(&sample_r.to_le_bytes());
    }
    file.write_all(&buffer)?;
    file.flush()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wav_header_structure() {
        let l = [0.1, -0.2, 0.3];
        let r = [-0.1, 0.2, -0.3];
        let tmp_path = std::env::temp_dir().join("resonx_test_header.wav");
        write_wav_file(&tmp_path, 44100, &l, &r).unwrap();

        let bytes = std::fs::read(&tmp_path).unwrap();
        assert!(bytes.len() >= 44);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[12..16], b"fmt ");
        assert_eq!(&bytes[36..40], b"data");

        let _ = std::fs::remove_file(tmp_path);
    }

    #[test]
    fn test_wav_clamping_and_stereo_interleaving() {
        let l = [2.5, -2.5, 0.0];
        let r = [-1.0, 1.0, 0.5];
        let tmp_path = std::env::temp_dir().join("resonx_test_clamp.wav");
        write_wav_file(&tmp_path, 48000, &l, &r).unwrap();

        let bytes = std::fs::read(&tmp_path).unwrap();
        assert_eq!(bytes.len(), 44 + 3 * 4);
        let l0 = i16::from_le_bytes([bytes[44], bytes[45]]);
        let r0 = i16::from_le_bytes([bytes[46], bytes[47]]);
        let l1 = i16::from_le_bytes([bytes[48], bytes[49]]);
        let r1 = i16::from_le_bytes([bytes[50], bytes[51]]);
        assert_eq!(l0, 32767);
        assert_eq!(r0, -32767);
        assert_eq!(l1, -32767);
        assert_eq!(r1, 32767);

        let _ = std::fs::remove_file(tmp_path);
    }

    #[test]
    fn test_wav_empty_and_mismatched_lengths() {
        let tmp_empty = std::env::temp_dir().join("resonx_test_empty.wav");
        write_wav_file(&tmp_empty, 44100, &[], &[]).unwrap();
        let bytes_empty = std::fs::read(&tmp_empty).unwrap();
        assert_eq!(bytes_empty.len(), 44);
        assert_eq!(u32::from_le_bytes(bytes_empty[40..44].try_into().unwrap()), 0);
        let _ = std::fs::remove_file(tmp_empty);

        let tmp_mismatch = std::env::temp_dir().join("resonx_test_mismatch.wav");
        write_wav_file(&tmp_mismatch, 44100, &[0.5, -0.5, 0.25], &[0.1]).unwrap();
        let bytes_mismatch = std::fs::read(&tmp_mismatch).unwrap();
        assert_eq!(bytes_mismatch.len(), 44 + 4);
        let _ = std::fs::remove_file(tmp_mismatch);
    }

    #[test]
    fn test_wav_header_metadata_fields() {
        let l = [0.0; 10];
        let r = [0.0; 10];
        let tmp_path = std::env::temp_dir().join("resonx_test_meta.wav");
        write_wav_file(&tmp_path, 48000, &l, &r).unwrap();

        let bytes = std::fs::read(&tmp_path).unwrap();
        let riff_size = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let channels = u16::from_le_bytes(bytes[22..24].try_into().unwrap());
        let sample_rate = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
        let byte_rate = u32::from_le_bytes(bytes[28..32].try_into().unwrap());
        let data_size = u32::from_le_bytes(bytes[40..44].try_into().unwrap());

        assert_eq!(channels, 2);
        assert_eq!(sample_rate, 48000);
        assert_eq!(byte_rate, 48000 * 4);
        assert_eq!(data_size, 40);
        assert_eq!(riff_size, 36 + 40);

        let _ = std::fs::remove_file(tmp_path);
    }

    #[test]
    fn test_wav_single_sample_stereo_encoding() {
        let tmp_path = std::env::temp_dir().join("resonx_test_single.wav");
        write_wav_file(&tmp_path, 44100, &[0.5], &[-0.5]).unwrap();
        let bytes = std::fs::read(&tmp_path).unwrap();
        assert_eq!(bytes.len(), 48);
        let _ = std::fs::remove_file(tmp_path);
    }

    #[test]
    fn test_wav_non_finite_samples_do_not_panic() {
        let tmp_path = std::env::temp_dir().join("resonx_test_nan.wav");
        write_wav_file(&tmp_path, 44100, &[f32::NAN], &[f32::INFINITY]).unwrap();
        let bytes = std::fs::read(&tmp_path).unwrap();
        assert_eq!(bytes.len(), 48);
        let _ = std::fs::remove_file(tmp_path);
    }

    #[test]
    fn test_wav_44100_sample_rate_header_bytes() {
        let tmp_path = std::env::temp_dir().join("resonx_test_44100.wav");
        write_wav_file(&tmp_path, 44100, &[0.0], &[0.0]).unwrap();
        let bytes = std::fs::read(&tmp_path).unwrap();
        let sr = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
        assert_eq!(sr, 44100);
        let _ = std::fs::remove_file(tmp_path);
    }

    #[test]
    fn test_wav_negative_full_scale_clamping() {
        let tmp_path = std::env::temp_dir().join("resonx_test_neg_clamp.wav");
        write_wav_file(&tmp_path, 44100, &[-2.0], &[2.0]).unwrap();
        let bytes = std::fs::read(&tmp_path).unwrap();
        assert_eq!(bytes.len(), 48);
        let _ = std::fs::remove_file(tmp_path);
    }
}
