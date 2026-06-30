use anchor_lang::prelude::*;

#[error_code]
pub enum ErrorCode {
    #[msg("Custom error message")]
    CustomError,
    #[msg("Token A mint must be less than Token B mint")]
    InvalidTokenOrder,
    #[msg("Slippage limit exceeded")]
    SlippageExceeded,
}
