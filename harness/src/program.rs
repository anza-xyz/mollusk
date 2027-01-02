//! Module for working with Solana programs.

use {
    solana_account::{Account, ReadableAccount},
    solana_clock::Slot,
    solana_compute_budget::compute_budget::ComputeBudget,
    solana_loader_v3_interface::{get_program_data_address, state::UpgradeableLoaderState},
    solana_program_runtime::{
        invoke_context::{BuiltinFunctionRegisterer, InvokeContext},
        loaded_programs::{ProgramCacheForTxBatch, ProgramRuntimeEnvironment},
        program_cache_entry::{
            ProgramCacheEntry, ProgramCacheEntryType, DELAY_VISIBILITY_SLOT_OFFSET,
        },
        program_metrics::LoadProgramMetrics,
        solana_sbpf::{
            elf::ElfError,
            program::{BuiltinFunctionDefinition, BuiltinProgram},
        },
    },
    solana_pubkey::Pubkey,
    solana_rent::Rent,
    solana_svm_feature_set::SVMFeatureSet,
    solana_syscalls::create_program_runtime_environment,
    solana_transaction_context::transaction::TransactionContext,
    std::{
        cell::{RefCell, RefMut},
        collections::HashMap,
        rc::Rc,
        sync::Arc,
    },
};

/// Loader keys, re-exported from `solana_sdk` for convenience.
pub mod loader_keys {
    pub use solana_sdk_ids::{
        bpf_loader::ID as LOADER_V2, bpf_loader_deprecated::ID as LOADER_V1,
        bpf_loader_upgradeable::ID as LOADER_V3, native_loader::ID as NATIVE_LOADER,
    };
}

#[cfg(feature = "precompiles")]
pub mod precompile_keys {
    use solana_pubkey::Pubkey;
    pub use solana_sdk_ids::{
        ed25519_program::ID as ED25519_PROGRAM, secp256k1_program::ID as SECP256K1_PROGRAM,
        secp256r1_program::ID as SECP256R1_PROGRAM,
    };

    pub(crate) fn is_precompile(program_id: &Pubkey) -> bool {
        matches!(
            *program_id,
            ED25519_PROGRAM | SECP256K1_PROGRAM | SECP256R1_PROGRAM
        )
    }
}

#[cfg(not(feature = "precompiles"))]
pub mod precompile_keys {
    use solana_pubkey::Pubkey;

    pub(crate) const fn is_precompile(_program_id: &Pubkey) -> bool {
        false
    }
}

pub struct CacheEntry {
    pub loader_key: Pubkey,
    pub elf_bytes: Option<Vec<u8>>,
}

pub struct ProgramCache {
    cache: Rc<RefCell<ProgramCacheForTxBatch>>,
    // This stinks, but the `ProgramCacheForTxBatch` doesn't offer a way to
    // access its entries directly. In order to make DX easier for those using
    // `MolluskContext`, we need to track entries added to the cache,
    // so we can populate the account store with program accounts.
    // This saves the developer from having to pre-load the account store with
    // all program accounts they may use, when `Mollusk` has that information
    // already.
    //
    // K: program ID, V: cache entry
    entries_cache: Rc<RefCell<HashMap<Pubkey, CacheEntry>>>,
    // The function registry (syscalls) to use for verifying and loading
    // program ELFs, and for executing instructions.
    program_runtime_environment: ProgramRuntimeEnvironment,
    // Kept so the environment can be rebuilt when the feature set or compute
    // budget changes.
    enable_register_tracing: bool,
    custom_syscalls: Vec<(String, BuiltinFunctionRegisterer)>,
}

