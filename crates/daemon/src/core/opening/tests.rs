use klang_player::KeyStore;

use super::*;

/// Built with the tests' guards by mistake, klang must not write the silent device into the
/// person's settings: the next saved setting would keep it. Nothing is opened here.
#[test]
fn the_persons_core_keeps_its_device() {
    let dir = std::env::temp_dir().join(format!("klang-own-device-{}", std::process::id()));
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.whose = Whose::Person;
    let mut settings = core.settings.get();
    settings.output.device = Some("alsa:klang-test".into());
    core.settings.set(settings);

    core.silence();

    let device = core.settings.get().output.device.clone();
    assert_eq!(device.as_deref(), Some("alsa:klang-test"));
}
