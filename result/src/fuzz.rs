//! Fuzz fixture conversions for instruction results.

use {
    crate::types::{InstructionResult, ProgramResult},
    solana_instruction_error::InstructionError,
};

impl From<&InstructionResult> for mollusk_svm_fuzz_fixture::effects::Effects {
    fn from(input: &InstructionResult) -> Self {
        let compute_units_consumed = input.compute_units_consumed;
        let execution_time = input.execution_time;
        let return_data = input.return_data.clone();

        // `program_result` has no room for errors without a `ProgramError`
        // equivalent, so those are also written in full to `instruction_error`.
        let (program_result, instruction_error) = match &input.program_result {
            ProgramResult::Success => (0, vec![]),
            ProgramResult::Failure(e) => (u64::from(e.clone()), vec![]),
            ProgramResult::UnknownError(e) => (
                u64::MAX,
                bincode::serialize(e).expect("InstructionError serializes with bincode"),
            ),
        };

        let resulting_accounts = input.resulting_accounts.clone();

        Self {
            compute_units_consumed,
            execution_time,
            program_result,
            return_data,
            resulting_accounts,
            instruction_error,
        }
    }
}

/// Decodes the `instruction_error` field written on eject. Returns `None` when
/// the field is empty or does not decode, so the caller falls back to
/// `program_result`.
fn decode_instruction_error(bytes: &[u8]) -> Option<InstructionError> {
    if bytes.is_empty() {
        return None;
    }
    bincode::deserialize(bytes).ok()
}

impl From<&mollusk_svm_fuzz_fixture::effects::Effects> for InstructionResult {
    fn from(input: &mollusk_svm_fuzz_fixture::effects::Effects) -> Self {
        let compute_units_consumed = input.compute_units_consumed;
        let execution_time = input.execution_time;
        let return_data = input.return_data.clone();

        let raw_result = if input.program_result == 0 {
            Ok(())
        } else {
            Err(decode_instruction_error(&input.instruction_error)
                .unwrap_or_else(|| InstructionError::from(input.program_result)))
        };

        let program_result = raw_result.clone().into();

        let resulting_accounts = input.resulting_accounts.clone();

        Self {
            compute_units_consumed,
            execution_time,
            program_result,
            raw_result,
            return_data,
            resulting_accounts,
            #[cfg(feature = "inner-instructions")]
            inner_instructions: vec![],
            #[cfg(feature = "inner-instructions")]
            message: None,
            #[cfg(feature = "cpi-compute-units")]
            cpi_compute_units: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use {
        super::InstructionResult, crate::types::ProgramResult,
        mollusk_svm_fuzz_fixture::effects::Effects, solana_instruction_error::InstructionError,
    };

    fn unknown_error_result(error: InstructionError) -> InstructionResult {
        InstructionResult {
            program_result: ProgramResult::UnknownError(error.clone()),
            raw_result: Err(error),
            ..Default::default()
        }
    }

    #[test]
    fn different_instruction_errors_eject_to_different_effects() {
        let budget = Effects::from(&unknown_error_result(
            InstructionError::ComputationalBudgetExceeded,
        ));
        let privilege = Effects::from(&unknown_error_result(InstructionError::PrivilegeEscalation));
        assert_ne!(
            budget, privilege,
            "ComputationalBudgetExceeded and PrivilegeEscalation ejected to the same effects"
        );
    }

    #[test]
    fn ejected_instruction_error_round_trips() {
        let original = unknown_error_result(InstructionError::ComputationalBudgetExceeded);
        let restored = InstructionResult::from(&Effects::from(&original));
        assert_eq!(
            restored.raw_result,
            Err(InstructionError::ComputationalBudgetExceeded),
            "ejected ComputationalBudgetExceeded did not restore"
        );
        assert_eq!(
            restored.program_result,
            ProgramResult::UnknownError(InstructionError::ComputationalBudgetExceeded),
        );
    }
}
