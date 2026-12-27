//! The companion's art: a red panda in a 64 by 64 box, its feet on y = 60.

use super::{Part, Shade, fill, line, part, shade};
use Id::*;

const DEEP: u32 = 0xC4572A;
const CREAM: u32 = 0xFFF3E4;
const DARK: u32 = 0x5B3227;
const INK: u32 = 0x2B1613;
const RING: u32 = 0xFBC08A;
const WHITE: u32 = 0xFFFFFF;
const BLACK: u32 = 0x000000;
const PINK: u32 = 0xFF8F80;

const FUR_SHADE: Shade = Shade { from: (32.0, 9.0), to: (32.0, 44.0), colors: (0xF48E49, 0xDE6A32) };
const BODY_SHADE: Shade = Shade { from: (32.0, 42.0), to: (32.0, 61.0), colors: (0xE0703A, 0xB94F27) };
const LID_SHADE: Shade = Shade { from: (32.0, 44.0), to: (32.0, 60.0), colors: (0xEDF2FA, 0xB9C4D6) };
const CUP_SHADE: Shade = Shade { from: (32.0, 45.0), to: (32.0, 56.0), colors: (0xFFFFFF, 0xD5DEEC) };
const EAR_SHADE: Shade = Shade { from: (16.0, 5.0), to: (18.0, 18.0), colors: (0xFFF8EE, 0xF6D9BC) };

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Id {
    Shadow,
    ConfettiF,
    ConfettiE,
    ConfettiD,
    ConfettiC,
    ConfettiB,
    ConfettiA,
    Root,
    Tail,
    Body,
    Feet,
    Pillow,
    Head,
    EarL,
    EarR,
    Skull,
    Blush,
    Eyes,
    Glint,
    Happy,
    Asleep,
    Nose,
    Smile,
    Laugh,
    Laptop,
    Cup,
    SteamA,
    SteamB,
    ArmL,
    ArmR,
    Bubble,
    ZA,
    ZB,
}