impl ProgramCache {
    pub fn new(
        feature_set: &SVMFeatureSet,
        compute_budget: &ComputeBudget,
        enable_register_tracing: bool,
    ) -> Self {
        let me = Self {
            // Programs are deployed at slot 0, and a loaded entry only becomes
            // effective `DELAY_VISIBILITY_SLOT_OFFSET` slots after deployment.
            // Execute the batch at that slot so added programs are visible.
            cache: Rc::new(RefCell::new(ProgramCacheForTxBatch::new(
                DELAY_VISIBILITY_SLOT_OFFSET,
            ))),
            entries_cache: Rc::new(RefCell::new(HashMap::new())),
            program_runtime_environment: Self::create_environment(
                feature_set,
                compute_budget,
                enable_register_tracing,
                &[],
            ),
            enable_register_tracing,
            custom_syscalls: Vec::new(),
        };
        BUILTINS.iter().for_each(|builtin| {
            let program_id = builtin.program_id;
            let entry = builtin.program_cache_entry();
            me.replenish(program_id, entry, None);
        });
        me
    }

    fn create_environment(
        feature_set: &SVMFeatureSet,
        compute_budget: &ComputeBudget,
        enable_register_tracing: bool,
        custom_syscalls: &[(String, BuiltinFunctionRegisterer)],
    ) -> ProgramRuntimeEnvironment {
        let environment = create_program_runtime_environment(
            feature_set,
            &compute_budget.to_budget(),
            /* reject_deployment_of_broken_elfs */ false,
            /* debugging_features */ enable_register_tracing,
        )
        .unwrap();
        if !cfg!(feature = "cpi-compute-units") && custom_syscalls.is_empty() {
            return environment;
        }
        // The environment comes back already behind an `Arc`, so changing its
        // syscalls takes one copy of the loader.
        let mut loader = clone_environment(&environment);
        #[cfg(feature = "cpi-compute-units")]
        crate::cpi_compute_units::instrument(&mut loader);
        for (name, register_fn) in custom_syscalls {
            // Each one was registered successfully when it was added.
            register_fn(&mut loader, name).unwrap();
        }
        ProgramRuntimeEnvironment::from(loader)
    }

    /// Rebuild the program runtime environment for a new feature set or
    /// compute budget, keeping any custom syscalls, and reload every added
    /// program against it.
    pub(crate) fn rebuild_environment(
        &mut self,
        feature_set: &SVMFeatureSet,
        compute_budget: &ComputeBudget,
    ) {
        self.program_runtime_environment = Self::create_environment(
            feature_set,
            compute_budget,
            self.enable_register_tracing,
            &self.custom_syscalls,
        );
        self.reload_programs();
    }

    /// Load every program added from an ELF again, against the current
    /// program runtime environment. Builtins don't depend on it.
    fn reload_programs(&self) {
        // The entries cache already has each program's ELF and loader, so
        // only the `ProgramCacheForTxBatch` needs the reloaded entries.
        let entries_cache = self.entries_cache.borrow();
        let mut cache = self.cache.borrow_mut();
        for (program_id, entry) in entries_cache.iter() {
            if let Some(elf) = &entry.elf_bytes {
                cache.replenish(*program_id, self.load_elf(&entry.loader_key, 0, elf));
            }
        }
    }

    fn load_elf(
        &self,
        loader_key: &Pubkey,
        deployment_slot: Slot,
        elf: &[u8],
    ) -> Arc<ProgramCacheEntry> {
        Arc::new(
            ProgramCacheEntry::load(
                loader_key,
                self.program_runtime_environment.clone(),
                deployment_slot,
                elf,
                &mut LoadProgramMetrics::default(),
            )
            .expect("Failed to load program ELF with the current program runtime environment"),
        )
    }

    /// Whether the environment was built with register tracing enabled.
    #[cfg(feature = "invocation-inspect-callback")]
    pub(crate) fn enable_register_tracing(&self) -> bool {
        self.enable_register_tracing
    }

    /// The program runtime environment instructions execute against.
    pub(crate) fn program_runtime_environment(&self) -> ProgramRuntimeEnvironment {
        self.program_runtime_environment.clone()
    }

