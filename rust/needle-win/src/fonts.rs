/// Embedded custom expressive fonts shared identically with macOS Music Lyrics.
#[allow(dead_code)]
pub struct EmbeddedFont {
    pub name: &'static str,
    pub family: &'static str,
    pub bytes: &'static [u8],
}

pub const EMBEDDED_FONTS: &[EmbeddedFont] = &[
    EmbeddedFont {
        name: "Amsterdam",
        family: "Amsterdam",
        bytes: include_bytes!("../../../macos/Resources/Fonts/Amsterdam-ZVGqm.ttf"),
    },
    EmbeddedFont {
        name: "BeautifulPeople",
        family: "Beautiful People Personal Use",
        bytes: include_bytes!("../../../macos/Resources/Fonts/BeautifulPeoplePersonalUse-dE0g.ttf"),
    },
    EmbeddedFont {
        name: "BeautyMountains",
        family: "Beauty Mountains Personal Use",
        bytes: include_bytes!("../../../macos/Resources/Fonts/BeautyMountainsPersonalUse-od7z.ttf"),
    },
    EmbeddedFont {
        name: "BiteChocolate",
        family: "Bite Chocolate",
        bytes: include_bytes!("../../../macos/Resources/Fonts/BiteChocolate-2RGl.ttf"),
    },
    EmbeddedFont {
        name: "BlackberryJam",
        family: "Blackberry Jam Personal Use",
        bytes: include_bytes!("../../../macos/Resources/Fonts/BlackberryJamPersonalUse-rXOB.ttf"),
    },
    EmbeddedFont {
        name: "BorderWall",
        family: "Border Wall",
        bytes: include_bytes!("../../../macos/Resources/Fonts/BorderWall-OG55o.otf"),
    },
    EmbeddedFont {
        name: "DontClickMe",
        family: "Dont Click Me",
        bytes: include_bytes!("../../../macos/Resources/Fonts/DontClickMeDemoRegular-2X28.ttf"),
    },
];
