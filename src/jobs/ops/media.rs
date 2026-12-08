//! The two images the ops room uploads: the embedded artwork, or the owner's own files from
//! `[ops] banner` and `[ops] thumbnail`. A file is used as it is when it is a PNG or JPEG of at
//! most [`MAX_BYTES`]; otherwise the embedded image is uploaded and the reason is told once.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::render::{BANNER, BANNER_STEM, THUMB, THUMB_STEM};
use crate::config::ops::OpsSettings;

/// The largest image uploaded: 8 MiB, under Discord's 10 MiB upload limit.
pub(crate) const MAX_BYTES: u64 = 8 << 20;

static BANNER_BYTES: &[u8] = include_bytes!("../../../assets/panel-banner.jpg");
static THUMB_BYTES: &[u8] = include_bytes!("../../../assets/panel-thumb.jpg");

/// The formats Discord shows as an image that the hub takes, told by the first bytes rather than
/// the file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Png,
    Jpeg,
}

impl Format {
    fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(b"\xFF\xD8\xFF") {
            Some(Self::Jpeg)
        } else {
            None
        }
    }

    fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }
}

/// One image as a message uploads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Image {
    /// The attachment name: the role's stem and the format's extension, so Discord shows the
    /// image as what it is (`panel-banner.png`).
    pub(crate) name: String,
    pub(crate) bytes: Cow<'static, [u8]>,
    pub(crate) mime: &'static str,
    /// The owner's file this came from; `None` for the embedded artwork.
    pub(crate) file: Option<PathBuf>,
    /// See [`Image::digest`]; worked out once, when the image is read.
    digest: String,
}

/// What the files `[ops]` names are on disk, without reading them: each one's device, inode,
/// length and modification time. An unchanged pair is not read again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp([Option<(PathBuf, Option<[u64; 5]>)>; 2]);

impl Stamp {
    pub(crate) fn of(settings: &OpsSettings) -> Self {
        use std::os::unix::fs::MetadataExt;
        let one = |file: &Option<PathBuf>| {
            let file = file.as_deref()?;
            let found = expand(file)
                .and_then(|path| std::fs::metadata(path).ok())
                .map(|m| {
                    [
                        m.dev(),
                        m.ino(),
                        m.len(),
                        m.mtime().cast_unsigned(),
                        m.mtime_nsec().cast_unsigned(),
                    ]
                });
            Some((file.to_path_buf(), found))
        };
        Self([one(&settings.banner), one(&settings.thumbnail)])
    }
}

/// The panel's banner and the alerts' thumbnail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Media {
    pub(crate) banner: Image,
    pub(crate) thumbnail: Image,
}

impl Default for Media {
    fn default() -> Self {
        Self {
            banner: embedded(BANNER, BANNER_BYTES),
            thumbnail: embedded(THUMB, THUMB_BYTES),
        }
    }
}

impl Media {
    /// The images `[ops]` names, with the embedded artwork for each one that is unset, missing,
    /// unreadable, over [`MAX_BYTES`] or not a PNG or JPEG. The second part says, once per
    /// [`Media::load`] call, why a configured file was not used.
    pub(crate) fn load(settings: &OpsSettings) -> (Self, Vec<String>) {
        let mut complaints = Vec::new();
        let banner = image(
            "banner",
            BANNER,
            BANNER_STEM,
            BANNER_BYTES,
            settings.banner.as_deref(),
            &mut complaints,
        );
        let thumbnail = image(
            "thumbnail",
            THUMB,
            THUMB_STEM,
            THUMB_BYTES,
            settings.thumbnail.as_deref(),
            &mut complaints,
        );
        (Self { banner, thumbnail }, complaints)
    }
}

impl Image {
    /// What this image is, by name and bytes: empty for the embedded artwork, so a message that
    /// shows it never counts as changed and an unset key never uploads anything again.
    pub(crate) fn digest(&self) -> String {
        self.digest.clone()
    }
}

/// The digest of an owner's image, by its attachment name and bytes.
fn digest_of(name: &str, bytes: &[u8]) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "{name} {}", crate::config::sha256_hex(bytes));
    crate::config::sha256_hex(text.as_bytes())
}

/// What `cataly config check` says about the images `[ops]` names: each file it cannot use and the
/// embedded image shown instead. The configuration stays valid.
pub(crate) fn warnings(settings: &OpsSettings) -> Vec<String> {
    Media::load(settings).1
}

/// The embedded artwork under the name it ships as.
fn embedded(name: &'static str, bytes: &'static [u8]) -> Image {
    Image {
        name: name.to_string(),
        bytes: Cow::Borrowed(bytes),
        mime: "image/jpeg",
        file: None,
        digest: String::new(),
    }
}

/// The owner's image when it can be used, else the embedded one with the reason added.
fn image(
    key: &str,
    embedded_name: &'static str,
    stem: &'static str,
    embedded_bytes: &'static [u8],
    file: Option<&Path>,
    complaints: &mut Vec<String>,
) -> Image {
    let Some(file) = file else {
        return embedded(embedded_name, embedded_bytes);
    };
    match read(file) {
        Ok((format, bytes)) => {
            let name = format!("{stem}.{}", format.ext());
            Image {
                digest: digest_of(&name, &bytes),
                name,
                bytes: Cow::Owned(bytes),
                mime: format.mime(),
                file: Some(file.to_path_buf()),
            }
        }
        Err(why) => {
            complaints.push(format!(
                "[ops] {key} {}: {why}; the embedded image is used",
                file.display()
            ));
            embedded(embedded_name, embedded_bytes)
        }
    }
}

