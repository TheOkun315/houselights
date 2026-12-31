//! Provider boundary tests: no hub listener, USB port, or fixed network port.
use super::*;

#[test]
fn ha_ids_never_enter_hub_know_set_or_place_copy() {
    let _turn = test_turn();
    test_over();
    let ha = "ha:light.hall".to_owned();
    let zigbee = "00158D0001A2B3C4:1";
    test_light(&ha, "HA hall", "Hall", false);
    test_light(zigbee, "Hub hall", "Hall", false);
    test_hub();
    {
        let mut state = state();
        state.hubs.push(Connected::new(
            "extra",
            Hub {
                id: "EXTRA".into(),
                ..Hub::default()
            },
        ));
        hear(&mut state, "extra", "STANDBY:0:1");
        assert_eq!(state.hubs[1].out, [format!("KNOW:{zigbee}\n")]);
        assert!(!hear(&mut state, "test", &format!("LIGHT:{ha}:on")));
        assert_eq!(
            state.heard[&ha].on,
            Some(false),
            "a hub cannot spoof HA state"
        );
        hear_copy(&mut state, "test", "1/1:dummy");
        assert!(
            state
                .copy
                .as_ref()
                .is_none_or(|copy| !copy.lights.contains(&ha))
        );
    }
    assert!(
        set(&[ha.clone(), zigbee.into()], true).is_err(),
        "mixed failures are reported"
    );
    assert_eq!(
        test_hub(),
        [format!("SET:{zigbee}:on\n")],
        "HA failure does not block hub lights"
    );
    assert!(
        building()
            .lights
            .iter()
            .find(|l| l.id == ha)
            .unwrap()
            .on
            .is_none(),
        "a hub cannot make HA appear reached"
    );
    forget(&ha).unwrap();
    assert!(
        test_hub().is_empty(),
        "HA removal is local, never FORGET to a hub"
    );
    test_over();
}

#[test]
fn what_home_assistant_is_given_opens_only_the_lights() {
    let _turn = test_turn();
    test_over();
    test_light("ha:light.hall", "HA hall", "Hall", false);
    test_light("00158D0001A2B3C4:1", "Kronleuchter “groß”", "Säle", false);
    assert_eq!(for_home_assistant(), Err("Put a hub on Wi-Fi first".into()));
    let hub = |address: &str| KnownHub { name: "Hall".into(), address: address.into(), main: true };
    state().kept.hubs = [("10BDA3CBDECC".into(), hub("192.168.1.20")), ("10BDA3CECADC".into(), hub(""))].into();
    let code = for_home_assistant().unwrap();
    let digits = code.strip_prefix("LightUsher-1-").unwrap().as_bytes();
    let bytes: Vec<u8> = digits.chunks(2).map(|two| u8::from_str_radix(std::str::from_utf8(two).unwrap(), 16).unwrap()).collect();
    let said: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        said,
        serde_json::json!({
            "key": crate::panel::hmac_hex(key().unwrap().as_bytes(), b"home-assistant"),
            "hubs": { "10BDA3CBDECC": "192.168.1.20" },
            "lights": { "00158D0001A2B3C4:1": ["Kronleuchter “groß”", "Säle"] },
        })
    );
    assert!(!String::from_utf8(bytes).unwrap().contains(key().unwrap()));
    test_hub();
    assert!(for_home_assistant().unwrap_err().contains("Update the hubs"));
    test_over();
}
