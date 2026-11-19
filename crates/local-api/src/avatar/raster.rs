use super::{AvatarError, MAX_INPUT_BYTES, MAX_OUTPUT_BYTES};
use image::{ImageEncoder, ImageFormat};
use std::io::{Cursor, Write};

pub(super) fn normalize(encoded: super::network::EncodedAvatar) -> Result<Vec<u8>, AvatarError> {
    if encoded.bytes.len() > MAX_INPUT_BYTES {
        return Err(AvatarError::TooLarge);
    }
    let format = match encoded.mime.as_str() {
        "image/png" => ImageFormat::Png,
        "image/jpeg" => ImageFormat::Jpeg,
        "image/webp" => ImageFormat::WebP,
        _ => return Err(AvatarError::ContentType),
    };
    if image::guess_format(&encoded.bytes).map_err(AvatarError::Decode)? != format {
        return Err(AvatarError::ContentType);
    }
    let mut reader = image::ImageReader::with_format(Cursor::new(encoded.bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(512);
    limits.max_image_height = Some(512);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().map_err(AvatarError::Decode)?;
    if decoded.width() == 0
        || decoded.height() == 0
        || decoded.width() > 512
        || decoded.height() > 512
    {
        return Err(AvatarError::TooLarge);
    }
    let pixels = decoded.to_rgba8();
    let mut output = BoundedPng {
        bytes: Vec::new(),
        overflow: false,
    };
    let result = image::codecs::png::PngEncoder::new(&mut output).write_image(
        pixels.as_raw(),
        pixels.width(),
        pixels.height(),
        image::ExtendedColorType::Rgba8,
    );
    if output.overflow {
        return Err(AvatarError::TooLarge);
    }
    result.map_err(AvatarError::Decode)?;
    Ok(output.bytes)
}
struct BoundedPng {
    bytes: Vec<u8>,
    overflow: bool,
}
impl Write for BoundedPng {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.bytes.len() + bytes.len() > MAX_OUTPUT_BYTES {
            self.overflow = true;
            return Err(std::io::Error::other("avatar output limit"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
