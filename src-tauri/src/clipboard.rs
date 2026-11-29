use arboard::{Clipboard, ImageData};
use std::borrow::Cow;
use std::path::Path;

/// Decodes a local image file and places its RGBA bitmap on the OS clipboard.
pub fn copy_image_file(path: &Path) -> Result<(), String> {
    let img = image::open(path)
        .map_err(|e| format!("이미지 파일을 열 수 없습니다 ({}): {}", path.display(), e))?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();

    let mut clipboard =
        Clipboard::new().map_err(|e| format!("시스템 클립보드 접근 실패: {}", e))?;
    clipboard
        .set_image(ImageData {
            width: width as usize,
            height: height as usize,
            bytes: Cow::Owned(rgba.into_raw()),
        })
        .map_err(|e| format!("클립보드 이미지 복사 실패: {}", e))?;

    Ok(())
}

/// Places plain UTF-8 text on the OS clipboard.
pub fn copy_text(text: &str) -> Result<(), String> {
    let mut clipboard =
        Clipboard::new().map_err(|e| format!("시스템 클립보드 접근 실패: {}", e))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("클립보드 텍스트 복사 실패: {}", e))?;
    Ok(())
}
