use crate::chess_board::*;

use FENErr::*;

#[derive(Debug)]
pub enum FENErr {
    InvalidBoard,
    SpaceExpected,
    EOFError,
    ActiveColorError,
    CastlingRightError,
    HalfMovesError,
    MoveCountError,
    EnPassantError,
}

impl ChessBoard {
    fn expect_space(it: &mut std::str::Chars) -> Result<(), FENErr> {
        if it.next().ok_or(EOFError)? == ' ' {
            return Ok(());
        }
        Err(SpaceExpected)
    }

    fn gen_active_color(it: &mut std::str::Chars) -> Result<PieceColor, FENErr> {
        let active_color = match it.next().ok_or(EOFError)? {
            'w' => White,
            'b' => Black,
            _ => return Err(ActiveColorError),
        };

        ChessBoard::expect_space(it)?;
        Ok(active_color)
    }

    fn gen_castling_rights(it: &mut std::str::Chars) -> Result<u8, FENErr> {
        let mut c = it.next().ok_or(EOFError)?;
        let mut castling_rights: u8 = 0;
        if c != '-' {
            while c != ' ' {
                castling_rights |= match c {
                    'K' => WHITE_KINGSIDE,
                    'Q' => WHITE_QUEENSIDE,
                    'k' => BLACK_KINGSIDE,
                    'q' => BLACK_QUEENSIDE,
                    _ => return Err(CastlingRightError),
                };
                c = it.next().ok_or(EOFError)?;
            }
        } else {
            ChessBoard::expect_space(it)?;
        }
        Ok(castling_rights)
    }

    fn gen_en_passant(it: &mut std::str::Chars) -> Result<Option<usize>, FENErr> {
        let c = it.next().ok_or(EOFError)?;
        if c == '-' {
            ChessBoard::expect_space(it)?;
            return Ok(None);
        }

        let san =
            SAN::new([c as u8, it.next().ok_or(EOFError)? as u8]).map_err(|_| EnPassantError)?;

        let en_passant = san.to_idx().map_err(|_| EnPassantError)?;

        ChessBoard::expect_space(it)?;
        Ok(Some(en_passant))
    }

    fn gen_half_moves(it: &mut std::str::Chars) -> Result<u16, FENErr> {
        let mut half_moves: u16 = 0;
        let mut c = it.next().ok_or(EOFError)?;
        if !c.is_ascii_digit() {
            return Err(HalfMovesError);
        }
        loop {
            half_moves *= 10;
            half_moves += (c as u8 - '0' as u8) as u16;
            c = it.next().ok_or(EOFError)?;
            if c == ' ' {
                break;
            }
            if !c.is_ascii_digit() {
                return Err(HalfMovesError);
            }
        }

        Ok(half_moves)
    }

    fn gen_move_count(it: &mut std::str::Chars) -> Result<u16, FENErr> {
        let mut move_count: u16 = 0;
        let c = it.next().ok_or(EOFError)?;
        if !c.is_ascii_digit() {
            return Err(MoveCountError);
        }

        loop {
            move_count *= 10;
            move_count += (c as u8 - '0' as u8) as u16;
            let Some(c) = it.next() else {
                if move_count == 0 {
                    return Err(MoveCountError);
                }
                return Ok(move_count);
            };

            if !c.is_ascii_digit() {
                return Err(MoveCountError);
            }
        }
    }

