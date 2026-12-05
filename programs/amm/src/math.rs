use crate::error::ErrorCode;

pub struct LiquidityDeposit {
    pub amount_a: u64,
    pub amount_b: u64,
    pub lp_to_mint: u64,
}

pub fn quote_liquidity_deposit(
    max_a: u64,
    max_b: u64,
    reserve_a: u64,
    reserve_b: u64,
    lp_supply: u64,
) -> Result<LiquidityDeposit, ErrorCode> {
    if max_a == 0 || max_b == 0 {
        return Err(ErrorCode::ZeroAmount);
    }

    if lp_supply == 0 {
        // Include any tokens already in the vaults in the initial LP supply.
        let total_a = reserve_a.checked_add(max_a).ok_or(ErrorCode::Overflow)?;
        let total_b = reserve_b.checked_add(max_b).ok_or(ErrorCode::Overflow)?;
        let product = u128::from(total_a) * u128::from(total_b);
        return Ok(LiquidityDeposit {
            amount_a: max_a,
            amount_b: max_b,
            lp_to_mint: u64::try_from(product.isqrt()).map_err(|_| ErrorCode::Overflow)?,
        });
    }

    if reserve_a == 0 || reserve_b == 0 {
        return Err(ErrorCode::InsufficientLiquidity);
    }

    let supply = u128::from(lp_supply);
    let share_a = u128::from(max_a) * supply / u128::from(reserve_a);
    let share_b = u128::from(max_b) * supply / u128::from(reserve_b);
    let shares = share_a.min(share_b);
    if shares == 0 {
        return Err(ErrorCode::ZeroAmount);
    }
    let lp_to_mint = u64::try_from(shares).map_err(|_| ErrorCode::Overflow)?;

    // Round required tokens up so each new LP unit is fully backed.
    // The limiting share calculation bounds both rounded amounts by the user's maxima.
    let amount_a = (shares * u128::from(reserve_a)).div_ceil(supply);
    let amount_b = (shares * u128::from(reserve_b)).div_ceil(supply);
    Ok(LiquidityDeposit {
        amount_a: u64::try_from(amount_a).map_err(|_| ErrorCode::Overflow)?,
        amount_b: u64::try_from(amount_b).map_err(|_| ErrorCode::Overflow)?,
        lp_to_mint,
    })
}

pub fn calculate_swap_amount_out(
    amount_in: u64,
    reserve_in: u64,
    reserve_out: u64,
) -> Result<u64, ErrorCode> {
    if amount_in == 0 {
        return Err(ErrorCode::ZeroAmount);
    }
    if reserve_in == 0 || reserve_out == 0 {
        return Err(ErrorCode::InsufficientLiquidity);
    }

    // Keep the 0.3% fee as a fraction until after calculating the output.
    let fee_adjusted_input = u128::from(amount_in) * 997;
    let denominator = u128::from(reserve_in)
        .checked_mul(1000)
        .and_then(|value| value.checked_add(fee_adjusted_input))
        .ok_or(ErrorCode::Overflow)?;
    let amount_out = mul_div_floor(reserve_out, fee_adjusted_input, denominator)?;
    if amount_out == 0 {
        return Err(ErrorCode::ZeroSwapOutput);
    }

    Ok(amount_out)
}

// Calculates floor(a * b / denominator) without overflowing a u128 product.
// Callers provide b < denominator, so each remainder step stays below 3 * denominator.
fn mul_div_floor(a: u64, b: u128, denominator: u128) -> Result<u64, ErrorCode> {
    let mut quotient = 0u128;
    let mut remainder = 0u128;

    for bit in (0..u64::BITS).rev() {
        let mut partial = remainder * 2;
        if (a >> bit) & 1 == 1 {
            partial += b;
        }

        quotient = quotient * 2 + partial / denominator;
        remainder = partial % denominator;
    }

    u64::try_from(quotient).map_err(|_| ErrorCode::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_liquidity() {
        for (amount_a, amount_b, expected_lp) in [
            (10, 10, 10),
            (10, 11, 10),
            (10_000_000_000, 10_000_000_000, 10_000_000_000),
            (u64::MAX, u64::MAX, u64::MAX),
        ] {
            let result = quote_liquidity_deposit(amount_a, amount_b, 0, 0, 0);
            assert_eq!(result.unwrap().lp_to_mint, expected_lp);
        }
    }

    #[test]
    fn test_initial_liquidity_with_existing_reserves() {
        assert_eq!(
            quote_liquidity_deposit(10, 10, 6, 15, 0)
                .unwrap()
                .lp_to_mint,
            20
        );
        assert!(matches!(
            quote_liquidity_deposit(10, 0, 6, 15, 0),
            Err(ErrorCode::ZeroAmount)
        ));
        assert!(matches!(
            quote_liquidity_deposit(10, 10, u64::MAX, 15, 0),
            Err(ErrorCode::Overflow)
        ));
    }

    #[test]
    fn test_proportional_deposit_caps_transfers_and_rounds_up() {
        let quote = quote_liquidity_deposit(100, 500, 1_000, 1_000, 1_000).unwrap();
        assert_eq!(
            (quote.amount_a, quote.amount_b, quote.lp_to_mint),
            (100, 100, 100)
        );

        let quote = quote_liquidity_deposit(2, 5, 3, 7, 2).unwrap();
        assert_eq!(
            (quote.amount_a, quote.amount_b, quote.lp_to_mint),
            (2, 4, 1)
        );
        assert!(matches!(
            quote_liquidity_deposit(1, 5, 3, 7, 2),
            Err(ErrorCode::ZeroAmount)
        ));
        assert!(matches!(
            quote_liquidity_deposit(0, 5, 3, 7, 2),
            Err(ErrorCode::ZeroAmount)
        ));

        let max = u64::MAX;
        let quote = quote_liquidity_deposit(max, 1, 1, max, max).unwrap();
        assert_eq!(
            (quote.amount_a, quote.amount_b, quote.lp_to_mint),
            (1, 1, 1)
        );
        assert!(matches!(
            quote_liquidity_deposit(max, max, 1, 1, max),
            Err(ErrorCode::Overflow)
        ));
    }

    #[test]
    fn test_swap_amount_out() {
        let amount_in = 100;
        let reserve_in = 1000;
        let reserve_out = 1000;

        let result = calculate_swap_amount_out(amount_in, reserve_in, reserve_out).unwrap();

        // The formula prices 99.7 input units and rounds the final output down to 90.
        assert_eq!(result, 90);
    }

    #[test]
    fn test_small_swap_preserves_fee_precision() {
        assert_eq!(calculate_swap_amount_out(1, 1_000, 2_000).unwrap(), 1);
    }

    #[test]
    fn test_swap_rejects_empty_reserves_and_zero_output() {
        assert!(matches!(
            calculate_swap_amount_out(0, 1_000, 1_000),
            Err(ErrorCode::ZeroAmount)
        ));
        assert!(matches!(
            calculate_swap_amount_out(1, 0, 1_000),
            Err(ErrorCode::InsufficientLiquidity)
        ));
        assert!(matches!(
            calculate_swap_amount_out(1, 1_000_000, 1_000_000),
            Err(ErrorCode::ZeroSwapOutput)
        ));
    }

    #[test]
    fn test_swap_amount_out_handles_u64_sized_intermediates() {
        let max = u64::MAX;
        let expected = (u128::from(max) * 997 / 1997) as u64;
        assert_eq!(calculate_swap_amount_out(max, max, max).unwrap(), expected);
    }
}