/// The bytes of a PNG or JPEG file of at most [`MAX_BYTES`].
fn read(file: &Path) -> Result<(Format, Vec<u8>), String> {
    let file = expand(file).ok_or("HOME is not set to an absolute path")?;
    // A link to the owner's image is theirs too, so the link is followed.
    let before = std::fs::metadata(&file).map_err(|e| e.kind().to_string())?;
    if !before.is_file() {
        return Err("not a regular file".into());
    }
    if before.len() > MAX_BYTES {
        return Err(format!("larger than {} MiB", MAX_BYTES >> 20));
    }
    let bytes = std::fs::read(&file).map_err(|e| e.kind().to_string())?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_BYTES {
        return Err(format!("larger than {} MiB", MAX_BYTES >> 20));
    }
    let format = Format::of(&bytes).ok_or("not a PNG or JPEG image")?;
    Ok((format, bytes))
}

/// `~/…` from the hub's home folder; every other path as it is.
fn expand(path: &Path) -> Option<PathBuf> {
    let Some(rest) = path.to_str().and_then(|p| p.strip_prefix("~/")) else {
        return Some(path.to_path_buf());
    };
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    Some(home.join(rest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::fs::tests::scratch;

    /// A JPEG header and a byte that tells it from the embedded one.
    const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0a custom banner";
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";

    fn settings(banner: Option<&Path>, thumbnail: Option<&Path>) -> OpsSettings {
        OpsSettings {
            banner: banner.map(Path::to_path_buf),
            thumbnail: thumbnail.map(Path::to_path_buf),
            ..OpsSettings::default()
        }
    }

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn unset_images_are_the_embedded_artwork() {
        let media = Media::default();
        assert_eq!(media.banner.name, "panel-banner.jpg");
        assert_eq!(media.thumbnail.name, "panel-thumb.jpg");
        assert_eq!(media.banner.mime, "image/jpeg");
        assert!(media.banner.bytes.starts_with(b"\xFF\xD8\xFF"));
        assert_eq!(media.banner.digest(), "");
        assert_eq!(media.thumbnail.digest(), "");
        let (loaded, complaints) = Media::load(&OpsSettings::default());
        assert_eq!(loaded, media);
        assert_eq!(complaints, Vec::<String>::new());
    }

    #[test]
    fn the_owner_s_images_keep_their_format_in_the_name() {
        let dir = scratch("ops-media-name");
        let png = write(&dir, "banner.png", PNG);
        let jpg = write(&dir, "thumb.jpg", JPEG);
        let (media, complaints) = Media::load(&settings(Some(&png), Some(&jpg)));
        assert!(complaints.is_empty(), "{complaints:?}");
        assert_eq!(media.banner.name, "panel-banner.png");
        assert_eq!(media.banner.mime, "image/png");
        assert_eq!(media.banner.bytes.as_ref(), PNG);
        assert_eq!(media.banner.file.as_deref(), Some(png.as_path()));
        assert_eq!(media.thumbnail.name, "panel-thumb.jpg");
        assert_eq!(media.thumbnail.mime, "image/jpeg");
        assert_eq!(media.thumbnail.bytes.as_ref(), JPEG);
        assert_ne!(media.banner.digest(), "");
        assert_ne!(media.thumbnail.digest(), "");
    }

    #[test]
    fn a_bad_file_falls_back_to_the_embedded_image_with_the_reason() {
        let dir = scratch("ops-media-bad");
        let text = write(&dir, "banner.txt", b"not an image at all");
        let too_big = usize::try_from(MAX_BYTES + 1).unwrap();
        let big = write(&dir, "big.png", &vec![b'\x89'; too_big]);
        let missing = dir.join("gone.jpg");
        let dir = scratch("ops-media-dir");
        let folder = dir.to_path_buf();
        for (path, reason) in [
            (&text, Some("not a PNG or JPEG image")),
            (&big, Some("larger than 8 MiB")),
            (&missing, None),
            (&folder, Some("not a regular file")),
        ] {
            let (media, complaints) = Media::load(&settings(Some(path), None));
            assert_eq!(media, Media::default(), "{}", path.display());
            assert_eq!(media.banner.digest(), "");
            assert_eq!(complaints.len(), 1, "{complaints:?}");
            let told = &complaints[0];
            assert!(told.contains(&path.display().to_string()), "{told}");
            assert!(told.contains("the embedded image is used"), "{told}");
            if let Some(reason) = reason {
                assert!(told.contains(reason), "{told}");
            }
        }
    }

    #[test]
    fn a_custom_image_of_the_embedded_format_still_changes_the_digest() {
        let dir = scratch("ops-media-digest");
        let jpg = write(&dir, "banner.jpg", JPEG);
        let (custom, _) = Media::load(&settings(Some(&jpg), None));
        assert_eq!(custom.banner.name, "panel-banner.jpg");
        assert_ne!(custom.banner.digest(), Media::default().banner.digest());
        assert_eq!(
            custom.banner.digest(),
            Media::load(&settings(Some(&jpg), None)).0.banner.digest()
        );
    }

    #[test]
    fn a_tilde_path_is_from_the_hub_s_home() {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        assert_eq!(
            expand(Path::new("~/skin/b.jpg")),
            home.map(|h| h.join("skin/b.jpg"))
        );
        assert_eq!(
            expand(Path::new("/srv/b.jpg")),
            Some(PathBuf::from("/srv/b.jpg"))
        );
    }
}
