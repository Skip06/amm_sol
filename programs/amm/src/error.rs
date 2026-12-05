use anchor_lang::prelude::*;

#[error_code]
pub enum ErrorCode {
    #[msg("Custom error message")]
    CustomError,
    #[msg("value overflowed")]
    Overflow,
    #[msg("Slippage limit exceeded")]
    SlippageExceeded,
    #[msg("transaction with 0 amount")]
    ZeroAmount,
    #[msg("LP token supply must be greater than zero")]
    InvalidLpSupply,
    #[msg("Pool reserves must both be greater than zero")]
    InsufficientLiquidity,
    #[msg("Swap output rounds down to zero")]
    ZeroSwapOutput,
    #[msg("Pool mints must be distinct")]
    IdenticalPoolMints,
    #[msg("Pool mints must be ordered by ascending public key bytes")]
    NonCanonicalMintOrder,
    #[msg("A pool already exists for this pair in the legacy mint order")]
    LegacyPoolExists,
}
