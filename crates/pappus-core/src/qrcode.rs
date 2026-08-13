use crate::config::model::Server;
use crate::share_link::{generate_share_link, parse_share_link};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum QrError {
    #[error("share link: {0}")]
    Link(String),
    #[error("image: {0}")]
    Image(String),
    #[error("no qr code found")]
    NotFound,
}

pub fn generate_qrcode_png(server: &Server) -> Result<Vec<u8>, QrError> {
    let link = generate_share_link(server).map_err(|e| QrError::Link(e.to_string()))?;
    let code = qrcode::QrCode::new(link.as_bytes()).map_err(|e| QrError::Image(e.to_string()))?;
    let img = code
        .render::<image::Luma<u8>>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .build();
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageLuma8(img)
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| QrError::Image(e.to_string()))?;
    Ok(buf.into_inner())
}

pub fn decode_qrcode_png(bytes: &[u8]) -> Result<Server, QrError> {
    let img = image::load_from_memory(bytes).map_err(|e| QrError::Image(e.to_string()))?;
    let gray = img.to_luma8();
    let (w, h) = gray.dimensions();
    let source = rxing::Luma8LuminanceSource::new(gray.to_vec(), w, h);
    let mut bitmap = rxing::BinaryBitmap::new(rxing::common::HybridBinarizer::new(source));
    let mut reader = rxing::MultiFormatReader::default();
    use rxing::Reader as _;
    let result = reader.decode(&mut bitmap).map_err(|_| QrError::NotFound)?;
    parse_share_link(result.getText()).map_err(|e| QrError::Link(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::{Server, ServerType};

    fn server() -> Server {
        Server {
            id: "a".into(),
            type_: ServerType::Shadowsocks,
            name: "n".into(),
            host: "1.2.3.4".into(),
            port: 8388,
            password: "pwd".into(),
            cipher: Some("aes-256-gcm".into()),
            sni: None,
            udp: true,
            insecure: false,
            ..Default::default()
        }
    }

    #[test]
    fn png_signature() {
        let png = generate_qrcode_png(&server()).unwrap();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    }

    #[test]
    fn roundtrip_generate_decode() {
        let png = generate_qrcode_png(&server()).unwrap();
        let decoded = decode_qrcode_png(&png).unwrap();
        assert_eq!(decoded.host, "1.2.3.4");
        assert_eq!(decoded.port, 8388);
        assert_eq!(decoded.password, "pwd");
    }

    #[test]
    fn invalid_image_errors() {
        assert!(matches!(
            decode_qrcode_png(b"not a png"),
            Err(QrError::Image(_))
        ));
    }
}
