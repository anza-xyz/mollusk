use {
    mollusk_svm::{
        program::{create_program_account_pair_loader_v3, loader_keys},
        result::Check,
        Mollusk,
    },
    solana_account::Account,
    solana_loader_v3_interface::{instruction::upgrade, state::UpgradeableLoaderState},
    solana_pubkey::Pubkey,
};

const ELF: &[u8] = include_bytes!("../../programs/memo/src/elf/memo.so");

#[test]
fn upgrade_after_warp_to_slot() {
    let mut mollusk = Mollusk::default();
    // The bundled ELFs are SBPFv0, which can't be deployed by default.
    let mut feature_set = solana_svm_feature_set::SVMFeatureSet::all_enabled();
    feature_set.disable_sbpf_v0_v1_v2_deployment = false;
    mollusk.set_feature_set(feature_set);
    mollusk.warp_to_slot(100);

    let program_id = Pubkey::new_unique();
    let (authority, buffer, spill) = (
        Pubkey::new_unique(),
        Pubkey::new_unique(),
        Pubkey::new_unique(),
    );

    let (program, mut programdata) = create_program_account_pair_loader_v3(&program_id, ELF);
    let header = bincode::serialize(&UpgradeableLoaderState::ProgramData {
        slot: 0,
        upgrade_authority_address: Some(authority),
    })
    .unwrap();
    programdata.data[..header.len()].copy_from_slice(&header);

    let mut data = bincode::serialize(&UpgradeableLoaderState::Buffer {
        authority_address: Some(authority),
    })
    .unwrap();
    data.resize(UpgradeableLoaderState::size_of_buffer_metadata(), 0);
    data.extend_from_slice(ELF);
    let buffer_account = Account {
        lamports: 10_000_000_000,
        data,
        owner: loader_keys::LOADER_V3,
        ..Default::default()
    };

    let system = Account::new(1_000_000_000, 0, &Pubkey::default());
    let programdata_address =
        Pubkey::find_program_address(&[program_id.as_ref()], &loader_keys::LOADER_V3).0;

    mollusk.process_and_validate_instruction(
        &upgrade(&program_id, &buffer, &authority, &spill),
        &[
            (program_id, program),
            (programdata_address, programdata),
            (authority, system.clone()),
            (spill, system),
            (buffer, buffer_account),
            mollusk.sysvars().keyed_account_for_rent_sysvar(),
            mollusk.sysvars().keyed_account_for_clock_sysvar(),
        ],
        &[Check::success()],
    );
}
