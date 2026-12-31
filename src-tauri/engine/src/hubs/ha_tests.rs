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
