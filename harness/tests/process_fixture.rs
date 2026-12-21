#![cfg(any(feature = "fuzz", feature = "fuzz-fd"))]

#[cfg(feature = "fuzz")]
use solana_instruction::{AccountMeta, Instruction};
use {
    mollusk_svm::{result::Compare, Mollusk},
    solana_account::Account,
    solana_pubkey::Pubkey,
};

const BASE_LAMPORTS: u64 = 100_000_000;

#[cfg(feature = "fuzz")]
#[test]
fn test_process_mollusk() {
    let ok_transfer_amount = 42_000;
    let too_much = BASE_LAMPORTS + 1;

    let mut mollusk = Mollusk::default();

    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let accounts = vec![
        (
            sender,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
        (
            recipient,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
    ];

    // First try the success case.
    let instruction =
        solana_system_interface::instruction::transfer(&sender, &recipient, ok_transfer_amount);
    let result = mollusk.process_instruction(&instruction, &accounts);

    let fixture = mollusk_svm::fuzz::mollusk::build_fixture_from_mollusk_test(
        &mollusk,
        &instruction,
        &accounts,
        &result,
    );

    mollusk.process_and_validate_fixture(&fixture);

    // Now the error case.
    let instruction = solana_system_interface::instruction::transfer(&sender, &recipient, too_much);
    let result = mollusk.process_instruction(&instruction, &accounts);

    let fixture = mollusk_svm::fuzz::mollusk::build_fixture_from_mollusk_test(
        &mollusk,
        &instruction,
        &accounts,
        &result,
    );

    mollusk.process_and_validate_fixture(&fixture);
}

#[cfg(feature = "fuzz")]
#[test]
fn test_mollusk_fixture_keeps_last_restart_slot() {
    let mut mollusk = Mollusk::default();
    mollusk.sysvars_mut().last_restart_slot.last_restart_slot = 42;

    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();
    let system_account = Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id());
    let accounts = [
        (sender, system_account.clone()),
        (recipient, system_account),
    ];

    let instruction = solana_system_interface::instruction::transfer(&sender, &recipient, 1);
    let result = mollusk.process_instruction(&instruction, &accounts);

    let fixture = mollusk_svm::fuzz::mollusk::build_fixture_from_mollusk_test(
        &mollusk,
        &instruction,
        &accounts,
        &result,
    );
    let (context, _) = mollusk_svm::fuzz::mollusk::load_fixture(&fixture);

    assert_eq!(context.sysvars.last_restart_slot.last_restart_slot, 42);
}

#[cfg(feature = "fuzz")]
#[test]
fn test_mollusk_fixture_keeps_epoch_stake() {
    std::env::set_var("SBF_OUT_DIR", "../target/deploy");

    // Writes the total stake and the stake of the given vote account to `key`.
    let program_id = Pubkey::new_unique();
    let new_mollusk = || Mollusk::new(&program_id, "test_program_epoch_stake");

    let key = Pubkey::new_unique();
    let vote_address = Pubkey::new_unique();
    let instruction = Instruction::new_with_bytes(
        program_id,
        &vote_address.to_bytes(),
        vec![AccountMeta::new(key, false)],
    );
    let accounts = [(key, Account::new(1_000, 16, &program_id))];

    let mut mollusk = new_mollusk();
    mollusk.epoch_stake.insert(vote_address, 5_000);
    mollusk.epoch_stake.insert(Pubkey::new_unique(), 2_000);
    let result = mollusk.process_instruction(&instruction, &accounts);

    let mut fixture = mollusk_svm::fuzz::mollusk::build_fixture_from_mollusk_test(
        &mollusk,
        &instruction,
        &accounts,
        &result,
    );

    let mut replay = new_mollusk();
    replay.process_and_validate_fixture(&fixture);
    assert_eq!(replay.epoch_stake, mollusk.epoch_stake);

    // A fixture without the field uses the stake already set on `Mollusk`.
    fixture.input.epoch_stake = None;
    mollusk.process_and_validate_fixture(&fixture);
}

#[cfg(feature = "fuzz")]
#[test]
#[should_panic(expected = "Expected: `[1, 2, 3]`")]
fn test_partially_validate_mollusk_reports_fixture_as_expected() {
    let mut mollusk = Mollusk::default();

    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let accounts = vec![
        (
            sender,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
        (
            recipient,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
    ];

    let instruction = solana_system_interface::instruction::transfer(&sender, &recipient, 42_000);
    let result = mollusk.process_instruction(&instruction, &accounts);

    let mut fixture = mollusk_svm::fuzz::mollusk::build_fixture_from_mollusk_test(
        &mollusk,
        &instruction,
        &accounts,
        &result,
    );
    // The transfer returns no data, so this mismatch must fail.
    fixture.output.return_data = vec![1, 2, 3];

    mollusk.process_and_partially_validate_fixture(&fixture, &[Compare::ReturnData]);
}

#[cfg(feature = "fuzz-fd")]
#[test]
fn test_process_firedancer() {
    let ok_transfer_amount = 42_000;
    let too_much = BASE_LAMPORTS + 1;

    let mut mollusk = Mollusk::default();

    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let accounts = vec![
        (
            sender,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
        (
            recipient,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
    ];

    // First try the success case.
    let instruction =
        solana_system_interface::instruction::transfer(&sender, &recipient, ok_transfer_amount);
    let result = mollusk.process_instruction(&instruction, &accounts);

    let fixture = mollusk_svm::fuzz::firedancer::build_fixture_from_mollusk_test(
        &mollusk,
        &instruction,
        &accounts,
        &result,
    );

    mollusk.process_and_validate_firedancer_fixture(&fixture);

    // Now the error case.
    let instruction = solana_system_interface::instruction::transfer(&sender, &recipient, too_much);
    let result = mollusk.process_instruction(&instruction, &accounts);

    let fixture = mollusk_svm::fuzz::firedancer::build_fixture_from_mollusk_test(
        &mollusk,
        &instruction,
        &accounts,
        &result,
    );

    mollusk.process_and_validate_firedancer_fixture(&fixture);
}

#[cfg(feature = "fuzz-fd")]
#[test]
fn test_process_firedancer_accounts_not_in_message_order() {
    let mut mollusk = Mollusk::default();

    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    // The compiled message puts the sender (signer) first.
    let accounts = vec![
        (
            recipient,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
        (
            sender,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
    ];

    let instruction = solana_system_interface::instruction::transfer(&sender, &recipient, 42_000);
    let result = mollusk.process_instruction(&instruction, &accounts);

    let fixture = mollusk_svm::fuzz::firedancer::build_fixture_from_mollusk_test(
        &mollusk,
        &instruction,
        &accounts,
        &result,
    );

    mollusk.process_and_validate_firedancer_fixture(&fixture);
}

#[cfg(feature = "fuzz-fd")]
#[test]
#[should_panic(expected = "Expected: `[1, 2, 3]`")]
fn test_partially_validate_firedancer_reports_fixture_as_expected() {
    let mut mollusk = Mollusk::default();

    let sender = Pubkey::new_unique();
    let recipient = Pubkey::new_unique();

    let accounts = vec![
        (
            sender,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
        (
            recipient,
            Account::new(BASE_LAMPORTS, 0, &solana_sdk_ids::system_program::id()),
        ),
    ];

    let instruction = solana_system_interface::instruction::transfer(&sender, &recipient, 42_000);
    let result = mollusk.process_instruction(&instruction, &accounts);

    let mut fixture = mollusk_svm::fuzz::firedancer::build_fixture_from_mollusk_test(
        &mollusk,
        &instruction,
        &accounts,
        &result,
    );
    // The transfer returns no data, so this mismatch must fail.
    fixture.output.return_data = vec![1, 2, 3];

    mollusk.process_and_partially_validate_firedancer_fixture(&fixture, &[Compare::ReturnData]);
}
