// Copyright (C) 2026 Open Source Robotics Foundation
// SPDX-License-Identifier: Apache-2.0
use sdformat::*;

fn load(contact: &str) -> Result<Surface, Diagnostic> {
    let xml =
        format!("<collision name='c'><surface><contact>{contact}</contact></surface></collision>");
    load_collision_str(&xml, "surface.sdf").map(|collision| collision.surface)
}

#[test]
fn empty_contact_engine_groups_load_as_absent_ones() {
    for mask in ["", "<collide_bitmask>0</collide_bitmask>"] {
        let absent = load(mask).unwrap();
        for groups in [
            "<ode/>",
            "<bullet/>",
            "<ode></ode><bullet> </bullet>",
            "<ode><!-- defaults --></ode>",
        ] {
            let surface = load(&format!("{groups}{mask}")).unwrap();
            let contact = &surface.contact;
            assert_eq!(contact.collide_bitmask, absent.contact.collide_bitmask);
            assert_eq!(contact.category_bitmask, None);
            assert_eq!(surface.to_xml().unwrap(), absent.to_xml().unwrap());
        }
    }
}

#[test]
fn contact_engine_groups_that_set_something_are_refused() {
    for (groups, message) in [
        ("<ode><kp>1e5</kp></ode>", "unsupported element kp"),
        ("<ode><max_vel/></ode>", "unsupported element max_vel"),
        ("<bullet><kd>1</kd></bullet>", "unsupported element kd"),
        ("<ode kp='1'/>", "unsupported ode attribute kp"),
        ("<ode/><ode/>", "duplicate ode element"),
        ("<torsional/>", "unsupported element torsional"),
    ] {
        assert_eq!(load(groups).unwrap_err().message, message, "{groups}");
    }
}
