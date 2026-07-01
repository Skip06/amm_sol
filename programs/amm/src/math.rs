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
