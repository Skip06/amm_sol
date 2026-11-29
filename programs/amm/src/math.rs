use crate::error::ErrorCode;

pub fn calculate_lp_tokens_to_mint(
    amount_a: u64,
    amount_b: u64,
    reserve_a: u64,
    reserve_b: u64,
    lp_supply: u64,
) -> Result<u64, ErrorCode> {
    if lp_supply == 0 {
        if amount_a == 0 || amount_b == 0 {
            return Err(ErrorCode::ZeroAmount);
        }

        // Include any tokens already in the vaults in the initial LP supply.
        let total_a = reserve_a.checked_add(amount_a).ok_or(ErrorCode::Overflow)?;
        let total_b = reserve_b.checked_add(amount_b).ok_or(ErrorCode::Overflow)?;
        let product = u128::from(total_a) * u128::from(total_b);
        u64::try_from(product.isqrt()).map_err(|_| ErrorCode::Overflow)
    } else {
        // Proportional share logic
        let share_a = (amount_a as u128).checked_mul(lp_supply as u128).ok_or(ErrorCode::Overflow)?
            .checked_div(reserve_a as u128).ok_or(ErrorCode::Overflow)? as u64;
            
        let share_b = (amount_b as u128).checked_mul(lp_supply as u128).ok_or(ErrorCode::Overflow)?
            .checked_div(reserve_b as u128).ok_or(ErrorCode::Overflow)? as u64;
        
        Ok(std::cmp::min(share_a, share_b))
    }
}

pub fn calculate_swap_amount_out(
    amount_in: u64,
    reserve_in: u64,
    reserve_out: u64,
) -> Result<u64, ErrorCode> {
    // 0.3% fee logic
    let amount_in_fee = (amount_in as u128) * 997 / 1000;
    
    //fees= > 0.3 % 
    // say reserves was 100 and 100 user sent 10sol => eff i/p after fees => 9.97. 
    // (100+9.97) y = 10000 but user receives (100 - y) => simplify => (100 * 9.97)/100+9.97 : num 100 is res_out den 100 is res_in
    Ok(((reserve_out as u128 * amount_in_fee) / (reserve_in as u128 + amount_in_fee)) as u64)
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
            let result = calculate_lp_tokens_to_mint(amount_a, amount_b, 0, 0, 0);
            assert_eq!(result.unwrap(), expected_lp);
        }
    }

    #[test]
    fn test_initial_liquidity_with_existing_reserves() {
        assert_eq!(calculate_lp_tokens_to_mint(10, 10, 6, 15, 0).unwrap(), 20);
        assert!(matches!(
            calculate_lp_tokens_to_mint(10, 0, 6, 15, 0),
            Err(ErrorCode::ZeroAmount)
        ));
        assert!(matches!(
            calculate_lp_tokens_to_mint(10, 10, u64::MAX, 15, 0),
            Err(ErrorCode::Overflow)
        ));
    }

    #[test]
    fn test_swap_amount_out() {
        let amount_in = 100;
        let reserve_in = 1000;
        let reserve_out = 1000;

        let result = calculate_swap_amount_out(
            amount_in, reserve_in, reserve_out
        ).unwrap();

        // fee = 100 * 997 / 1000 = 99
        // out = (1000 * 99) / (1000 + 99) = 99000 / 1099 = 90
        assert_eq!(result, 90);
    }
}
