//! Module for converting to and from Mollusk SVM fuzz fixtures and Mollusk
//! types. These conversions allow Mollusk to eject fuzzing fixtures from
//! tests, amongst other things.
//!
//! Only available when the `fuzz` feature is enabled.

use {
    crate::{
        epoch_stake::EpochStake, feature_set::svm_feature_set_to_feature_set, sysvar::Sysvars,
        Mollusk,
    },
    mollusk_svm_fuzz_fixture::{
        context::Context as FuzzContext, effects::Effects as FuzzEffects,
        sysvars::Sysvars as FuzzSysvars, Fixture as FuzzFixture,
    },
    mollusk_svm_result::InstructionResult,
    solana_account::Account,
    solana_compute_budget::compute_budget::ComputeBudget,
    solana_instruction::Instruction,
    solana_pubkey::Pubkey,
    solana_slot_hashes::SlotHashes,
    solana_svm_feature_set::SVMFeatureSet,
};

impl From<&Sysvars> for FuzzSysvars {
    fn from(input: &Sysvars) -> Self {
        let slot_hashes = SlotHashes::new(&input.slot_hashes);
        Self {
            clock: input.clock.clone(),
            epoch_rewards: input.epoch_rewards.clone(),
            epoch_schedule: input.epoch_schedule.clone(),
            rent: input.rent.clone(),
            slot_hashes,
            stake_history: input.stake_history.clone(),
            recent_blockhashes: input.recent_blockhashes.clone(),
            last_restart_slot: input.last_restart_slot.clone(),
        }
    }
}

impl From<&FuzzSysvars> for Sysvars {
    fn from(input: &FuzzSysvars) -> Self {
        let slot_hashes = SlotHashes::new(&input.slot_hashes);
        Self {
            clock: input.clock.clone(),
            epoch_rewards: input.epoch_rewards.clone(),
            epoch_schedule: input.epoch_schedule.clone(),
            last_restart_slot: input.last_restart_slot.clone(),
            rent: input.rent.clone(),
            slot_hashes,
            stake_history: input.stake_history.clone(),
            recent_blockhashes: input.recent_blockhashes.clone(),
        }
    }
}

pub struct ParsedFixtureContext {
    pub accounts: Vec<(Pubkey, Account)>,
    pub compute_budget: ComputeBudget,
    /// `None` for fixtures from before epoch stake was added.
    pub epoch_stake: Option<EpochStake>,
    pub feature_set: SVMFeatureSet,
    pub instruction: Instruction,
    pub sysvars: Sysvars,
}

fn build_fixture_context(
    accounts: &[(Pubkey, Account)],
    compute_budget: &ComputeBudget,
    epoch_stake: &EpochStake,
    feature_set: &SVMFeatureSet,
    instruction: &Instruction,
    sysvars: &Sysvars,
) -> FuzzContext {
    let instruction_accounts = instruction.accounts.clone();
    let instruction_data = instruction.data.clone();
    let accounts = accounts.to_vec();

    FuzzContext {
        compute_budget: *compute_budget,
        feature_set: svm_feature_set_to_feature_set(feature_set),
        sysvars: sysvars.into(),
        program_id: instruction.program_id,
        instruction_accounts,
        instruction_data,
        accounts,
        epoch_stake: Some(epoch_stake.clone()),
    }
}

pub(crate) fn parse_fixture_context(context: &FuzzContext) -> ParsedFixtureContext {
    let FuzzContext {
        compute_budget,
        feature_set,
        sysvars,
        program_id,
        instruction_accounts,
        instruction_data,
        accounts,
        epoch_stake,
    } = context;

    let instruction =
        Instruction::new_with_bytes(*program_id, instruction_data, instruction_accounts.clone());

    ParsedFixtureContext {
        accounts: accounts.clone(),
        compute_budget: *compute_budget,
        epoch_stake: epoch_stake.clone(),
        feature_set: feature_set.runtime_features(),
        instruction,
        sysvars: sysvars.into(),
    }
}

pub fn build_fixture_from_mollusk_test(
    mollusk: &Mollusk,
    instruction: &Instruction,
    accounts: &[(Pubkey, Account)],
    result: &InstructionResult,
) -> FuzzFixture {
    let input = build_fixture_context(
        accounts,
        &mollusk.compute_budget,
        &mollusk.epoch_stake,
        &mollusk.feature_set,
        instruction,
        &mollusk.sysvars,
    );
    // This should probably be built from the checks, but there's currently no
    // mechanism to enforce full check coverage on a result.
    let output = FuzzEffects::from(result);
    FuzzFixture { input, output }
}

pub fn load_fixture(
    fixture: &mollusk_svm_fuzz_fixture::Fixture,
) -> (ParsedFixtureContext, InstructionResult) {
    (
        parse_fixture_context(&fixture.input),
        InstructionResult::from(&fixture.output),
    )
}
