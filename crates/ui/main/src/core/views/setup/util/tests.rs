use super::resources_ready;

#[test]
fn setup_readiness_requires_clip() {
    assert!(resources_ready(true));
    assert!(!resources_ready(false));
}
