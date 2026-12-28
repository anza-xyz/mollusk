//! Tests for the program cache.

use {
    mollusk_svm::{
        program::{create_program_account_pair_loader_v3, loader_keys},
        result::Check,
        Mollusk,
    },
    solana_account::Account,
    solana_instruction::Instruction,
    solana_instruction_error::InstructionError,
    solana_loader_v3_interface::{instruction::close_any, state::UpgradeableLoaderState},
    solana_pubkey::Pubkey,
};

// The primary test program's no-op instruction.
const NOOP: &[u8] = &[0];

fn process_noop_under_loader(loader_key: &Pubkey) {
    std::env::set_var("SBF_OUT_DIR", "../target/deploy");

    let program_id = Pubkey::new_unique();
    let mut mollusk = Mollusk::default();
    mollusk.add_program_with_loader(&program_id, "test_program_primary", loader_key);

    mollusk.process_and_validate_instruction(
        &Instruction::new_with_bytes(program_id, NOOP, vec![]),
        &[],
        &[Check::success()],
    );
}

#[test]
fn test_add_program_under_loader_v1() {
    process_noop_under_loader(&loader_keys::LOADER_V1);
}

#[test]
fn test_add_program_under_loader_v2() {
    process_noop_under_loader(&loader_keys::LOADER_V2);
}

#[test]
fn test_add_program_under_loader_v3() {
    process_noop_under_loader(&loader_keys::LOADER_V3);
}

/// A program with an upgrade authority, plus the instructions to call it and
/// to close it.
fn setup_closable_program() -> (Mollusk, Instruction, Instruction, Vec<(Pubkey, Account)>) {
    std::env::set_var("SBF_OUT_DIR", "../target/deploy");

    let program_id = Pubkey::new_unique();
    let mollusk = Mollusk::new(&program_id, "test_program_primary");

    let programdata_address =
        Pubkey::find_program_address(&[program_id.as_ref()], &loader_keys::LOADER_V3).0;
    let authority = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let (program, mut programdata) = create_program_account_pair_loader_v3(&program_id, &[]);
    programdata.data = bincode::serialize(&UpgradeableLoaderState::ProgramData {
        slot: 0,
        upgrade_authority_address: Some(authority),
    })
    .unwrap();

    let noop = Instruction::new_with_bytes(program_id, NOOP, vec![]);
    let close = close_any(
        &programdata_address,
        &recipient,
        Some(&authority),
        Some(&program_id),
    );
    let system_account = Account::new(1_000_000_000, 0, &solana_sdk_ids::system_program::id());
    let accounts = vec![
        (program_id, program),
        (programdata_address, programdata),
        (authority, system_account.clone()),
        (recipient, system_account),
    ];

    (mollusk, noop, close, accounts)
}

#[test]
fn test_failed_transaction_discards_program_changes() {
    let (mollusk, noop, close, accounts) = setup_closable_program();

    // Calling the closed program fails, so the whole transaction rolls back.
    mollusk.process_and_validate_transaction_instructions(
        &[close, noop.clone()],
        &accounts,
        &[Check::instruction_err(
            InstructionError::UnsupportedProgramId,
        )],
        None,
    );

    mollusk.process_and_validate_instruction(&noop, &accounts, &[Check::success()]);
}

#[test]
fn test_failed_transaction_keeps_earlier_program_changes() {
    let (mollusk, noop, close, accounts) = setup_closable_program();

    mollusk.process_and_validate_instruction(&close, &accounts, &[Check::success()]);

    // The first failure must not bring the closed program back.
    for _ in 0..2 {
        mollusk.process_and_validate_instruction(
            &noop,
            &accounts,
            &[Check::instruction_err(
                InstructionError::UnsupportedProgramId,
            )],
        );
    }
}