    fn check_castling_rights(
        castling_rights: u8,
        tiles: [ChessPiece; BOARD_W * BOARD_H],
    ) -> Result<(), FENErr> {
        let white_king_pos = BOARD_W * BOARD_H - BOARD_W / 2;
        let black_king_pos = BOARD_W / 2;
        let white_kingside_rook = BOARD_W * BOARD_H - 1;
        let white_queenside_rook = BOARD_W * BOARD_H - BOARD_W;
        let black_kingside_rook = BOARD_W - 1;
        let black_queenside_rook = 0;

        if castling_rights & WHITE_KINGSIDE > 0
            && (tiles[white_king_pos] != WhiteKing || tiles[white_kingside_rook] != WhiteRook)
        {
            eprintln!("invalid white kingside");
            return Err(CastlingRightError);
        }
        if castling_rights & WHITE_QUEENSIDE > 0
            && (tiles[white_king_pos] != WhiteKing || tiles[white_queenside_rook] != WhiteRook)
        {
            eprintln!("invalid white queenside");
            return Err(CastlingRightError);
        }

        if castling_rights & BLACK_KINGSIDE > 0
            && (tiles[black_king_pos] != BlackKing || tiles[black_kingside_rook] != BlackRook)
        {
            eprintln!("invalid black kingside");
            return Err(CastlingRightError);
        }
        if castling_rights & BLACK_QUEENSIDE > 0
            && (tiles[black_king_pos] != BlackKing || tiles[black_queenside_rook] != BlackRook)
        {
            eprintln!("invalid white queenside");
            return Err(CastlingRightError);
        }

        Ok(())
    }

    fn check_en_passant(
        en_passant: Option<usize>,
        active_color: PieceColor,
        tiles: [ChessPiece; BOARD_W * BOARD_H],
    ) -> Result<(), FENErr> {
        if let Some(p) = en_passant {
            match active_color {
                White => {
                    if tiles[p] != BlackPawn {
                        eprintln!("white's move, not black's pawn");
                        return Err(EnPassantError);
                    }
                }
                Black => {
                    if tiles[p] != WhitePawn {
                        eprintln!("black's move, not white's pawn");
                        return Err(EnPassantError);
                    }
                }
            }
        }

        Ok(())
    }

    pub fn from_fen(fen: &str) -> Result<ChessBoard, FENErr> {
        let mut it = fen.chars();
        let mut rank = 0;
        let mut file = 0;
        let mut tiles: [ChessPiece; BOARD_W * BOARD_H] = [Empty; BOARD_W * BOARD_H];

        for c in it.by_ref() {
            match c {
                '/' => {
                    if file != 8 {
                        eprintln!("not enough pieces on rank {rank}");
                        return Err(InvalidBoard);
                    }
                    rank += 1;
                    file = 0;
                    if rank >= BOARD_H {
                        eprintln!("too many ranks");
                        return Err(InvalidBoard);
                    }
                }
                ' ' => {
                    if rank == 7 && file == 8 {
                        break;
                    } else {
                        eprintln!("invalid board size");
                        return Err(InvalidBoard);
                    }
                }
                p => {
                    if file > 7 {
                        eprintln!("too many pieces on rank {rank}");
                        return Err(InvalidBoard);
                    }
                    let idx = rank * BOARD_W + file;
                    if p.is_ascii_digit() {
                        let num = (p as u8 - '0' as u8) as usize;
                        for j in 0..num {
                            if idx + j >= BOARD_W * BOARD_H {
                                eprintln!("too many empty tiles on rank {rank}");
                                return Err(InvalidBoard);
                            }
                            tiles[idx + j] = Empty;
                        }
                        file += num;
                        if file > BOARD_W {
                            eprintln!("too many pieces on rank {rank}");
                            return Err(InvalidBoard);
                        }
                    } else {
                        tiles[idx] = ChessPiece::from_char(p).map_err(|_| {
                            eprintln!("invalid piece");
                            InvalidBoard
                        })?;
                        file += 1;
                    }
                }
            }
        }

        let active_color = ChessBoard::gen_active_color(&mut it)?;
        let castling_rights = ChessBoard::gen_castling_rights(&mut it)?;
        let en_passant = ChessBoard::gen_en_passant(&mut it)?;
        let half_moves = ChessBoard::gen_half_moves(&mut it)?;
        let move_count = ChessBoard::gen_move_count(&mut it)?;

        ChessBoard::check_castling_rights(castling_rights, tiles)?;
        ChessBoard::check_en_passant(en_passant, active_color, tiles)?;

        Ok(ChessBoard {
            tiles,
            castling_rights,
            move_count,
            half_moves,
            active_color,
            en_passant,
        })
    }
}
