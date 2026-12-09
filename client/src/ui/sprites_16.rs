//! Exact 16×16 4-tone outlined Staunton sprites for the HD `hd` piece style.
//!
//! Each sprite is a `[&str; 16]` where every row is exactly 16 chars:
//! `.` = transparent, `O` = dark outline, `H` = specular highlight,
//! `M` = midtone body, `S` = shadow/bevel.
//!
//! 4-tone palettes (unchanged from the half-block renderer):
//!   White (warm ivory): O = #1E1916, H = #FFFFFF, M = #F5E6C8, S = #C8A876
//!   Black (slate-indigo): O = #0B0C11, H = #7A82A0, M = #3D425A, S = #232638

pub const KING_16: [&str; 16] = [
    ".......OO.......",
    ".....OOHHOO.....",
    ".......OO.......",
    ".....OOHHOO.....",
    "....OHHMMSSO....",
    "....OHMMMSSO....",
    "...OOHHMMSSOO...",
    "....OOOMMOOO....",
    ".....OHMSSO.....",
    ".....OHMSSO.....",
    "....OHHMMSSO....",
    "...OHHHMMMSSO...",
    "..OOHHHMMMSSOO..",
    "..OHHHMMMMSSSO..",
    "..OSSSSSSSSSSO..",
    "..OOOOOOOOOOOO..",
];

pub const QUEEN_16: [&str; 16] = [
    ".......OO.......",
    "..OO..OHHO..OO..",
    "..OHO.OHMO.OHO..",
    "...OHHOHMOHHO...",
    "...OHHHMMSSSO...",
    "....OOHMMSSO....",
    "....OOOMMOOO....",
    ".....OHMSSO.....",
    ".....OHMSSO.....",
    ".....OHMSSO.....",
    "....OHHMMSSO....",
    "...OHHHMMMSSO...",
    "..OOHHHMMMSSOO..",
    "..OHHHMMMMSSSO..",
    "..OSSSSSSSSSSO..",
    "..OOOOOOOOOOOO..",
];

pub const ROOK_16: [&str; 16] = [
    "................",
    "................",
    "..OOO.OOOO.OOO..",
    "..OHO.OHMO.OHO..",
    "..OHHMMMMMMSSO..",
    "...OOHMMMMSSO...",
    "....OOHMMSSO....",
    "....OHHMMSSO....",
    "....OHHMMSSO....",
    "....OHHMMSSO....",
    "....OHHMMSSO....",
    "...OHHHMMMSSO...",
    "..OOHHHMMMSSOO..",
    "..OHHHMMMMSSSO..",
    "..OSSSSSSSSSSO..",
    "..OOOOOOOOOOOO..",
];

pub const BISHOP_16: [&str; 16] = [
    "................",
    ".......OO.......",
    "......OHHO......",
    ".....OHHMSO.....",
    "....OHHMOOSO....",
    "....OHMMOSSO....",
    "....OHMMMSSO....",
    ".....OOHSSO.....",
    "....OOOMMOOO....",
    ".....OHMSSO.....",
    "....OHHMMSSO....",
    "...OHHHMMMSSO...",
    "..OOHHHMMMSSOO..",
    "..OHHHMMMMSSSO..",
    "..OSSSSSSSSSSO..",
    "..OOOOOOOOOOOO..",
];

pub const KNIGHT_16: [&str; 16] = [
    "................",
    "......OOOO......",
    ".....OHHHSO.....",
    "....OHHHMMOO....",
    "...OHOMHHMSSO...",
    "..OHMMOHHMSSO...",
    "..OHMMOOHMSSO...",
    "..OOOO.OHMSSO...",
    "......OHHMSSO...",
    ".....OHHHMSSO...",
    "....OHHHMMSSO...",
    "...OHHHMMMSSO...",
    "..OOHHHMMMSSOO..",
    "..OHHHMMMMSSSO..",
    "..OSSSSSSSSSSO..",
    "..OOOOOOOOOOOO..",
];

pub const PAWN_16: [&str; 16] = [
    "................",
    "................",
    "................",
    "................",
    "......OOOO......",
    ".....OHHMSO.....",
    ".....OHMSSO.....",
    "......OOOO......",
    ".....OOMMOO.....",
    "......OHSO......",
    ".....OHMSSO.....",
    "....OHHMMSSO....",
    "...OOHHMMSSOO...",
    "...OHHHMMSSSO...",
    "...OSSSSSSSSO...",
    "...OOOOOOOOOO...",
];