    pub(crate) fn cache(&self) -> RefMut<'_, ProgramCacheForTxBatch> {
        self.cache.borrow_mut()
    }

    fn replenish(
        &self,
        program_id: Pubkey,
        entry: Arc<ProgramCacheEntry>,
        elf_bytes: Option<&[u8]>,
    ) {
        self.entries_cache.borrow_mut().insert(
            program_id,
            CacheEntry {
                loader_key: entry.account_owner(),
                elf_bytes: elf_bytes.map(|s| s.to_vec()),
            },
        );
        self.cache.borrow_mut().replenish(program_id, entry);
    }

    /// Add a builtin program to the cache.
    pub fn add_builtin(&mut self, builtin: Builtin) {
        let program_id = builtin.program_id;
        let entry = builtin.program_cache_entry();
        self.replenish(program_id, entry, None);
    }

    /// Register an additional builtin function (ie. a custom syscall) into
    /// the program runtime environment.
    ///
    /// Programs already added are reloaded against the updated environment,
    /// so the function can be registered before or after adding them. It
    /// stays registered when the environment is rebuilt for a new feature set
    /// or compute budget.
    pub fn register_builtin_function(
        &mut self,
        name: &str,
        register_fn: BuiltinFunctionRegisterer,
    ) -> Result<(), ElfError> {
        let mut loader = clone_environment(&self.program_runtime_environment);
        register_fn(&mut loader, name)?;
        self.program_runtime_environment = ProgramRuntimeEnvironment::from(loader);
        self.custom_syscalls.push((name.to_string(), register_fn));
        self.reload_programs();
        Ok(())
    }

    /// Add a program to the cache.
    pub fn add_program(&mut self, program_id: &Pubkey, loader_key: &Pubkey, elf: &[u8]) {
        self.replenish(*program_id, self.load_elf(loader_key, 0, elf), Some(elf));
    }

    /// Load the programs a transaction deployed or upgraded, from their program
    /// data accounts. The loader only leaves an unloaded entry for them.
    pub(crate) fn load_deployed_programs(&self, transaction_context: &TransactionContext) {
        let modified_entries = self.cache().drain_modified_entries();
        for (program_id, entry) in modified_entries {
            let elf = matches!(entry.program, ProgramCacheEntryType::Unloaded(_))
                .then(|| deployed_elf(transaction_context, &program_id, entry.deployment_slot))
                .flatten();
            if let Some(elf) = elf {
                let entry = self.load_elf(&entry.account_owner(), entry.deployment_slot, &elf);
                self.replenish(program_id, entry, Some(&elf));
            } else {
                self.cache().store_modified_entry(program_id, entry);
            }
        }
    }

    /// Load a program from the cache.
    pub fn load_program(&self, program_id: &Pubkey) -> Option<Arc<ProgramCacheEntry>> {
        self.cache.borrow().find(program_id)
    }

    // NOTE: These are only stubs. This will "just work", since Agave's SVM
    // stubs out program accounts in transaction execution already, noting that
    // the ELFs are already where they need to be: in the cache.
    pub(crate) fn get_all_keyed_program_accounts(&self) -> Vec<(Pubkey, Account)> {
        self.entries_cache
            .borrow()
            .iter()
            .map(|(program_id, cache_entry)| match cache_entry.loader_key {
                loader_keys::NATIVE_LOADER => {
                    create_keyed_account_for_builtin_program(program_id, "I'm a stub!")
                }
                loader_keys::LOADER_V1 => (*program_id, create_program_account_loader_v1(&[])),
                loader_keys::LOADER_V2 => (*program_id, create_program_account_loader_v2(&[])),
                loader_keys::LOADER_V3 => {
                    (*program_id, create_program_account_loader_v3(program_id))
                }
                _ => panic!("Invalid loader key: {}", cache_entry.loader_key),
            })
            .collect()
    }

    pub(crate) fn maybe_create_program_account(&self, pubkey: &Pubkey) -> Option<Account> {
        // If it's found in the entries cache, create the proper program account based
        // on the loader key.
        self.entries_cache
            .borrow()
            .get(pubkey)
            .map(|cache_entry| match cache_entry.loader_key {
                loader_keys::NATIVE_LOADER => {
                    create_keyed_account_for_builtin_program(pubkey, "I'm a stub!").1
                }
                loader_keys::LOADER_V1 => create_program_account_loader_v1(&[]),
                loader_keys::LOADER_V2 => create_program_account_loader_v2(&[]),
                loader_keys::LOADER_V3 => create_program_account_loader_v3(pubkey),
                _ => panic!("Invalid loader key: {}", cache_entry.loader_key),
            })
    }

    pub fn get_program_elf_bytes(&self, program_id: &Pubkey) -> Option<Vec<u8>> {
        match self.entries_cache.borrow().get(program_id) {
            None => None,
            Some(cache_entry) => cache_entry.elf_bytes.to_owned(),
        }
    }
}

