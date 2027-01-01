//! A file from between 0.1 and 0.2, where a headphone profile was the equalizer.

use super::*;

const OLD: &str = "
dsp:
  preamp-db: -4.5
  hearing: headphones
  eq:
    enabled: true
    bands: [{ kind: peak, hz: 100.0, gain-db: 2.0, q: 1.0 }]
eq-profile: Example · Anna
eq-per-device: true
device-eqs:
  phones:
    preamp-db: -6.0
    eq:
      enabled: false
      bands: [{ kind: peak, hz: 200.0, gain-db: -3.0, q: 1.0 }]
    profile: Example · Ben
  speakers:
    preamp-db: -2.0
    eq: { enabled: true, bands: [{ kind: peak, hz: 300.0, gain-db: 1.0, q: 1.0 }] }
";

#[test]
fn a_named_equalizer_is_read_as_the_headphones_curve() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    std::fs::write(&file, OLD).unwrap();

    let mut settings = Settings::load(&file, KeyStore::Memory).unwrap();

    let curve = &settings.dsp.headphone_curve;
    assert_eq!(curve.name, "Example · Anna");
    assert_eq!(curve.preamp_db, -4.5);
    assert!(curve.filters.enabled);
    assert_eq!(curve.filters.bands[0].hz, 100.0);
    assert_eq!(settings.dsp.eq, EqSettings::default());
    assert_eq!(settings.dsp.preamp_db, 0.0);

    let phones = &settings.device_eqs["phones"];
    assert_eq!(phones.headphone_curve.name, "Example · Ben");
    assert_eq!(phones.headphone_curve.preamp_db, -6.0);
    assert!(!phones.headphone_curve.filters.enabled);
    assert_eq!(phones.eq, EqSettings::default());
    assert_eq!(phones.preamp_db, 0.0);

    // A device without a profile keeps its equalizer.
    let speakers = &settings.device_eqs["speakers"];
    assert_eq!(speakers.preamp_db, -2.0);
    assert!(speakers.eq.enabled);
    assert_eq!(speakers.headphone_curve, Default::default());

    settings.save(&file, KeyStore::Memory).unwrap();
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(!written.contains("eq-profile"), "{written}");
    assert!(!written.contains(" profile:"), "{written}");
    assert_eq!(Settings::load(&file, KeyStore::Memory).unwrap(), settings);
}
