//! Turns a picked colour into LED levels, and LED levels back into a colour for the screen.

use crate::profile::Role;

pub type Rgb = [f32; 3];

/// Parses `#rrggbb` into 0-255 values.
pub fn parse(text: &str) -> Option<Rgb> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(f32::from);
    Some([part(0)?, part(2)?, part(4)?])
}

pub fn format(rgb: Rgb) -> String {
    let [r, g, b] = rgb.map(|v| v.round().clamp(0.0, 255.0) as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Level for each colour channel. White and amber LEDs take over the part of the colour they can
/// make, because they do it better than a mix. Channels not listed keep their value.
pub fn mix(rgb: Rgb, roles: &[Role]) -> Vec<(Role, f32)> {
    let mut out = Vec::new();
    mix_into(rgb, roles, |role, value| out.push((role, value)));
    out
}

/// Allocation-free version for per-frame effects.
pub(crate) fn mix_into(rgb: Rgb, roles: &[Role], mut put: impl FnMut(Role, f32)) {
    let has = |role| roles.contains(&role);
    let [mut r, mut g, mut b] = rgb;
    let brightest = r.max(g).max(b);

    let mut white = 0.0;
    if has(Role::White) || has(Role::WarmWhite) || has(Role::ColdWhite) {
        white = r.min(g).min(b);
        (r, g, b) = (r - white, g - white, b - white);
    }
    let mut amber = 0.0;
    if has(Role::Amber) {
        amber = r.min(g * 2.0);
        (r, g) = (r - amber, g - amber / 2.0);
    }
    // Splitting the colour over more LEDs lowers each one. Bring them back up together.
    let now = [r, g, b, white, amber].into_iter().fold(0.0, f32::max);
    let gain = if now > 0.0 { brightest / now } else { 0.0 };
    for (role, value) in [
        (Role::Red, r),
        (Role::Green, g),
        (Role::Blue, b),
        (Role::White, white),
        (Role::WarmWhite, white),
        (Role::ColdWhite, white),
        (Role::Amber, amber),
        (Role::Lime, 0.0),
    ] {
        if has(role) {
            put(role, (value * gain).round());
        }
    }
    for (role, value) in [(Role::Cyan, rgb[0]), (Role::Magenta, rgb[1]), (Role::Yellow, rgb[2])] {
        if has(role) {
            put(role, 255.0 - value);
        }
    }
}

/// The colour a set of LED levels makes, as `(colour at full brightness, brightness 0-1)`.
pub fn appearance(levels: impl Iterator<Item = (Role, f32)>) -> (Rgb, f32) {
    let mut sum = [0.0f32; 3];
    let mut filter = [255.0f32; 3];
    let (mut emitters, mut filters) = (false, false);
    for (role, level) in levels {
        let tint = match role {
            Role::Red => [255.0, 0.0, 0.0],
            Role::Green => [0.0, 255.0, 0.0],
            Role::Blue => [0.0, 0.0, 255.0],
            Role::White => [255.0, 244.0, 229.0],
            Role::WarmWhite => [255.0, 197.0, 120.0],
            Role::ColdWhite => [215.0, 232.0, 255.0],
            Role::Amber => [255.0, 126.0, 0.0],
            Role::Lime => [180.0, 255.0, 60.0],
            Role::Uv => [100.0, 0.0, 255.0],
            Role::Cyan | Role::Magenta | Role::Yellow => {
                filters = true;
                filter[role as usize - Role::Cyan as usize] -= level;
                continue;
            }
            _ => continue,
        };
        emitters = true;
        for i in 0..3 {
            sum[i] += tint[i] * level / 255.0;
        }
    }
    if emitters {
        let peak = sum.into_iter().fold(0.0, f32::max);
        if peak < 0.5 {
            return ([255.0; 3], 0.0);
        }
        (sum.map(|v| v * 255.0 / peak), (peak / 255.0).min(1.0))
    } else if filters {
        (filter, 1.0)
    } else {
        // A plain lamp.
        ([255.0, 214.0, 160.0], 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Role::*;

    fn level(rgb: &str, roles: &[Role], wanted: Role) -> f32 {
        let levels = mix(parse(rgb).unwrap(), roles);
        levels.iter().find(|l| l.0 == wanted).unwrap().1
    }

    #[test]
    fn white_comes_from_the_white_led() {
        let rgbw = [Red, Green, Blue, White];
        assert_eq!(level("#ffffff", &rgbw, White), 255.0);
        assert_eq!(level("#ffffff", &rgbw, Red), 0.0);
        assert_eq!(level("#ff0000", &rgbw, Red), 255.0);
        assert_eq!(level("#ffffff", &[Red, Green, Blue], Red), 255.0);
        assert_eq!(level("#000000", &rgbw, White), 0.0);
        assert_eq!(level("#ff0000", &[Cyan, Magenta, Yellow], Magenta), 255.0);
    }

    #[test]
    fn mixing_and_looking_agree() {
        for roles in [&[Red, Green, Blue][..], &[Red, Green, Blue, Amber], &[Cyan, Magenta, Yellow]] {
            for wanted in ["#ff0000", "#00ff00", "#8000ff", "#ff8040", "#ffff00"] {
                let (seen, _) = appearance(mix(parse(wanted).unwrap(), roles).into_iter());
                let target = parse(wanted).unwrap();
                for i in 0..3 {
                    assert!((seen[i] - target[i]).abs() < 8.0, "{wanted} on {roles:?} gave {}", format(seen));
                }
            }
        }
    }
}

/// The colours a scene puts on stage, most used first, each with its share of the light (the shares add up to 1),
/// for the strip on its button. Only a picture: near colours count as one, and lights it leaves dark are left out.
pub fn scene_colors(show: &crate::show::Show, scene: &crate::show::Scene) -> Vec<(String, f32)> {
    const LAMP: Rgb = [255.0, 214.0, 160.0];
    let colour = |role: Role| {
        matches!(
            role,
            Role::Red | Role::Green | Role::Blue | Role::White | Role::WarmWhite | Role::ColdWhite | Role::Amber
                | Role::Lime | Role::Uv | Role::Cyan | Role::Magenta | Role::Yellow
        )
    };
    let mut groups: Vec<([u8; 3], Rgb, f32)> = Vec::new();
    for (fixture, values) in show.look_of(scene) {
        let Some(profile) = show.fixtures.iter().find(|f| f.id == fixture).and_then(|f| show.profile(&f.profile)) else {
            continue;
        };
        let mut dimmer = values.get(crate::profile::VIRTUAL_DIMMER).map(|v| f32::from(*v) / 255.0);
        let mut levels = Vec::new();
        for channel in profile.channels.iter().filter(|c| c.fine_of.is_none()) {
            let Some(&value) = values.get(&channel.name) else { continue };
            let level = match channel.role {
                Role::Dimmer => f32::from(value) / 255.0,
                Role::Switch => f32::from(u8::from(value > 127)),
                role if colour(role) => {
                    levels.push((role, f32::from(value)));
                    continue;
                }
                _ => continue,
            };
            dimmer = Some(dimmer.unwrap_or(0.0).max(level));
        }
        let (rgb, light) = if !levels.is_empty() {
            appearance(levels.into_iter())
        } else if dimmer.is_some() {
            // A plain lamp, or a colour light whose colour this scene leaves alone.
            (if profile.channels.iter().any(|c| colour(c.role)) { [235.0; 3] } else { LAMP }, 1.0)
        } else {
            continue;
        };
        let level = light * dimmer.unwrap_or(1.0);
        if level < 0.04 {
            continue;
        }
        let key = rgb.map(|v| (v.clamp(0.0, 255.0) as u8) >> 5);
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(group) => group.2 += level,
            None => groups.push((key, rgb, level)),
        }
    }
    groups.sort_by(|a, b| b.2.total_cmp(&a.2));
    groups.truncate(6);
    let total: f32 = groups.iter().map(|g| g.2).sum();
    groups.into_iter().map(|(_, rgb, weight)| (format(rgb), weight / total)).collect()
}

#[cfg(test)]
mod scene_color_tests {
    use super::*;
    use crate::show::{Fixture, Scene, Show};

    #[test]
    fn a_scene_shows_the_colours_it_sets_and_leaves_dark_lights_out() {
        let fixture = |id: &str| Fixture { id: id.into(), profile: "generic-rgbw".into(), ..Default::default() };
        let mut show = Show { fixtures: vec![fixture("a"), fixture("b"), fixture("c")], ..Default::default() };
        let rgbw = show.profile("generic-rgbw").unwrap();
        let name = |role: Role| rgbw.channels.iter().find(|c| c.role == role).unwrap().name.clone();
        let mut look = crate::show::Look::new();
        look.insert("a".into(), [(name(Role::Red), 255), (crate::profile::VIRTUAL_DIMMER.to_string(), 255)].into());
        look.insert("b".into(), [(name(Role::Red), 255), (crate::profile::VIRTUAL_DIMMER.to_string(), 255)].into());
        look.insert("c".into(), [(name(Role::Blue), 255), (crate::profile::VIRTUAL_DIMMER.to_string(), 0)].into());
        let scene = Scene { id: "s".into(), look, ..Default::default() };
        show.scenes.push(scene.clone());
        assert_eq!(scene_colors(&show, &scene), vec![("#ff0000".to_string(), 1.0)]);
    }
}
