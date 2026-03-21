use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::YumiError;

/// A board supported by Yumi Imager.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Board {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub brand: String,
    pub icon: String,
    pub os: Vec<OsImage>,
}

/// An OS image available for flashing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsImage {
    pub id: String,
    pub name: String,
    pub version: String,
    pub size: String,
    pub url: String,
    pub sha256: String,
    /// The board this image belongs to ("custom" for drag & drop).
    #[serde(default = "default_board_id")]
    pub board_id: String,
    /// Detected archive format (img, gz, xz, zip).
    #[serde(default)]
    pub format: String,
}

fn default_board_id() -> String {
    String::new()
}

/// The full image catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub boards: Vec<Board>,
}

/// Load the embedded catalog from the JSON string.
pub fn load_catalog(json: &str) -> Result<Catalog, YumiError> {
    let mut catalog: Catalog =
        serde_json::from_str(json).map_err(|e| YumiError::ExtractionFailed(e.to_string()))?;

    // Populate board_id on each OsImage from its parent board
    for board in &mut catalog.boards {
        for os in &mut board.os {
            if os.board_id.is_empty() {
                os.board_id = board.id.clone();
            }
            if os.format.is_empty() {
                os.format = detect_format_from_url(&os.url);
            }
        }
    }

    Ok(catalog)
}

/// Get OS images available for a specific board.
pub fn get_os_for_board(catalog: &Catalog, board_id: &str) -> Vec<OsImage> {
    catalog
        .boards
        .iter()
        .find(|b| b.id == board_id)
        .map(|b| b.os.clone())
        .unwrap_or_default()
}

/// Create an OsImage from a local file path (drag & drop / browse).
///
/// Detects the archive format from the file extension.
/// Returns an error if the format is not supported.
pub fn image_from_path(path: &str) -> Result<OsImage, YumiError> {
    let p = Path::new(path);
    let filename = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");

    let format = detect_format(filename)?;

    Ok(OsImage {
        id: "custom".to_string(),
        name: filename.to_string(),
        version: String::new(),
        size: String::new(),
        url: path.to_string(),
        sha256: String::new(),
        board_id: "custom".to_string(),
        format,
    })
}

/// Detect archive format from a filename.
/// Supported: .img, .img.gz, .img.xz, .zip
fn detect_format(filename: &str) -> Result<String, YumiError> {
    let lower = filename.to_lowercase();
    if lower.ends_with(".img.gz") {
        Ok("gz".to_string())
    } else if lower.ends_with(".img.xz") {
        Ok("xz".to_string())
    } else if lower.ends_with(".zip") {
        Ok("zip".to_string())
    } else if lower.ends_with(".img") {
        Ok("img".to_string())
    } else {
        Err(YumiError::UnsupportedFormat(format!(
            "unsupported file: {filename}"
        )))
    }
}

/// Detect archive format from a URL string.
fn detect_format_from_url(url: &str) -> String {
    // Extract the last path segment
    let filename = url.rsplit('/').next().unwrap_or(url);
    detect_format(filename).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_CATALOG: &str = r#"{
        "boards": [
            {
                "id": "smartpi-one",
                "name": "SmartPi One",
                "brand": "Yumi Lab",
                "icon": "boards/smartpi-one.png",
                "os": [
                    {
                        "id": "retromi",
                        "name": "RetroMi",
                        "version": "1.0.5",
                        "size": "2.5 GB",
                        "url": "https://example.com/RetroMi-v1.0.5.img.xz",
                        "sha256": "abc123"
                    }
                ]
            },
            {
                "id": "raspberry-pi",
                "name": "Raspberry Pi",
                "brand": "Raspberry Pi",
                "icon": "boards/raspberry-pi.png",
                "os": []
            }
        ]
    }"#;

    #[test]
    fn test_load_catalog() {
        let catalog = load_catalog(TEST_CATALOG).unwrap();
        assert_eq!(catalog.boards.len(), 2);
        assert_eq!(catalog.boards[0].id, "smartpi-one");
        assert_eq!(catalog.boards[0].os.len(), 1);
        assert_eq!(catalog.boards[0].os[0].board_id, "smartpi-one");
        assert_eq!(catalog.boards[0].os[0].format, "xz");
    }

    #[test]
    fn test_get_os_for_board() {
        let catalog = load_catalog(TEST_CATALOG).unwrap();
        let os_list = get_os_for_board(&catalog, "smartpi-one");
        assert_eq!(os_list.len(), 1);
        assert_eq!(os_list[0].id, "retromi");

        let empty = get_os_for_board(&catalog, "raspberry-pi");
        assert!(empty.is_empty());

        let unknown = get_os_for_board(&catalog, "nonexistent");
        assert!(unknown.is_empty());
    }

    #[test]
    fn test_image_from_path() {
        let img = image_from_path("/tmp/test.img.gz").unwrap();
        assert_eq!(img.format, "gz");
        assert_eq!(img.board_id, "custom");
        assert_eq!(img.name, "test.img.gz");

        let img = image_from_path("/tmp/test.img.xz").unwrap();
        assert_eq!(img.format, "xz");

        let img = image_from_path("/tmp/test.zip").unwrap();
        assert_eq!(img.format, "zip");

        let img = image_from_path("/tmp/test.img").unwrap();
        assert_eq!(img.format, "img");
    }

    #[test]
    fn test_image_from_path_unsupported() {
        let result = image_from_path("/tmp/test.tar");
        assert!(result.is_err());
    }

    #[test]
    fn test_detect_format_case_insensitive() {
        let img = image_from_path("/tmp/MyImage.IMG.GZ").unwrap();
        assert_eq!(img.format, "gz");

        let img = image_from_path("/tmp/OS.IMG.XZ").unwrap();
        assert_eq!(img.format, "xz");

        let img = image_from_path("/tmp/Archive.ZIP").unwrap();
        assert_eq!(img.format, "zip");
    }

    #[test]
    fn test_detect_format_from_url() {
        let catalog_json = r#"{
            "boards": [{
                "id": "test",
                "name": "Test",
                "icon": "test.png",
                "os": [{
                    "id": "os1",
                    "name": "OS 1",
                    "version": "1.0",
                    "size": "1 GB",
                    "url": "https://example.com/releases/os.img.gz",
                    "sha256": "abc"
                }]
            }]
        }"#;
        let catalog = load_catalog(catalog_json).unwrap();
        assert_eq!(catalog.boards[0].os[0].format, "gz");
    }

    #[test]
    fn test_load_catalog_invalid_json() {
        let result = load_catalog("not valid json");
        assert!(result.is_err());
    }

    #[test]
    fn test_catalog_empty_boards() {
        let catalog = load_catalog(r#"{"boards": []}"#).unwrap();
        assert!(catalog.boards.is_empty());
    }
}