/// The ELF in a program's data account, if it was deployed at the given slot.
fn deployed_elf(
    transaction_context: &TransactionContext,
    program_id: &Pubkey,
    deployment_slot: Slot,
) -> Option<Vec<u8>> {
    let index = transaction_context.find_index_of_account(&get_program_data_address(program_id))?;
    let programdata = transaction_context.accounts().try_borrow(index).ok()?;
    let (metadata, elf) = programdata
        .data()
        .split_at_checked(UpgradeableLoaderState::size_of_programdata_metadata())?;
    match bincode::deserialize(metadata).ok()? {
        UpgradeableLoaderState::ProgramData { slot, .. } if slot == deployment_slot => {
            Some(elf.to_vec())
        }
        _ => None,
    }
}

fn clone_environment(
    environment: &ProgramRuntimeEnvironment,
) -> BuiltinProgram<InvokeContext<'static, 'static>> {
    let mut loader = BuiltinProgram::new_loader(environment.get_config().clone());
    for (_key, (name, value)) in environment.get_function_registry().iter() {
        let name = std::str::from_utf8(name).unwrap();
        loader.register_function(name, value).unwrap();
    }
    loader
}

pub struct Builtin {
    pub program_id: Pubkey,
    pub name: &'static str,
    pub register_fn: BuiltinFunctionRegisterer,
}

impl Builtin {
    fn program_cache_entry(&self) -> Arc<ProgramCacheEntry> {
        Arc::new(ProgramCacheEntry::new_builtin(self.register_fn))
    }
}

static BUILTINS: &[Builtin] = &[
    Builtin {
        program_id: solana_system_program::id(),
        name: "system_program",
        register_fn: solana_system_program::system_processor::Entrypoint::register,
    },
    Builtin {
        program_id: loader_keys::LOADER_V1,
        name: "solana_bpf_loader_deprecated_program",
        register_fn: solana_bpf_loader_program::Entrypoint::register,
    },
    Builtin {
        program_id: loader_keys::LOADER_V2,
        name: "solana_bpf_loader_program",
        register_fn: solana_bpf_loader_program::Entrypoint::register,
    },
    Builtin {
        program_id: loader_keys::LOADER_V3,
        name: "solana_bpf_loader_upgradeable_program",
        register_fn: solana_bpf_loader_program::Entrypoint::register,
    },
    #[cfg(feature = "all-builtins")]
    Builtin {
        program_id: solana_sdk_ids::zk_elgamal_proof_program::id(),
        name: "zk_elgamal_proof_program",
        register_fn: solana_zk_elgamal_proof_program::Entrypoint::register,
    },
    #[cfg(feature = "all-builtins")]
    Builtin {
        program_id: solana_sdk_ids::compute_budget::id(),
        name: "compute_budget_program",
        register_fn: solana_compute_budget_program::Entrypoint::register,
    },
    #[cfg(feature = "all-builtins")]
    Builtin {
        program_id: solana_sdk_ids::vote::id(),
        name: "vote_program",
        register_fn: solana_vote_program::vote_processor::Entrypoint::register,
    },
];

/// Create a key and account for a builtin program.
pub fn create_keyed_account_for_builtin_program(
    program_id: &Pubkey,
    name: &str,
) -> (Pubkey, Account) {
    let data = name.as_bytes().to_vec();
    let lamports = Rent::default().minimum_balance(data.len());
    let account = Account {
        lamports,
        data,
        owner: loader_keys::NATIVE_LOADER,
        executable: true,
        ..Default::default()
    };
    (*program_id, account)
}

