use crate::error::ErrorCode;

pub fn calculate_lp_tokens_to_mint(
    amount_a: u64,
    amount_b: u64,
    reserve_a: u64,
    reserve_b: u64,
    lp_supply: u64,
) -> Result<u64, ErrorCode> {
    if lp_supply == 0 {
        // Initial liquidity lock logic
        //del l /L = del a / A = del b/ B (const pool) need to find del l ohter given

        let initial_lp = (amount_a as u128).checked_mul(amount_b as u128).ok_or(ErrorCode::Overflow)?;
        Ok(initial_lp as u64)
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
        let amount_a = 10;
        let amount_b = 10;
        let reserve_a = 0;
        let reserve_b = 0;
        let lp_supply = 0;

        let result = calculate_lp_tokens_to_mint(
            amount_a, amount_b, reserve_a, reserve_b, lp_supply
        ).unwrap();

        // Based on current logic: 10 * 10 = 100
        assert_eq!(result, 100);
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