/// Back to front; a parent comes before its children.
pub const PARTS: [Part; 33] = [
    part(Shadow, None, (32.0, 61.0), &[fill("M17 60.6a15 1.7 0 1 0 30 0a15 1.7 0 1 0 -30 0z", BLACK).alpha(0.28)]),
    part(ConfettiF, None, (32.0, 26.0), &[fill("M30.6 24.6L33.4 24.6L33.4 27.4L30.6 27.4Z", 0xFF8A5C)]).extra(),
    part(ConfettiE, None, (32.0, 26.0), &[fill("M32 24.2A1.8 1.8 0 1 0 32 27.8A1.8 1.8 0 1 0 32 24.2Z", 0xB69CFF)]).extra(),
    part(ConfettiD, None, (32.0, 26.0), &[fill("M30.6 24.6L33.4 24.6L33.4 27.4L30.6 27.4Z", 0x7CE0A3)]).extra(),
    part(ConfettiC, None, (32.0, 26.0), &[fill("M32 24.2A1.8 1.8 0 1 0 32 27.8A1.8 1.8 0 1 0 32 24.2Z", 0xFF6CAB)]).extra(),
    part(ConfettiB, None, (32.0, 26.0), &[fill("M30.6 24.6L33.4 24.6L33.4 27.4L30.6 27.4Z", 0x4CC2FF)]).extra(),
    part(ConfettiA, None, (32.0, 26.0), &[fill("M32 24.2A1.8 1.8 0 1 0 32 27.8A1.8 1.8 0 1 0 32 24.2Z", 0xFFD166)]).extra(),
    part(Root, None, (32.0, 60.0), &[]),
    part(
        Tail,
        Some(Root),
        (43.0, 55.0),
        &[
            line("M41 55C49 58 57 54 57.5 45C57.8 39.5 54.5 36.5 52 35.5", DEEP, 11.5),
            line("M41 55C49 58 57 54 57.5 45C57.8 39.5 54.5 36.5 52 35.5", RING, 11.5).dashed(3.6, 4.6),
            line("M53.6 36.4C52.8 35.8 52.4 35.6 52 35.5", DARK, 9.5),
        ],
    ),
    part(
        Body,
        Some(Root),
        (32.0, 60.0),
        &[
            shade("M20 52C20 45 25 42 32 42C39 42 44 45 44 52C44 58 40 60.5 32 60.5C24 60.5 20 58 20 52Z", BODY_SHADE),
            fill("M25.5 53.5C25.5 48.5 28 46 32 46C36 46 38.5 48.5 38.5 53.5C38.5 58 36 60 32 60C28 60 25.5 58 25.5 53.5Z", DARK)
                .alpha(0.9),
        ],
    ),
    part(
        Feet,
        Some(Root),
        (32.0, 60.0),
        &[
            fill("M20.4 58.9a4.6 2.6 0 1 0 9.2 0a4.6 2.6 0 1 0 -9.2 0z", DARK),
            fill("M34.4 58.9a4.6 2.6 0 1 0 9.2 0a4.6 2.6 0 1 0 -9.2 0z", DARK),
        ],
    ),
    part(
        Pillow,
        Some(Root),
        (32.0, 57.0),
        &[
            line("M54 50C57 56 50 57.2 42 57.2L18 57.2C12.5 57.2 9.5 55 10.5 51.5", DEEP, 11.0),
            line("M54 50C57 56 50 57.2 42 57.2L18 57.2C12.5 57.2 9.5 55 10.5 51.5", RING, 11.0).dashed(4.4, 5.4),
        ],
    )
    .extra(),
    part(Head, Some(Root), (32.0, 42.0), &[]),
    part(
        EarL,
        Some(Head),
        (17.0, 17.0),
        &[
            shade("M24.5 14.5C23 8 17.5 3.2 13.4 4.6C9.4 6 9.4 14 13 20.5Z", EAR_SHADE),
            fill("M20.6 14.2C19.8 10.4 16.6 7.6 14.5 8.3C12.2 9.2 12.4 14 14.6 18.6Z", DARK),
        ],
    ),
    part(
        EarR,
        Some(Head),
        (47.0, 17.0),
        &[
            shade("M39.5 14.5C41 8 46.5 3.2 50.6 4.6C54.6 6 54.6 14 51 20.5Z", EAR_SHADE),
            fill("M43.4 14.2C44.2 10.4 47.4 7.6 49.5 8.3C51.8 9.2 51.6 14 49.4 18.6Z", DARK),
        ],
    ),
    part(
        Skull,
        Some(Head),
        (32.0, 42.0),
        &[
            shade(
                "M10.5 28.5C10.5 16.5 19.5 10 32 10C44.5 10 53.5 16.5 53.5 28.5C53.5 38.5 45 44 32 44C19 44 10.5 38.5 10.5 28.5Z",
                FUR_SHADE,
            ),
            fill("M11.2 32C13.5 28.6 18 28.4 20.2 31.6C22.4 35 21.5 39.6 19.6 41.4C14.6 39.4 11.6 36.2 11.2 32Z", CREAM),
            fill("M52.8 32C50.5 28.6 46 28.4 43.8 31.6C41.6 35 42.5 39.6 44.4 41.4C49.4 39.4 52.4 36.2 52.8 32Z", CREAM),
            fill(
                "M18.6 21.4C19.6 18.6 23.6 17.8 25.8 19.8C26.6 20.6 26 21.8 24.8 21.7C22.8 21.4 21.4 21.9 20.2 22.9C19.2 23.6 18.2 22.6 18.6 21.4Z",
                CREAM,
            ),
            fill(
                "M45.4 21.4C44.4 18.6 40.4 17.8 38.2 19.8C37.4 20.6 38 21.8 39.2 21.7C41.2 21.4 42.6 21.9 43.8 22.9C44.8 23.6 45.8 22.6 45.4 21.4Z",
                CREAM,
            ),
            fill(
                "M32 30.2C36.4 30.2 39.6 32.8 39.6 36.6C39.6 40.6 36.2 43 32 43C27.8 43 24.4 40.6 24.4 36.6C24.4 32.8 27.6 30.2 32 30.2Z",
                CREAM,
            ),
            line("M24 13.2C26.5 12 29 11.5 32 11.5C35 11.5 37.5 12 40 13.2", WHITE, 1.3).alpha(0.22),
        ],
    ),
    part(
        Blush,
        Some(Head),
        (32.0, 34.0),
        &[
            fill("M14.7 34.6a2.7 1.7 0 1 0 5.4 0a2.7 1.7 0 1 0 -5.4 0z", PINK).alpha(0.75),
            fill("M43.9 34.6a2.7 1.7 0 1 0 5.4 0a2.7 1.7 0 1 0 -5.4 0z", PINK).alpha(0.75),
        ],
    ),
    part(
        Eyes,
        Some(Head),
        (32.0, 27.6),
        &[fill("M20.6 27.6a3 3.5 0 1 0 6 0a3 3.5 0 1 0 -6 0z", INK), fill("M37.4 27.6a3 3.5 0 1 0 6 0a3 3.5 0 1 0 -6 0z", INK)],
    ),
    part(
        Glint,
        Some(Head),
        (32.0, 27.6),
        &[
            fill("M23.55 26.1a1.15 1.25 0 1 0 2.3 0a1.15 1.25 0 1 0 -2.3 0z", WHITE),
            fill("M40.35 26.1a1.15 1.25 0 1 0 2.3 0a1.15 1.25 0 1 0 -2.3 0z", WHITE),
            fill("M22 29.2a0.6 0.6 0 1 0 1.2 0a0.6 0.6 0 1 0 -1.2 0z", WHITE).alpha(0.7),
            fill("M38.8 29.2a0.6 0.6 0 1 0 1.2 0a0.6 0.6 0 1 0 -1.2 0z", WHITE).alpha(0.7),
        ],
    ),
    part(
        Happy,
        Some(Head),
        (32.0, 27.6),
        &[line("M20.4 28.6C21.3 25.8 25.9 25.8 26.8 28.6", INK, 1.9), line("M37.2 28.6C38.1 25.8 42.7 25.8 43.6 28.6", INK, 1.9)],
    )
    .extra(),
    part(
        Asleep,
        Some(Head),
        (32.0, 28.0),
        &[line("M20.4 27.4C21.4 29.9 25.8 29.9 26.8 27.4", INK, 1.8), line("M37.2 27.4C38.2 29.9 42.6 29.9 43.6 27.4", INK, 1.8)],
    )
    .extra(),
    part(
        Nose,
        Some(Head),
        (32.0, 33.0),
        &[
            fill(
                "M29.4 32.4C29.4 31.2 30.6 30.8 32 30.8C33.4 30.8 34.6 31.2 34.6 32.4C34.6 33.9 33 35 32 35C31 35 29.4 33.9 29.4 32.4Z",
                INK,
            ),
            fill("M30.4 32a0.7 0.4 0 1 0 1.4 0a0.7 0.4 0 1 0 -1.4 0z", WHITE).alpha(0.5),
        ],
    ),
    part(Smile, Some(Head), (32.0, 37.0), &[line("M28.6 37C29.2 38.6 31.4 38.7 32 37C32.6 38.7 34.8 38.6 35.4 37", INK, 1.35)]),
    part(
        Laugh,
        Some(Head),
        (32.0, 37.0),
        &[
            fill("M28.4 36.6L35.6 36.6C35.6 39.8 34 41.4 32 41.4C30 41.4 28.4 39.8 28.4 36.6Z", 0x8E2F2C),
            fill("M30.1 40a1.9 1.1 0 1 0 3.8 0a1.9 1.1 0 1 0 -3.8 0z", PINK),
        ],
    )
    .extra(),
    part(
        Laptop,
        Some(Root),
        (32.0, 60.0),
        &[
            shade("M18.4 45.6C18.5 44.7 19.2 44 20.1 44L43.9 44C44.8 44 45.5 44.7 45.6 45.6L46.8 58.6L17.2 58.6Z", LID_SHADE),
            fill("M14.4 58.4L49.6 58.4C49.6 60 48.6 61 47 61L17 61C15.4 61 14.4 60 14.4 58.4Z", 0x8E9BB0),
            line("M30.6 49.2L28 55.2M33.4 49.2L36 55.2M29.4 53.2L34.6 53.2", 0x5B8DEF, 1.3),
            fill("M30.7 48.6a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0z", 0xFF7A50),
        ],
    )
    .extra(),
    part(
        Cup,
        Some(Root),
        (32.0, 52.0),
        &[
            line("M39.6 47.6C43.4 47 43.6 53 39 52.8", 0xC9D4E4, 1.7),
            shade("M25 45.6L39.4 45.6L38.6 53C38.3 55.2 37 56 35 56L29.4 56C27.4 56 26.1 55.2 25.8 53Z", CUP_SHADE),
            fill("M25.3 48.2L39.1 48.2L38.9 50.4L25.5 50.4Z", 0x7FB2FF).alpha(0.85),
        ],
    )
    .extra(),
    part(SteamA, Some(Root), (29.6, 43.0), &[line("M29.6 43.4C28 41.6 31.2 40.2 29.6 38", WHITE, 1.2).alpha(0.75)]).extra(),
    part(SteamB, Some(Root), (34.4, 43.0), &[line("M34.4 43.4C32.8 41.6 36 40.2 34.4 38", WHITE, 1.2).alpha(0.75)]).extra(),
    part(ArmL, Some(Root), (22.6, 47.0), &[line("M22.6 47.6C21.4 50.4 21.8 52.6 24 54.6", DARK, 5.8)]),
    part(ArmR, Some(Root), (41.4, 47.0), &[line("M41.4 47.6C42.6 50.4 42.2 52.6 40 54.6", DARK, 5.8)]),
    part(
        Bubble,
        Some(Root),
        (36.0, 37.0),
        &[
            fill("M36 34.4a3.6 3.6 0 1 0 7.2 0a3.6 3.6 0 1 0 -7.2 0z", 0xBFE3FF).alpha(0.5),
            fill("M37.5 33a0.9 0.9 0 1 0 1.8 0a0.9 0.9 0 1 0 -1.8 0z", WHITE).alpha(0.9),
        ],
    )
    .extra(),
    part(ZA, None, (50.0, 16.0), &[line("M47.6 13.4L52.4 13.4L47.6 18.6L52.4 18.6", WHITE, 1.5)]).extra(),
    part(ZB, None, (50.0, 16.0), &[line("M47.6 13.4L52.4 13.4L47.6 18.6L52.4 18.6", WHITE, 1.5)]).extra(),
];