/// Get the key and account for the system program.
pub fn keyed_account_for_system_program() -> (Pubkey, Account) {
    create_keyed_account_for_builtin_program(&BUILTINS[0].program_id, BUILTINS[0].name)
}

/// Get the key and account for the BPF Loader v2 program.
pub fn keyed_account_for_bpf_loader_v2_program() -> (Pubkey, Account) {
    create_keyed_account_for_builtin_program(&BUILTINS[2].program_id, BUILTINS[2].name)
}

/// Get the key and account for the BPF Loader v3 (Upgradeable) program.
pub fn keyed_account_for_bpf_loader_v3_program() -> (Pubkey, Account) {
    create_keyed_account_for_builtin_program(&BUILTINS[3].program_id, BUILTINS[3].name)
}

/* ... */

/// Create a BPF Loader 1 (deprecated) program account.
pub fn create_program_account_loader_v1(elf: &[u8]) -> Account {
    let lamports = Rent::default().minimum_balance(elf.len());
    Account {
        lamports,
        data: elf.to_vec(),
        owner: loader_keys::LOADER_V1,
        executable: true,
        ..Default::default()
    }
}

/// Create a BPF Loader 2 program account.
pub fn create_program_account_loader_v2(elf: &[u8]) -> Account {
    let lamports = Rent::default().minimum_balance(elf.len());
    Account {
        lamports,
        data: elf.to_vec(),
        owner: loader_keys::LOADER_V2,
        executable: true,
        ..Default::default()
    }
}

/// Create a BPF Loader v3 (Upgradeable) program account.
pub fn create_program_account_loader_v3(program_id: &Pubkey) -> Account {
    let programdata_address =
        Pubkey::find_program_address(&[program_id.as_ref()], &loader_keys::LOADER_V3).0;
    let data = bincode::serialize(&UpgradeableLoaderState::Program {
        programdata_address,
    })
    .unwrap();
    let lamports = Rent::default().minimum_balance(data.len());
    Account {
        lamports,
        data,
        owner: loader_keys::LOADER_V3,
        executable: true,
        ..Default::default()
    }
}

/// Create a BPF Loader v3 (Upgradeable) program data account.
pub fn create_program_data_account_loader_v3(elf: &[u8]) -> Account {
    let data = {
        let elf_offset = UpgradeableLoaderState::size_of_programdata_metadata();
        let data_len = elf_offset + elf.len();
        let mut data = vec![0; data_len];
        bincode::serialize_into(
            &mut data[0..elf_offset],
            &UpgradeableLoaderState::ProgramData {
                slot: 0,
                upgrade_authority_address: None,
            },
        )
        .unwrap();
        data[elf_offset..].copy_from_slice(elf);
        data
    };
    let lamports = Rent::default().minimum_balance(data.len());
    Account {
        lamports,
        data,
        owner: loader_keys::LOADER_V3,
        executable: false,
        ..Default::default()
    }
}

/// Create a BPF Loader v3 (Upgradeable) program and program data account.
///
/// Returns a tuple, where the first element is the program account and the
/// second element is the program data account.
pub fn create_program_account_pair_loader_v3(
    program_id: &Pubkey,
    elf: &[u8],
) -> (Account, Account) {
    (
        create_program_account_loader_v3(program_id),
        create_program_data_account_loader_v3(elf),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_builtin(keyed_account: (Pubkey, Account), program_id: Pubkey, name: &str) {
        let (key, account) = keyed_account;
        assert_eq!(key, program_id);
        assert_eq!(account.data, name.as_bytes());
        assert_eq!(account.owner, loader_keys::NATIVE_LOADER);
        assert!(account.executable);
    }

    #[test]
    fn test_keyed_account_for_builtin_programs() {
        assert_builtin(
            keyed_account_for_system_program(),
            solana_system_program::id(),
            "system_program",
        );
        assert_builtin(
            keyed_account_for_bpf_loader_v2_program(),
            loader_keys::LOADER_V2,
            "solana_bpf_loader_program",
        );
        assert_builtin(
            keyed_account_for_bpf_loader_v3_program(),
            loader_keys::LOADER_V3,
            "solana_bpf_loader_upgradeable_program",
        );
    }
}
