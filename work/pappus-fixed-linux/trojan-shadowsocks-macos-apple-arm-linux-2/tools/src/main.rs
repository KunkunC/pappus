use image::RgbImage;

fn main() {
    let size = 1024u32;
    let mut img = RgbImage::from_pixel(size, size, image::Rgb([24, 42, 76]));
    let cx = 512.0f64;
    let cy = 512.0f64;
    let outer = 300.0f64;
    let inner = 130.0f64;
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f64 - cx).powi(2) + (y as f64 - cy).powi(2)).sqrt();
            if d <= outer && d >= inner {
                img.put_pixel(x, y, image::Rgb([255, 255, 255]));
            }
        }
    }
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "apps/pappus-gui/src-tauri/icons/icon-source.png".into());
    img.save(&out).unwrap();
    println!("icon written to {out}");
}
