//! Built-in opening dictionary (~40 classic openings) with ECO codes and
//! strategic ideas. Moves are stored in SAN from the starting position so they
//! can be matched directly against the game's SAN move history.
//!
//! Pure data: no IO, no network.

/// A single opening entry.
pub struct Opening {
    /// ECO code (e.g. `B20`).
    pub eco: &'static str,
    /// Human name (e.g. `Sicilian Defense`).
    pub name: &'static str,
    /// First N moves in SAN from the starting position.
    pub moves: &'static [&'static str],
    /// One-line strategic idea.
    pub idea: &'static str,
}

/// All known openings, ordered by preference (longer/more specific first so
/// the most specific match wins).
pub const OPENINGS: &[Opening] = &[
    Opening {
        eco: "C60",
        name: "Ruy Lopez",
        moves: &["e4", "e5", "Nf3", "Nc6", "Bb5"],
        idea: "The Spanish Opening; pressures the e5 pawn and prepares long-term manoeuvring.",
    },
    Opening {
        eco: "C50",
        name: "Italian Game",
        moves: &["e4", "e5", "Nf3", "Nc6", "Bc4"],
        idea: "Rapid development and early pressure on f7.",
    },
    Opening {
        eco: "C55",
        name: "Two Knights Defense",
        moves: &["e4", "e5", "Nf3", "Nc6", "Bc4", "Nf6"],
        idea: "Black kicks the bishop with ...Nf6, inviting sharp play.",
    },
    Opening {
        eco: "C42",
        name: "Petroff Defense",
        moves: &["e4", "e5", "Nf3", "Nf6"],
        idea: "Symmetrical counter-attack on e4; solid and drawish.",
    },
    Opening {
        eco: "B20",
        name: "Sicilian Defense",
        moves: &["e4", "c5"],
        idea: "Black fights for the centre from the flank, creating unbalanced play.",
    },
    Opening {
        eco: "B22",
        name: "Sicilian, Alapin",
        moves: &["e4", "c5", "c3"],
        idea: "White supports d4 with c3, avoiding the main Open Sicilian.",
    },
    Opening {
        eco: "B30",
        name: "Sicilian, Accelerated Dragon",
        moves: &["e4", "c5", "Nf3", "Nc6", "d4", "cxd4", "Nxd4", "g6"],
        idea: "Fianchettoed king's bishop without playing ...d6 first.",
    },
    Opening {
        eco: "C00",
        name: "French Defense",
        moves: &["e4", "e6"],
        idea: "Solid pawn structure; Black concedes space for counterplay.",
    },
    Opening {
        eco: "B10",
        name: "Caro-Kann Defense",
        moves: &["e4", "c6"],
        idea: "Solid and classical; supports ...d5 without weakening d6.",
    },
    Opening {
        eco: "B01",
        name: "Scandinavian Defense",
        moves: &["e4", "d5"],
        idea: "Immediate central strike; early queen exposure in exchange for tempo.",
    },
    Opening {
        eco: "D05",
        name: "Queen's Gambit",
        moves: &["d4", "d5", "c4"],
        idea: "White offers a pawn to gain central space and the initiative.",
    },
    Opening {
        eco: "D06",
        name: "Queen's Gambit Accepted",
        moves: &["d4", "d5", "c4", "dxc4"],
        idea: "Black accepts the pawn and seeks active piece play.",
    },
    Opening {
        eco: "D10",
        name: "Slav Defense",
        moves: &["d4", "d5", "c4", "c6"],
        idea: "Solid defence of d5; keeps the light-squared bishop free.",
    },
    Opening {
        eco: "D45",
        name: "Semi-Slav Defense",
        moves: &["d4", "d5", "c4", "c6", "Nf3", "Nf6", "Nc3", "e6"],
        idea: "Combines Slav solidness with ...e6 for counterplay.",
    },
    Opening {
        eco: "A06",
        name: "London System",
        moves: &["d4", "Nf6", "Bf4"],
        idea: "A reliable, system-based setup with a early bishop development.",
    },
    Opening {
        eco: "A46",
        name: "King's Indian Defense",
        moves: &["d4", "Nf6", "c4", "g6"],
        idea: "Black fianchettoes and allows White space, then strikes back.",
    },
    Opening {
        eco: "A47",
        name: "King's Indian, Fianchetto Variation",
        moves: &["d4", "Nf6", "c4", "g6", "g3"],
        idea: "White mirrors Black's kingside fianchetto.",
    },
    Opening {
        eco: "A55",
        name: "Nimzo-Indian Defense",
        moves: &["d4", "Nf6", "c4", "e6", "Nc3", "Bb4"],
        idea: "Black pins the knight and undermines White's centre.",
    },
    Opening {
        eco: "A60",
        name: "Benoni Defense",
        moves: &["d4", "Nf6", "c4", "c5"],
        idea: "Black gambits a pawn for queenside counterplay.",
    },
    Opening {
        eco: "E60",
        name: "King's Indian, Main Line",
        moves: &["d4", "Nf6", "c4", "g6", "Nc3", "Bg7", "e4", "d6"],
        idea: "Sharp classical battle with opposite-side castling.",
    },
    Opening {
        eco: "A10",
        name: "English Opening",
        moves: &["c4"],
        idea: "Flank opening aiming for a reversible, flexible setup.",
    },
    Opening {
        eco: "A11",
        name: "English, Symmetrical",
        moves: &["c4", "c5"],
        idea: "Both sides mirror each other's wing pawn.",
    },
    Opening {
        eco: "A20",
        name: "Reti Opening",
        moves: &["Nf3"],
        idea: "Hypermodern; contests the centre from a distance.",
    },
    Opening {
        eco: "A04",
        name: "Reti, King's Indian Attack",
        moves: &["Nf3", "g3", "Bg2"],
        idea: "White fianchettoes and prepares a kingside assault.",
    },
    Opening {
        eco: "B00",
        name: "Owen Defense",
        moves: &["e4", "b6"],
        idea: "Hypermodern fianchetto on the queenside bishop.",
    },
    Opening {
        eco: "B06",
        name: "Modern Defense",
        moves: &["e4", "g6"],
        idea: "Black allows White centre, then attacks it later.",
    },
    Opening {
        eco: "B02",
        name: "Alekhine Defense",
        moves: &["e4", "Nf6"],
        idea: "Invites White to overextend in the centre.",
    },
    Opening {
        eco: "C40",
        name: "King's Knight Opening",
        moves: &["e4", "e5", "Nf3"],
        idea: "Classical development, attacking e5.",
    },
    Opening {
        eco: "C44",
        name: "King's Gambit",
        moves: &["e4", "e5", "f4"],
        idea: "Gambit pawn for rapid attacking chances.",
    },
    Opening {
        eco: "C41",
        name: "Philidor Defense",
        moves: &["e4", "e5", "Nf3", "d6"],
        idea: "Solid but passive; defends e5 with ...d6.",
    },
    Opening {
        eco: "C45",
        name: "Scott Game",
        moves: &["e4", "e5", "Nf3", "Nf6", "Nxe5"],
        idea: "White offers a pawn for rapid development.",
    },
    Opening {
        eco: "C43",
        name: "Vienna Game",
        moves: &["e4", "e5", "Nc3"],
        idea: "Keeping options open; often transposes to other king's pawn games.",
    },
    Opening {
        eco: "D20",
        name: "Queen's Pawn Game",
        moves: &["d4", "d5"],
        idea: "Closed, strategic struggle for the centre.",
    },
    Opening {
        eco: "D30",
        name: "Queen's Gambit Declined",
        moves: &["d4", "d5", "c4", "e6"],
        idea: "Black declines the gambit and keeps a solid pawn centre.",
    },
    Opening {
        eco: "D37",
        name: "QGD, Exchange Variation",
        moves: &["d4", "d5", "c4", "e6", "Nc3", "Nf6", "cxd5"],
        idea: "Simplifies the centre into an exchange structure.",
    },
    Opening {
        eco: "A90",
        name: "Ruy Lopez, Berlin Defense",
        moves: &["e4", "e5", "Nf3", "Nc6", "Bb5", "Nf6"],
        idea: "The Berlin Wall; solid, drawish, and World-Championship proven.",
    },
    Opening {
        eco: "C53",
        name: "Italian, Giuoco Piano",
        moves: &["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5"],
        idea: "The Quiet Game; both bishops fianchetto-adjacent.",
    },
    Opening {
        eco: "C54",
        name: "Italian, Evans Gambit",
        moves: &["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5", "b4"],
        idea: "Gambits a pawn to open lines and accelerate development.",
    },
    Opening {
        eco: "B23",
        name: "Sicilian, Closed",
        moves: &["e4", "c5", "Nc3"],
        idea: "Avoids cxd4 structures; slow manoeuvring battle.",
    },
    Opening {
        eco: "B32",
        name: "Sicilian, Yugoslav Attack",
        moves: &[
            "e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "a6", "Bg5", "e6", "f4",
        ],
        idea: "The sharpest anti-Dragon setup; opposite-side castling fireworks.",
    },
    Opening {
        eco: "B90",
        name: "Sicilian, Najdorf",
        moves: &[
            "e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "a6",
        ],
        idea: "The most ambitious Sicilian; ...e5 break plans.",
    },
    Opening {
        eco: "C70",
        name: "Ruy Lopez, Main Line",
        moves: &["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"],
        idea: "The main Spanish; ...a6 prepares ...Ba7 or ...b5.",
    },
    Opening {
        eco: "C74",
        name: "Ruy Lopez, Morphy Defense",
        moves: &["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6"],
        idea: "The classic Morphy branch of the Spanish.",
    },
    Opening {
        eco: "D90",
        name: "Grunfeld Defense",
        moves: &["d4", "Nf6", "c4", "g6", "Nc3", "d5"],
        idea: "Hypermodern centre attack; ...d5 challenges White's pawn.",
    },
    Opening {
        eco: "C78",
        name: "Spanish, Open Variation",
        moves: &[
            "e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "O-O", "Nxe4",
        ],
        idea: "Black gambits a pawn for active piece play.",
    },
];

/// Detect the opening played so far from a list of SAN moves. Returns the
/// longest-matching opening (most specific), or `None` if no known opening
/// matches the move prefix.
pub fn detect_opening(move_history: &[String]) -> Option<&'static Opening> {
    let mut best: Option<&'static Opening> = None;
    for opening in OPENINGS {
        if opening.moves.len() > move_history.len() {
            continue;
        }
        if opening
            .moves
            .iter()
            .zip(move_history.iter())
            .all(|(expected, actual)| *expected == actual.as_str())
        {
            // Prefer the longest (most specific) match.
            if best.is_none_or(|b| opening.moves.len() > b.moves.len()) {
                best = Some(opening);
            }
        }
    }
    best
}
