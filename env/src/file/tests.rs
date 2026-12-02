use super::IMAGE_EXTENSION_ALLOWLIST;

#[test]
fn image_allowlist_matches_enabled_codecs() {
    assert_eq!(
        *IMAGE_EXTENSION_ALLOWLIST,
        ["png", "jpg", "jpeg", "webp", "gif", "bmp"]
    );
    assert!(!IMAGE_EXTENSION_ALLOWLIST.contains(&"avif"));
}
