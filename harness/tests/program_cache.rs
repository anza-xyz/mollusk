//! Tests for the program cache.

use {
    mollusk_svm::{
        file::load_program_elf,
        program::{create_program_account_pair_loader_v3, loader_keys},
        result::Check,
        Mollusk,
    },
    solana_account::Account,
    solana_instruction::{AccountMeta, Instruction},
    solana_instruction_error::InstructionError,
    solana_loader_v3_interface::{instruction::upgrade, state::UpgradeableLoaderState},
    solana_pubkey::Pubkey,
    solana_system_interface::instruction::transfer,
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

/// The instruction to upgrade a program to the no-op log program, with its
/// accounts.
fn setup_upgrade(mollusk: &Mollusk, program_id: &Pubkey) -> (Instruction, Vec<(Pubkey, Account)>) {
    let elf = load_program_elf("test_program_noop_log");
    let authority = Pubkey::new_unique();
    let buffer_address = Pubkey::new_unique();
    let spill = Pubkey::new_unique();

    let instruction = upgrade(program_id, &buffer_address, &authority, &spill);
    let programdata_address = instruction.accounts[0].pubkey;

    let (program, mut programdata) = create_program_account_pair_loader_v3(program_id, &elf);
    let metadata = bincode::serialize(&UpgradeableLoaderState::ProgramData {
        slot: 0,
        upgrade_authority_address: Some(authority),
    })
    .unwrap();
    programdata.data.fill(0);
    programdata.data[..metadata.len()].copy_from_slice(&metadata);

    let mut buffer_data = bincode::serialize(&UpgradeableLoaderState::Buffer {
        authority_address: Some(authority),
    })
    .unwrap();
    buffer_data.resize(UpgradeableLoaderState::size_of_buffer_metadata(), 0);
    buffer_data.extend_from_slice(&elf);
    let buffer = Account {
        lamports: mollusk.rent().minimum_balance(buffer_data.len()),
        data: buffer_data,
        owner: loader_keys::LOADER_V3,
        ..Default::default()
    };

    let system_account = Account::new(1_000_000_000, 0, &solana_sdk_ids::system_program::id());
    let accounts = vec![
        (programdata_address, programdata),
        (*program_id, program),
        (buffer_address, buffer),
        (spill, system_account.clone()),
        mollusk.sysvars().keyed_account_for_rent_sysvar(),
        mollusk.sysvars().keyed_account_for_clock_sysvar(),
        (authority, system_account),
        mollusk_svm::program::keyed_account_for_bpf_loader_v3_program(),
    ];
    (instruction, accounts)
}

fn setup_upgradeable_program() -> (Mollusk, Pubkey) {
    std::env::set_var("SBF_OUT_DIR", "../target/deploy");

    let program_id = Pubkey::new_unique();
    let mut mollusk = Mollusk::new(&program_id, "test_program_primary");
    // Allow deploying the test programs, which are older than SBPFv3.
    let mut feature_set = *mollusk.feature_set();
    feature_set.disable_sbpf_v0_v1_v2_deployment = false;
    mollusk.set_feature_set(feature_set);
    (mollusk, program_id)
}

/// Upgrade a program after changing the slot.
fn upgrade_after(change_slot: impl FnOnce(&mut Mollusk)) -> (Mollusk, Pubkey) {
    let (mut mollusk, program_id) = setup_upgradeable_program();
    change_slot(&mut mollusk);

    let (instruction, accounts) = setup_upgrade(&mollusk, &program_id);
    mollusk.process_and_validate_instruction(&instruction, &accounts, &[Check::success()]);
    (mollusk, program_id)
}

#[test]
fn test_upgrade_after_warp_to_slot() {
    upgrade_after(|mollusk| mollusk.warp_to_slot(100));
}

#[test]
fn test_upgrade_after_setting_clock() {
    upgrade_after(|mollusk| mollusk.sysvars_mut().clock.slot = 100);
}

#[test]
fn test_upgraded_program_runs_from_the_next_slot() {
    let (mut mollusk, program_id) = upgrade_after(|_| ());
    let noop = Instruction::new_with_bytes(program_id, NOOP, vec![]);

    mollusk.process_and_validate_instruction(
        &noop,
        &[],
        &[Check::instruction_err(
            InstructionError::UnsupportedProgramId,
        )],
    );

    mollusk.warp_to_slot(2);
    mollusk.process_and_validate_instruction(&noop, &[], &[Check::success()]);
    assert_eq!(
        mollusk.program_cache.get_program_elf_bytes(&program_id),
        Some(load_program_elf("test_program_noop_log"))
    );
}

#[test]
fn test_failed_upgrade_does_not_load_the_old_program_data() {
    let (mut mollusk, program_id) = setup_upgradeable_program();
    let (upgrade, accounts) = setup_upgrade(&mollusk, &program_id);
    let invalid = Instruction::new_with_bytes(loader_keys::LOADER_V3, &[], vec![]);
    mollusk.process_and_validate_transaction_instructions(
        &[upgrade, invalid],
        &accounts,
        &[Check::instruction_err(
            InstructionError::InvalidInstructionData,
        )],
        None,
    );

    // The program data account still has the data it was created with, which
    // isn't an ELF.
    mollusk.warp_to_slot(2);
    let mut transfer = transfer(&accounts[3].0, &accounts[6].0, 0);
    transfer
        .accounts
        .push(AccountMeta::new_readonly(accounts[0].0, false));
    mollusk.process_and_validate_instruction(&transfer, &accounts, &[Check::success()]);
}
