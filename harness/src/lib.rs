//! # Mollusk
//!
//! Mollusk is a lightweight test harness for Solana programs. It provides a
//! simple interface for testing Solana program executions in a minified
//! Solana Virtual Machine (SVM) environment.
//!
//! It does not create any semblance of a validator runtime, but instead
//! provisions a program execution pipeline directly from lower-level SVM
//! components.
//!
//! In summary, the main processor - `process_instruction` - creates minified
//! instances of Agave's program cache, transaction context, and invoke
//! context. It uses these components to directly execute the provided
//! program's ELF using the BPF Loader.
//!
//! Because it does not use AccountsDB, Bank, or any other large Agave
//! components, the harness is exceptionally fast. However, it does require
//! the user to provide an explicit list of accounts to use, since it has
//! nowhere to load them from.
//!
//! The test environment can be further configured by adjusting the compute
//! budget, feature set, or sysvars. These configurations are stored directly
//! on the test harness (the `Mollusk` struct), but can be manipulated through
//! a handful of helpers.
//!
//! Four main API methods are offered:
//!
//! * `process_instruction`: Process an instruction and return the result.
//! * `process_and_validate_instruction`: Process an instruction and perform a
//!   series of checks on the result, panicking if any checks fail.
//! * `process_instruction_chain`: Process a chain of instructions and return
//!   the result.
//! * `process_and_validate_instruction_chain`: Process a chain of instructions
//!   and perform a series of checks on each result, panicking if any checks
//!   fail.
//!
//! ## Single Instructions
//!
//! Both `process_instruction` and `process_and_validate_instruction` deal with
//! single instructions. The former simply processes the instruction and
//! returns the result, while the latter processes the instruction and then
//! performs a series of checks on the result. In both cases, the result is
//! also returned.
//!
//! ```rust,ignore
//! use {
//!     mollusk_svm::Mollusk,
//!     solana_sdk::{
//!         account::Account,
//!         instruction::{AccountMeta, Instruction},
//!         pubkey::Pubkey,
//!     },
//! };
//!
//! let program_id = Pubkey::new_unique();
//! let key1 = Pubkey::new_unique();
//! let key2 = Pubkey::new_unique();
//!
//! let instruction = Instruction::new_with_bytes(
//!     program_id,
//!     &[],
//!     vec![
//!         AccountMeta::new(key1, false),
//!         AccountMeta::new_readonly(key2, false),
//!     ],
//! );
//!
//! let accounts = vec![
//!     (key1, Account::default()),
//!     (key2, Account::default()),
//! ];
//!
//! let mollusk = Mollusk::new(&program_id, "my_program");
//!
//! // Execute the instruction and get the result.
//! let result = mollusk.process_instruction(&instruction, &accounts);
//! ```
//!
//! To apply checks via `process_and_validate_instruction`, developers can use
//! the `Check` enum, which provides a set of common checks.
//!
//! ```rust,ignore
//! use {
//!     mollusk_svm::{Mollusk, result::Check},
//!     solana_sdk::{
//!         account::Account,
//!         instruction::{AccountMeta, Instruction},
//!         pubkey::Pubkey
//!         system_instruction,
//!         system_program,
//!     },
//! };
//!
//! let sender = Pubkey::new_unique();
//! let recipient = Pubkey::new_unique();
//!
//! let base_lamports = 100_000_000u64;
//! let transfer_amount = 42_000u64;
//!
//! let instruction = system_instruction::transfer(&sender, &recipient, transfer_amount);
//! let accounts = [
//!     (
//!         sender,
//!         Account::new(base_lamports, 0, &system_program::id()),
//!     ),
//!     (
//!         recipient,
//!         Account::new(base_lamports, 0, &system_program::id()),
//!     ),
//! ];
//! let checks = vec![
//!     Check::success(),
//!     Check::compute_units(system_processor::DEFAULT_COMPUTE_UNITS),
//!     Check::account(&sender)
//!         .lamports(base_lamports - transfer_amount)
//!         .build(),
//!     Check::account(&recipient)
//!         .lamports(base_lamports + transfer_amount)
//!         .build(),
//! ];
//!
//! Mollusk::default().process_and_validate_instruction(
//!     &instruction,
//!     &accounts,
//!     &checks,
//! );
//! ```
//!
//! Note: `Mollusk::default()` will create a new `Mollusk` instance without
//! adding any provided BPF programs. It will still contain a subset of the
//! default builtin programs. For more builtin programs, you can add them
//! yourself or use the `all-builtins` feature.
//!
//! ## Instruction Chains
//!
//! Both `process_instruction_chain` and
//! `process_and_validate_instruction_chain` deal with chains of instructions.
//! The former processes each instruction in the chain and returns the final
//! result, while the latter processes each instruction in the chain and then
//! performs a series of checks on each result. In both cases, the final result
//! is also returned.
//!
//! ```rust,ignore
//! use {
//!     mollusk_svm::Mollusk,
//!     solana_sdk::{account::Account, pubkey::Pubkey, system_instruction},
//! };
//!
//! let mollusk = Mollusk::default();
//!
//! let alice = Pubkey::new_unique();
//! let bob = Pubkey::new_unique();
//! let carol = Pubkey::new_unique();
//! let dave = Pubkey::new_unique();
//!
//! let starting_lamports = 500_000_000;
//!
//! let alice_to_bob = 100_000_000;
//! let bob_to_carol = 50_000_000;
//! let bob_to_dave = 50_000_000;
//!
//! mollusk.process_instruction_chain(
//!     &[
//!         system_instruction::transfer(&alice, &bob, alice_to_bob),
//!         system_instruction::transfer(&bob, &carol, bob_to_carol),
//!         system_instruction::transfer(&bob, &dave, bob_to_dave),
//!     ],
//!     &[
//!         (alice, system_account_with_lamports(starting_lamports)),
//!         (bob, system_account_with_lamports(starting_lamports)),
//!         (carol, system_account_with_lamports(starting_lamports)),
//!         (dave, system_account_with_lamports(starting_lamports)),
//!     ],
//! );
//! ```
//!
//! Just like with `process_and_validate_instruction`, developers can use the
//! `Check` enum to apply checks via `process_and_validate_instruction_chain`.
//! Notice that `process_and_validate_instruction_chain` takes a slice of
//! tuples, where each tuple contains an instruction and a slice of checks.
//! This allows the developer to apply specific checks to each instruction in
//! the chain. The result returned by the method is the final result of the
//! last instruction in the chain.
//!
//! ```rust,ignore
//! use {
//!     mollusk_svm::{Mollusk, result::Check},
//!     solana_sdk::{account::Account, pubkey::Pubkey, system_instruction},
//! };
//!
//! let mollusk = Mollusk::default();
//!
//! let alice = Pubkey::new_unique();
//! let bob = Pubkey::new_unique();
//! let carol = Pubkey::new_unique();
//! let dave = Pubkey::new_unique();
//!
//! let starting_lamports = 500_000_000;
//!
//! let alice_to_bob = 100_000_000;
//! let bob_to_carol = 50_000_000;
//! let bob_to_dave = 50_000_000;
//!
//! mollusk.process_and_validate_instruction_chain(
//!     &[
//!         (
//!             // 0: Alice to Bob
//!             &system_instruction::transfer(&alice, &bob, alice_to_bob),
//!             &[
//!                 Check::success(),
//!                 Check::account(&alice)
//!                     .lamports(starting_lamports - alice_to_bob) // Alice pays
//!                     .build(),
//!                 Check::account(&bob)
//!                     .lamports(starting_lamports + alice_to_bob) // Bob receives
//!                     .build(),
//!                 Check::account(&carol)
//!                     .lamports(starting_lamports) // Unchanged
//!                     .build(),
//!                 Check::account(&dave)
//!                     .lamports(starting_lamports) // Unchanged
//!                     .build(),
//!             ],
//!         ),
//!         (
//!             // 1: Bob to Carol
//!             &system_instruction::transfer(&bob, &carol, bob_to_carol),
//!             &[
//!                 Check::success(),
//!                 Check::account(&alice)
//!                     .lamports(starting_lamports - alice_to_bob) // Unchanged
//!                     .build(),
//!                 Check::account(&bob)
//!                     .lamports(starting_lamports + alice_to_bob - bob_to_carol) // Bob pays
//!                     .build(),
//!                 Check::account(&carol)
//!                     .lamports(starting_lamports + bob_to_carol) // Carol receives
//!                     .build(),
//!                 Check::account(&dave)
//!                     .lamports(starting_lamports) // Unchanged
//!                     .build(),
//!             ],
//!         ),
//!         (
//!             // 2: Bob to Dave
//!             &system_instruction::transfer(&bob, &dave, bob_to_dave),
//!             &[
//!                 Check::success(),
//!                 Check::account(&alice)
//!                     .lamports(starting_lamports - alice_to_bob) // Unchanged
//!                     .build(),
//!                 Check::account(&bob)
//!                     .lamports(starting_lamports + alice_to_bob - bob_to_carol - bob_to_dave) // Bob pays
//!                     .build(),
//!                 Check::account(&carol)
//!                     .lamports(starting_lamports + bob_to_carol) // Unchanged
//!                     .build(),
//!                 Check::account(&dave)
//!                     .lamports(starting_lamports + bob_to_dave) // Dave receives
//!                     .build(),
//!             ],
//!         ),
//!     ],
//!     &[
//!         (alice, system_account_with_lamports(starting_lamports)),
//!         (bob, system_account_with_lamports(starting_lamports)),
//!         (carol, system_account_with_lamports(starting_lamports)),
//!         (dave, system_account_with_lamports(starting_lamports)),
//!     ],
//! );
//! ```
//!
//! It's important to understand that instruction chains _should not_ be
//! considered equivalent to Solana transactions. Mollusk does not impose
//! constraints on instruction chains, such as loaded account keys or size.
//! Developers should recognize that instruction chains are primarily used for
//! testing program execution.
//!
//! ## Stateful Testing with MolluskContext
//!
//! For complex testing scenarios that involve multiple instructions or require
//! persistent state between calls, `MolluskContext` provides a stateful wrapper
//! around `Mollusk`. It automatically manages an account store and provides the
//! same API methods but without requiring explicit account management.
//!
//! ```rust,ignore
//! use {
//!     mollusk_svm::{Mollusk, account_store::AccountStore},
//!     solana_account::Account,
//!     solana_instruction::Instruction,
//!     solana_pubkey::Pubkey,
//!     solana_system_interface::instruction as system_instruction,
//!     std::collections::HashMap,
//! };
//!
//! // Simple in-memory account store implementation
//! #[derive(Default)]
//! struct InMemoryAccountStore {
//!     accounts: HashMap<Pubkey, Account>,
//! }
//!
//! impl AccountStore for InMemoryAccountStore {
//!     fn get_account(&self, pubkey: &Pubkey) -> Option<Account> {
//!         self.accounts.get(pubkey).cloned()
//!     }
//!
//!     fn store_account(&mut self, pubkey: Pubkey, account: Account) {
//!         self.accounts.insert(pubkey, account);
//!     }
//! }
//!
//! let mollusk = Mollusk::default();
//! let context = mollusk.with_context(InMemoryAccountStore::default());
//!
//! let alice = Pubkey::new_unique();
//! let bob = Pubkey::new_unique();
//!
//! // Execute instructions without managing accounts manually
//! let instruction1 = system_instruction::transfer(&alice, &bob, 1_000_000);
//! let result1 = context.process_instruction(&instruction1);
//!
//! let instruction2 = system_instruction::transfer(&bob, &alice, 500_000);
//! let result2 = context.process_instruction(&instruction2);
//!
//! // Account state is automatically preserved between calls
//! ```
//!
//! The `MolluskContext` API provides the same core methods as `Mollusk`:
//!
//! * `process_instruction`: Process an instruction with automatic account
//!   management
//! * `process_instruction_chain`: Process a chain of instructions
//! * `process_and_validate_instruction`: Process and validate an instruction
//! * `process_and_validate_instruction_chain`: Process and validate an
//!   instruction chain
//!
//! All methods return the same `InstructionResult` as `Mollusk`. When the
//! instruction succeeds, its resulting accounts are also written back to the
//! context's account store.
//!
//! Note that `HashMap<Pubkey, Account>` implements `AccountStore` directly,
//! so you can use it as a simple in-memory account store without needing
//! to implement your own.
//!
//! ## Fixtures
//!
//! Mollusk also supports working with multiple kinds of fixtures, which can
//! help expand testing capabilities. Note this is all gated behind either the
//! `fuzz` or `fuzz-fd` feature flags.
//!
//! A fixture is a structured representation of a test case, containing the
//! input data, the expected output data, and any additional context required
//! to run the test. One fixture maps to one instruction.
//!
//! A classic use case for such fixtures is the act of testing two versions of
//! a program against each other, to ensure the new version behaves as
//! expected. The original version's test suite can be used to generate a set
//! of fixtures, which can then be used as inputs to test the new version.
//! Although you could also simply replace the program ELF file in the test
//! suite to achieve a similar result, fixtures provide exhaustive coverage.
//!
//! ### Generating Fixtures from Mollusk Tests
//!
//! Mollusk is capable of generating fixtures from any defined test case. If
//! the `EJECT_FUZZ_FIXTURES` environment variable is set during a test run,
//! Mollusk will serialize every invocation of `process_instruction` into a
//! fixture, using the provided inputs, current Mollusk configurations, and
//! result returned. `EJECT_FUZZ_FIXTURES_JSON` can also be set to write the
//! fixtures in JSON format.
//!
//! ```ignore
//! EJECT_FUZZ_FIXTURES="./fuzz-fixtures" cargo test-sbf ...
//! ```
//!
//! Note that Mollusk currently supports two types of fixtures: Mollusk's own
//! fixture layout and the fixture layout used by the Firedancer team. Both of
//! these layouts stem from Protobuf definitions.
//!
//! These layouts live in separate crates, but a snippet of the Mollusk input
//! data for a fixture can be found below:
//!
//! ```rust,ignore
//! /// Instruction context fixture.
//! pub struct Context {
//!     /// The compute budget to use for the simulation.
//!     pub compute_budget: ComputeBudget,
//!     /// The feature set to use for the simulation.
//!     pub feature_set: SVMFeatureSet,
//!     /// The runtime sysvars to use for the simulation.
//!     pub sysvars: Sysvars,
//!     /// The program ID of the program being invoked.
//!     pub program_id: Pubkey,
//!     /// Accounts to pass to the instruction.
//!     pub instruction_accounts: Vec<AccountMeta>,
//!     /// The instruction data.
//!     pub instruction_data: Vec<u8>,
//!     /// Input accounts with state.
//!     pub accounts: Vec<(Pubkey, Account)>,
//! }
//! ```
//!
//! ### Loading and Executing Fixtures
//!
//! Mollusk can also execute fixtures, just like it can with instructions. The
//! `process_fixture` method will process a fixture and return the result, while
//! `process_and_validate_fixture` will process a fixture and compare the result
//! against the fixture's effects.
//!
//! An additional method, `process_and_partially_validate_fixture`, allows
//! developers to compare the result against the fixture's effects using a
//! specific subset of checks, rather than the entire set of effects. This
//! may be useful if you wish to ignore certain effects, such as compute units
//! consumed.
//!
//! ```rust,ignore
//! use {
//!     mollusk_svm::{Mollusk, result::Compare},
//!     solana_sdk::{account::Account, pubkey::Pubkey, system_instruction},
//!     std::{fs, path::Path},
//! };
//!
//! let mollusk = Mollusk::default();
//!
//! for file in fs::read_dir(Path::new("fixtures-dir"))? {
//!     let fixture = Fixture::load_from_blob_file(&entry?.file_name());
//!
//!     // Execute the fixture and apply partial checks.
//!     mollusk.process_and_partially_validate_fixture(
//!        &fixture,
//!        &[
//!            Compare::ProgramResult,
//!            Compare::ReturnData,
//!            Compare::all_resulting_accounts(),
//!         ],
//!     );
//! }
//! ```
//!
//! Fixtures can be loaded from files or decoded from raw blobs. These
//! capabilities are provided by the respective fixture crates.

pub mod account_store;
mod callback;
mod compile_accounts;
#[cfg(feature = "cpi-compute-units")]
mod cpi_compute_units;
#[cfg(feature = "sbpf-debugger")]
pub mod debugger;
pub mod epoch_stake;
#[cfg(any(feature = "fuzz", feature = "fuzz-fd", feature = "precompiles"))]
mod feature_set;
pub mod file;
#[cfg(any(feature = "fuzz", feature = "fuzz-fd"))]
pub mod fuzz;
pub mod instructions_sysvar;
mod message_result;
pub mod program;
#[cfg(feature = "register-tracing")]
pub mod register_tracing;
mod rent;
pub mod sysvar;

#[cfg(feature = "invocation-inspect-callback")]
pub use crate::callback::invocation_inspect::*;
#[cfg(feature = "register-tracing")]
use crate::register_tracing::DefaultRegisterTracingCallback;
pub use mollusk_svm_result as result;
#[cfg(any(feature = "fuzz", feature = "fuzz-fd"))]
use mollusk_svm_result::Compare;
use {
    crate::{
        account_store::AccountStore, callback::invoke_context::MolluskInvokeContextCallback,
        epoch_stake::EpochStake, message_result::MessageResult, program::ProgramCache,
        sysvar::Sysvars,
    },
    mollusk_svm_error::error::{MolluskError, MolluskPanic},
    mollusk_svm_result::{
        types::{TransactionProgramResult, TransactionResult},
        Check, Config, InstructionResult,
    },
    solana_account::{Account, AccountSharedData, ReadableAccount},
    solana_clock::Clock,
    solana_compute_budget::compute_budget::ComputeBudget,
    solana_hash::Hash,
    solana_instruction::{AccountMeta, Instruction},
    solana_instruction_error::InstructionError,
    solana_message::SanitizedMessage,
    solana_program_runtime::{
        invoke_context::{EnvironmentConfig, InvokeContext},
        loaded_programs::ProgramRuntimeEnvironments,
        sysvar_cache::SysvarCache,
    },
    solana_pubkey::Pubkey,
    solana_rent::Rent,
    solana_svm_feature_set::SVMFeatureSet,
    solana_svm_log_collector::LogCollector,
    solana_svm_timings::ExecuteTimings,
    solana_transaction_context::{
        transaction::{ComputeMeter, TransactionContext},
        DropOnBailOut,
    },
    solana_transaction_error::TransactionError,
    std::{
        borrow::Cow,
        cell::{OnceCell, RefCell},
        collections::HashSet,
        iter::once,
        rc::Rc,
    },
};
#[cfg(feature = "inner-instructions")]
use {
    solana_message::compiled_instruction::CompiledInstruction,
    solana_transaction_status_client_types::InnerInstruction,
};

const DEFAULT_CLOCK_SLOT: u64 = 1;
pub(crate) const DEFAULT_LOADER_KEY: Pubkey = solana_sdk_ids::bpf_loader_upgradeable::id();

/// The Mollusk API, providing a simple interface for testing Solana programs.
pub struct Mollusk {
    pub config: Config,
    compute_budget: ComputeBudget,
    pub epoch_stake: EpochStake,
    feature_set: SVMFeatureSet,
    pub logger: Option<Rc<RefCell<LogCollector>>>,
    pub program_cache: ProgramCache,
    sysvars: Sysvars,
    /// `sysvars` in the form the runtime reads them. Built on first use and
    /// cleared by `sysvars_mut`.
    sysvar_cache: OnceCell<SysvarCache>,

    /// The callback which can be used to inspect invoke_context
    /// and extract low-level information such as bpf traces, transaction
    /// context, detailed timings, etc.
    #[cfg(feature = "invocation-inspect-callback")]
    pub invocation_inspect_callback: Box<dyn InvocationInspectCallback>,

    /// This field stores the slot only to be able to convert to and from FD
    /// fixtures and a Mollusk instance, since FD fixtures have a
    /// "slot context". However, this field is functionally irrelevant for
    /// instruction execution, since all slot-based information for on-chain
    /// programs comes from the sysvars.
    #[cfg(feature = "fuzz-fd")]
    pub slot: u64,
}

impl Default for Mollusk {
    fn default() -> Self {
        let _enable_register_tracing = false;

        // Allow users to virtually get register tracing data without
        // doing any changes to their code provided `SBF_TRACE_DIR` is set.
        #[cfg(feature = "register-tracing")]
        let _enable_register_tracing = std::env::var("SBF_TRACE_DIR").is_ok();

        Self::new_inner(_enable_register_tracing)
    }
}

impl Mollusk {
    fn new_inner(#[allow(unused)] enable_register_tracing: bool) -> Self {
        #[rustfmt::skip]
        solana_logger::setup_with_default(
            "solana_rbpf::vm=debug,\
             solana_runtime::message_processor=debug,\
             solana_runtime::system_instruction_processor=trace",
        );
        let compute_budget = ComputeBudget::new_with_defaults(true);

        #[cfg(feature = "fuzz")]
        let feature_set = {
            // Omit "test features" (they have the same u64 ID).
            let mut fs = SVMFeatureSet::all_enabled();
            fs.disable_sbpf_v0_execution = false;
            fs.reenable_sbpf_v0_execution = false;
            fs
        };
        #[cfg(not(feature = "fuzz"))]
        let feature_set = SVMFeatureSet::all_enabled();

        let program_cache =
            ProgramCache::new(&feature_set, &compute_budget, enable_register_tracing);

        let mut sysvars = Sysvars::default();
        sysvars.clock.slot = DEFAULT_CLOCK_SLOT;

        #[allow(unused_mut)]
        let mut me = Self {
            config: Config::default(),
            compute_budget,
            epoch_stake: EpochStake::default(),
            feature_set,
            logger: None,
            program_cache,
            sysvars,
            sysvar_cache: OnceCell::new(),

            #[cfg(feature = "invocation-inspect-callback")]
            invocation_inspect_callback: Box::new(EmptyInvocationInspectCallback {}),

            #[cfg(feature = "fuzz-fd")]
            slot: DEFAULT_CLOCK_SLOT,
        };

        #[cfg(feature = "register-tracing")]
        if enable_register_tracing {
            // Have a default register tracing callback if register tracing is
            // enabled.
            me.invocation_inspect_callback = Box::new(DefaultRegisterTracingCallback::default());
        }

        me
    }

    /// Create a new Mollusk instance containing the provided program.
    ///
    /// Attempts to load the program's ELF file from the default search paths.
    /// Once loaded, adds the program to the program cache and returns the
    /// newly created Mollusk instance.
    ///
    /// # Default Search Paths
    ///
    /// The following locations are checked in order:
    ///
    /// - `tests/fixtures`
    /// - The directory specified by the `BPF_OUT_DIR` environment variable
    /// - The directory specified by the `SBF_OUT_DIR` environment variable
    /// - The current working directory
    pub fn new(program_id: &Pubkey, program_name: &str) -> Self {
        let mut mollusk = Self::default();
        mollusk.add_program(program_id, program_name);
        mollusk
    }

    /// Create a new Mollusk instance with configurable debugging features.
    ///
    /// This constructor allows enabling low-level VM debugging capabilities,
    /// such as register tracing, which are baked into program executables at
    /// load time and cannot be changed afterwards.
    ///
    /// When `enable_register_tracing` is `true`:
    /// - Programs are loaded with register tracing support
    /// - A default [`DefaultRegisterTracingCallback`] is installed
    /// - Trace data is written to `SBF_TRACE_DIR` (or `target/sbf/trace` by
    ///   default)
    /// - With the `sbpf-debugger` feature, setting `SBF_DEBUG_PORT` makes each
    ///   program invocation wait for a debugger on that port
    #[cfg(feature = "register-tracing")]
    pub fn new_debuggable(
        program_id: &Pubkey,
        program_name: &str,
        enable_register_tracing: bool,
    ) -> Self {
        let mut mollusk = Self::new_inner(enable_register_tracing);
        mollusk.add_program(program_id, program_name);
        mollusk
    }

    /// Add a program to the test environment.
    ///
    /// If you intend to CPI to a program, this is likely what you want to use.
    pub fn add_program(&mut self, program_id: &Pubkey, program_name: &str) {
        self.add_program_with_loader(program_id, program_name, &DEFAULT_LOADER_KEY);
    }

    /// Add a program to the test environment under the specified loader.
    ///
    /// If you intend to CPI to a program, this is likely what you want to use.
    pub fn add_program_with_loader(
        &mut self,
        program_id: &Pubkey,
        program_name: &str,
        loader_key: &Pubkey,
    ) {
        let elf = file::load_program_elf(program_name);
        self.add_program_with_loader_and_elf(program_id, loader_key, &elf);
    }

    /// Add a program to the test environment using a provided ELF under a
    /// specific loader.
    ///
    /// If you intend to CPI to a program, this is likely what you want to use.
    pub fn add_program_with_loader_and_elf(
        &mut self,
        program_id: &Pubkey,
        loader_key: &Pubkey,
        elf: &[u8],
    ) {
        self.program_cache.add_program(program_id, loader_key, elf);
    }

    /// The compute budget instructions are processed with.
    pub fn compute_budget(&self) -> &ComputeBudget {
        &self.compute_budget
    }

    /// Set the compute budget.
    ///
    /// The program runtime environment depends on the compute budget, so this
    /// rebuilds it and reloads every added program against it. To change only
    /// the compute unit limit, use [`Mollusk::set_compute_unit_limit`].
    pub fn set_compute_budget(&mut self, compute_budget: ComputeBudget) {
        self.compute_budget = compute_budget;
        self.rebuild_program_runtime_environment();
    }

    /// Set the compute unit limit for each instruction or transaction,
    /// depending on the API method invoked.
    ///
    /// The limit is enforced per invocation and doesn't affect the program
    /// runtime environment, so nothing is rebuilt.
    pub fn set_compute_unit_limit(&mut self, compute_unit_limit: u64) {
        self.compute_budget.compute_unit_limit = compute_unit_limit;
    }

    /// The feature set instructions are processed with.
    pub fn feature_set(&self) -> &SVMFeatureSet {
        &self.feature_set
    }

    /// Set the feature set.
    ///
    /// The program runtime environment (e.g. which syscalls are available)
    /// depends on the feature set, so this rebuilds it and reloads every added
    /// program against it.
    pub fn set_feature_set(&mut self, feature_set: SVMFeatureSet) {
        self.feature_set = feature_set;
        self.rebuild_program_runtime_environment();
    }

    /// Set the compute budget and feature set together, rebuilding the program
    /// runtime environment once.
    pub fn set_compute_budget_and_feature_set(
        &mut self,
        compute_budget: ComputeBudget,
        feature_set: SVMFeatureSet,
    ) {
        self.compute_budget = compute_budget;
        self.feature_set = feature_set;
        self.rebuild_program_runtime_environment();
    }

    fn rebuild_program_runtime_environment(&mut self) {
        self.program_cache
            .rebuild_environment(&self.feature_set, &self.compute_budget);
    }

    /// The sysvars instructions are processed with.
    pub fn sysvars(&self) -> &Sysvars {
        &self.sysvars
    }

    /// Mutable access to the sysvars, for changing one or replacing them all.
    ///
    /// The sysvars are cached in the form the runtime reads them, so this
    /// clears that cache. It's rebuilt by the next instruction processed.
    pub fn sysvars_mut(&mut self) -> &mut Sysvars {
        self.sysvar_cache.take();
        &mut self.sysvars
    }

    /// The `Clock` sysvar instructions are processed with.
    pub fn clock(&self) -> &Clock {
        &self.sysvars.clock
    }

    /// The `Rent` sysvar instructions are processed with.
    pub fn rent(&self) -> &Rent {
        &self.sysvars.rent
    }

    /// The sysvar cache to process instructions with. Sysvar accounts passed
    /// in `accounts` take precedence over `self.sysvars`, so those calls get a
    /// cache built for them.
    fn sysvar_cache_for(&self, accounts: &[(Pubkey, Account)]) -> Cow<'_, SysvarCache> {
        if crate::sysvar::contains_sysvar_account(accounts) {
            Cow::Owned(self.sysvars.setup_sysvar_cache(accounts))
        } else {
            Cow::Borrowed(
                self.sysvar_cache
                    .get_or_init(|| SysvarCache::from(&self.sysvars)),
            )
        }
    }

    /// The `Rent` sysvar to process instructions with, honoring any `Rent`
    /// sysvar account passed in `accounts`.
    fn effective_rent(&self, sysvar_cache: &SysvarCache) -> Rent {
        sysvar_cache
            .get_rent()
            .map(|rent| rent.as_ref().clone())
            .unwrap_or_else(|_| self.sysvars.rent.clone())
    }

    /// Warp the test environment to a slot by updating sysvars.
    pub fn warp_to_slot(&mut self, slot: u64) {
        self.sysvars_mut().warp_to_slot(slot);
        #[cfg(feature = "fuzz-fd")]
        {
            self.slot = slot;
        }
    }

    fn get_loader_key(&self, program_id: &Pubkey) -> Pubkey {
        if crate::program::precompile_keys::is_precompile(program_id) {
            crate::program::loader_keys::NATIVE_LOADER
        } else {
            self.program_cache
                .load_program(program_id)
                .or_panic_with(MolluskError::ProgramNotCached(program_id))
                .account_owner()
        }
    }

    // Determine the accounts to fallback to during account compilation.
    fn get_account_fallbacks<'a>(
        &self,
        all_program_ids: impl Iterator<Item = &'a Pubkey>,
        accounts: &[(Pubkey, Account)],
    ) -> Vec<(Pubkey, Account)> {
        let mut fallbacks = Vec::new();

        // Top-level target programs.
        all_program_ids.for_each(|program_id| {
            if !fallbacks.iter().any(|(key, _)| key == program_id)
                && !accounts.iter().any(|(key, _)| key == program_id)
            {
                // Fallback to a stub.
                fallbacks.push((
                    *program_id,
                    Account {
                        owner: self.get_loader_key(program_id),
                        executable: true,
                        ..Default::default()
                    },
                ));
            }
        });

        fallbacks
    }

    fn create_transaction_context(
        &self,
        transaction_accounts: Vec<(Pubkey, AccountSharedData)>,
        number_of_top_level_instructions: usize,
        rent: Rent,
    ) -> TransactionContext<'_> {
        TransactionContext::new_with_feature_flags(
            transaction_accounts,
            rent,
            self.compute_budget.max_instruction_stack_depth,
            self.compute_budget.max_instruction_trace_length,
            number_of_top_level_instructions,
            ComputeMeter::new(self.compute_budget.compute_unit_limit),
            DropOnBailOut::Disabled,
        )
    }

    #[cfg(feature = "inner-instructions")]
    fn deconstruct_inner_instructions(
        transaction_context: &mut TransactionContext,
    ) -> Vec<Vec<InnerInstruction>> {
        let (frames, accounts, data) = transaction_context.take_instruction_trace();

        // The instruction trace lays out all top-level frames first
        // (preallocated at indices `0..N`), followed by CPI frames in the
        // chronological order they were invoked across the whole transaction.
        // Group each CPI frame under its top-level ancestor by walking the
        // caller chain.
        let num_top_level = frames
            .iter()
            .take_while(|frame| frame.index_of_caller_instruction == u16::MAX)
            .count();

        let mut all_inner_instructions: Vec<Vec<InnerInstruction>> =
            (0..num_top_level).map(|_| Vec::new()).collect();

        for (i, frame) in frames.iter().enumerate().skip(num_top_level) {
            let stack_height = frame.nesting_level.saturating_add(1);

            let mut ancestor = i;
            while ancestor >= num_top_level {
                ancestor = frames[ancestor].index_of_caller_instruction as usize;
            }

            let inner_instruction = InnerInstruction {
                instruction: CompiledInstruction::new_from_raw_parts(
                    frame.program_account_index_in_tx as u8,
                    data[i].to_vec(),
                    accounts[i]
                        .iter()
                        .map(|acc| acc.index_in_transaction as u8)
                        .collect(),
                ),
                stack_height: Some(u32::from(stack_height)),
            };
            all_inner_instructions[ancestor].push(inner_instruction);
        }

        all_inner_instructions
    }

    fn resulting_accounts(
        &self,
        transaction_context: &TransactionContext,
        accounts: &[(Pubkey, Account)],
        rent: &Rent,
        committed: bool,
    ) -> (Vec<(Pubkey, Account)>, Result<(), TransactionError>) {
        if !committed {
            return (accounts.to_vec(), Ok(()));
        }
        let resulting_accounts =
            Self::deconstruct_resulting_accounts(transaction_context, accounts);
        let rent_result = rent::check_transitions(
            rent,
            &self.config,
            self.feature_set.relax_post_exec_min_balance_check,
            accounts,
            &resulting_accounts,
        );
        (resulting_accounts, rent_result)
    }

    fn deconstruct_resulting_accounts(
        transaction_context: &TransactionContext,
        original_accounts: &[(Pubkey, Account)],
    ) -> Vec<(Pubkey, Account)> {
        original_accounts
            .iter()
            .map(|(pubkey, account)| {
                transaction_context
                    .find_index_of_account(pubkey)
                    .map(|index| {
                        let account_ref = transaction_context.accounts().try_borrow(index).unwrap();
                        let resulting_account = Account {
                            lamports: account_ref.lamports(),
                            data: account_ref.data().to_vec(),
                            owner: *account_ref.owner(),
                            executable: account_ref.executable(),
                            rent_epoch: account_ref.rent_epoch(),
                        };
                        (*pubkey, resulting_account)
                    })
                    .unwrap_or((*pubkey, account.clone()))
            })
            .collect()
    }

    fn process_transaction_message<'a>(
        &self,
        sanitized_message: &'a SanitizedMessage,
        transaction_context: &mut TransactionContext<'a>,
        sysvar_cache: &SysvarCache,
    ) -> MessageResult {
        let mut compute_units_consumed = 0;
        let mut timings = ExecuteTimings::default();

        let mut program_cache = self.program_cache.cache();
        let callback = MolluskInvokeContextCallback {
            epoch_stake: &self.epoch_stake,
            feature_set: &self.feature_set,
        };
        let program_runtime_environment = self.program_cache.program_runtime_environment();
        let program_runtime_environments = ProgramRuntimeEnvironments::new(
            /* execution */ program_runtime_environment.clone(),
            /* deployment */ program_runtime_environment,
        );

        let mut invoke_context = InvokeContext::new(
            transaction_context,
            &mut program_cache,
            EnvironmentConfig::new(
                Hash::default(),
                /* blockhash_lamports_per_signature */ 5000, // The default value
                /* alpenglow_migration_succeeded */ false,
                &callback,
                &self.feature_set,
                &program_runtime_environments,
                sysvar_cache,
            ),
            self.logger.clone(),
            self.compute_budget.to_budget(),
            self.compute_budget.to_cost(),
        );

        invoke_context
            .prepare_top_level_instructions(sanitized_message)
            .map_err(|(index, err)| format!("instruction {index}: {err}"))
            .or_panic_with(MolluskError::InstructionPreparationFailed);

        let mut raw_result = Ok(());

        #[cfg(feature = "cpi-compute-units")]
        let mut cpi_compute_units = {
            crate::cpi_compute_units::clear();
            vec![Vec::new(); sanitized_message.instructions().len()]
        };

        for (instruction_index, (program_id, compiled_ix)) in
            sanitized_message.program_instructions_iter().enumerate()
        {
            #[cfg(feature = "invocation-inspect-callback")]
            {
                let instruction_context = invoke_context
                    .transaction_context
                    .get_next_instruction_context()
                    .unwrap();
                let instruction_accounts = instruction_context.instruction_accounts().to_vec();
                self.invocation_inspect_callback.before_invocation(
                    self,
                    program_id,
                    &compiled_ix.data,
                    &instruction_accounts,
                    &mut invoke_context,
                    self.program_cache.enable_register_tracing(),
                );
            }

            let mut compute_units_consumed_instruction = 0u64;
            let invoke_result = if invoke_context.is_precompile(program_id) {
                invoke_context.process_precompile(
                    program_id,
                    &compiled_ix.data,
                    sanitized_message
                        .instructions()
                        .iter()
                        .map(|ix| ix.data.as_slice()),
                )
            } else {
                invoke_context
                    .process_instruction(&mut compute_units_consumed_instruction, &mut timings)
            };
            compute_units_consumed += compute_units_consumed_instruction;

            #[cfg(feature = "cpi-compute-units")]
            {
                cpi_compute_units[instruction_index] =
                    crate::cpi_compute_units::take(invoke_context.transaction_context);
            }

            #[cfg(feature = "invocation-inspect-callback")]
            self.invocation_inspect_callback.after_invocation(
                self,
                &invoke_context,
                self.program_cache.enable_register_tracing(),
            );

            if let Err(err) = invoke_result {
                raw_result = Err(TransactionError::InstructionError(
                    instruction_index as u8,
                    err,
                ));
                break;
            }
        }

        let return_data = transaction_context.get_return_data().1.to_vec();

        #[cfg(feature = "inner-instructions")]
        let inner_instructions = Self::deconstruct_inner_instructions(transaction_context);

        MessageResult {
            compute_units_consumed,
            execution_time: timings.details.execute_us.0,
            raw_result,
            return_data,
            #[cfg(feature = "inner-instructions")]
            inner_instructions,
            #[cfg(feature = "inner-instructions")]
            message: Some(sanitized_message.clone()),
            #[cfg(feature = "cpi-compute-units")]
            cpi_compute_units,
        }
    }

    fn process_instruction_chain_element(
        &self,
        instruction: &Instruction,
        accounts: &[(Pubkey, Account)],
        fallback_accounts: &[(Pubkey, Account)],
        sysvar_cache: &SysvarCache,
        rent: &Rent,
    ) -> InstructionResult {
        let (sanitized_message, transaction_accounts) = crate::compile_accounts::compile_accounts(
            std::slice::from_ref(instruction),
            accounts.iter(),
            fallback_accounts,
        );

        let mut transaction_context =
            self.create_transaction_context(transaction_accounts, 1, rent.clone());

        let message_result = self.process_transaction_message(
            &sanitized_message,
            &mut transaction_context,
            sysvar_cache,
        );

        let (resulting_accounts, rent_result) = self.resulting_accounts(
            &transaction_context,
            accounts,
            rent,
            message_result.raw_result.is_ok(),
        );

        let raw_result = message_result
            .raw_result
            .map_err(MessageResult::extract_ix_err);

        let program_result = raw_result
            .clone()
            .and_then(|()| rent_result.map_err(|_| InstructionError::AccountNotRentExempt))
            .into();

        let this_result = InstructionResult {
            compute_units_consumed: message_result.compute_units_consumed,
            execution_time: message_result.execution_time,
            program_result,
            raw_result,
            return_data: message_result.return_data,
            resulting_accounts,
            #[cfg(feature = "inner-instructions")]
            inner_instructions: message_result
                .inner_instructions
                .into_iter()
                .next()
                .unwrap_or_default(),
            #[cfg(feature = "inner-instructions")]
            message: message_result.message,
            #[cfg(feature = "cpi-compute-units")]
            cpi_compute_units: message_result
                .cpi_compute_units
                .into_iter()
                .next()
                .unwrap_or_default(),
        };

        #[cfg(any(feature = "fuzz", feature = "fuzz-fd"))]
        fuzz::generate_fixtures_from_mollusk_test(self, instruction, accounts, &this_result);

        this_result
    }

    /// Process an instruction using the minified Solana Virtual Machine (SVM)
    /// environment. Simply returns the result.
    ///
    /// For `fuzz` feature only:
    ///
    /// If the `EJECT_FUZZ_FIXTURES` environment variable is set, this function
    /// will convert the provided test to a fuzz fixture and write it to the
    /// provided directory.
    ///
    /// ```ignore
    /// EJECT_FUZZ_FIXTURES="./fuzz-fixtures" cargo test-sbf ...
    /// ```
    ///
    /// You can also provide `EJECT_FUZZ_FIXTURES_JSON` to write the fixture in
    /// JSON format.
    ///
    /// The `fuzz-fd` feature works the same way, but the variables require
    /// the `_FD` suffix, in case both features are active together
    /// (ie. `EJECT_FUZZ_FIXTURES_FD`). This will generate Firedancer fuzzing
    /// fixtures, which are structured a bit differently than Mollusk's own
    /// protobuf layouts.
    pub fn process_instruction(
        &self,
        instruction: &Instruction,
        accounts: &[(Pubkey, Account)],
    ) -> InstructionResult {
        let fallback_accounts =
            self.get_account_fallbacks(std::iter::once(&instruction.program_id), accounts);

        let (sanitized_message, transaction_accounts) = crate::compile_accounts::compile_accounts(
            std::slice::from_ref(instruction),
            accounts.iter(),
            &fallback_accounts,
        );

        let sysvar_cache = self.sysvar_cache_for(accounts);
        let rent = self.effective_rent(&sysvar_cache);
        let mut transaction_context =
            self.create_transaction_context(transaction_accounts, 1, rent.clone());

        let message_result = self.process_transaction_message(
            &sanitized_message,
            &mut transaction_context,
            &sysvar_cache,
        );

        let (resulting_accounts, rent_result) = self.resulting_accounts(
            &transaction_context,
            accounts,
            &rent,
            message_result.raw_result.is_ok(),
        );

        let raw_result = message_result
            .raw_result
            .map_err(MessageResult::extract_ix_err);

        let program_result = raw_result
            .clone()
            .and_then(|()| rent_result.map_err(|_| InstructionError::AccountNotRentExempt))
            .into();

        let result = InstructionResult {
            compute_units_consumed: message_result.compute_units_consumed,
            execution_time: message_result.execution_time,
            program_result,
            raw_result,
            return_data: message_result.return_data,
            resulting_accounts,
            #[cfg(feature = "inner-instructions")]
            inner_instructions: message_result
                .inner_instructions
                .into_iter()
                .next()
                .unwrap_or_default(),
            #[cfg(feature = "inner-instructions")]
            message: message_result.message,
            #[cfg(feature = "cpi-compute-units")]
            cpi_compute_units: message_result
                .cpi_compute_units
                .into_iter()
                .next()
                .unwrap_or_default(),
        };

        #[cfg(any(feature = "fuzz", feature = "fuzz-fd"))]
        fuzz::generate_fixtures_from_mollusk_test(self, instruction, accounts, &result);

        result
    }

    /// Process a chain of instructions using the minified Solana Virtual
    /// Machine (SVM) environment. The returned result is an
    /// `InstructionResult`, containing:
    ///
    /// * `compute_units_consumed`: The total compute units consumed across all
    ///   instructions.
    /// * `execution_time`: The total execution time across all instructions.
    /// * `program_result`: The program result of the _last_ instruction.
    /// * `resulting_accounts`: The resulting accounts after the _last_
    ///   instruction.
    ///
    /// ### Instructions Sysvar Limitations
    ///
    /// The instructions sysvar will only reflect the current instruction
    /// for each instruction in the chain. Instruction chains are semantically
    /// just chained invocations of `Self::process_instruction`, so each
    /// invocation gets its own transaction context.
    ///
    /// If you need to use the instructions sysvar over multiple instructions,
    /// use `Self::process_transaction_instructions`.
    ///
    /// ### Fuzz Fixtures
    ///
    /// For `fuzz` feature only:
    ///
    /// Similar to `process_instruction`, if the `EJECT_FUZZ_FIXTURES`
    /// environment variable is set, this function will convert the provided
    /// test to a set of fuzz fixtures - each of which corresponds to a single
    /// instruction in the chain - and write them to the provided directory.
    ///
    /// ```ignore
    /// EJECT_FUZZ_FIXTURES="./fuzz-fixtures" cargo test-sbf ...
    /// ```
    ///
    /// You can also provide `EJECT_FUZZ_FIXTURES_JSON` to write the fixture in
    /// JSON format.
    ///
    /// The `fuzz-fd` feature works the same way, but the variables require
    /// the `_FD` suffix, in case both features are active together
    /// (ie. `EJECT_FUZZ_FIXTURES_FD`). This will generate Firedancer fuzzing
    /// fixtures, which are structured a bit differently than Mollusk's own
    /// protobuf layouts.
    ///
    /// Note: Unlike `process_transaction_instructions`, this creates a new
    /// transaction context for each instruction, bypassing any
    /// transaction-level restrictions and treating each instruction in the
    /// chain as its own standalone invocation. However, account changes are
    /// persisted between invocations.
    pub fn process_instruction_chain(
        &self,
        instructions: &[Instruction],
        accounts: &[(Pubkey, Account)],
    ) -> InstructionResult {
        let mut composite_result = InstructionResult {
            resulting_accounts: accounts.to_vec(),
            ..Default::default()
        };

        let fallback_accounts =
            self.get_account_fallbacks(instructions.iter().map(|ix| &ix.program_id), accounts);

        let sysvar_cache = self.sysvar_cache_for(accounts);
        let rent = self.effective_rent(&sysvar_cache);

        for instruction in instructions.iter() {
            let this_result = self.process_instruction_chain_element(
                instruction,
                &composite_result.resulting_accounts,
                &fallback_accounts,
                &sysvar_cache,
                &rent,
            );

            composite_result.absorb(this_result);

            if composite_result.program_result.is_err() {
                break;
            }
        }

        composite_result
    }

    /// Process multiple instructions using a single shared transaction context.
    ///
    /// When a transaction fee `payer` is not provided, the message is compiled
    /// without one, so accounts only get the signer and writable flags their
    /// instructions give them.
    ///
    /// This API is the closest Mollusk offers to a transaction. All
    /// instructions are processed in the same message using the same
    /// transaction context. The result is atomic, meaning resulting accounts
    /// only reflect the end state of the entire instruction set if all are
    /// successful. Upon any error, the execution is returned immediately.
    ///
    /// The returned result is a `TransactionResult`, containing:
    ///
    /// * `compute_units_consumed`: The total compute units consumed across all
    ///   instructions.
    /// * `execution_time`: The total execution time across all instructions.
    /// * `program_result`: The result code of the last program's execution and
    ///   its index.
    /// * `resulting_accounts`: The resulting accounts after all instructions.
    pub fn process_transaction_instructions(
        &self,
        instructions: &[Instruction],
        accounts: &[(Pubkey, Account)],
        payer: Option<&Pubkey>,
    ) -> TransactionResult {
        let fallback_accounts =
            self.get_account_fallbacks(instructions.iter().map(|ix| &ix.program_id), accounts);

        let (sanitized_message, transaction_accounts) =
            crate::compile_accounts::compile_accounts_with_payer(
                instructions,
                accounts.iter(),
                &fallback_accounts,
                payer,
            );

        let sysvar_cache = self.sysvar_cache_for(accounts);
        let rent = self.effective_rent(&sysvar_cache);
        let mut transaction_context =
            self.create_transaction_context(transaction_accounts, instructions.len(), rent.clone());

        let message_result = self.process_transaction_message(
            &sanitized_message,
            &mut transaction_context,
            &sysvar_cache,
        );

        let (resulting_accounts, rent_result) = self.resulting_accounts(
            &transaction_context,
            accounts,
            &rent,
            message_result.raw_result.is_ok(),
        );

        let raw_result = message_result.raw_result;

        let program_result = match (
            MessageResult::extract_txn_program_result(&raw_result),
            rent_result,
        ) {
            (TransactionProgramResult::Success, Err(err)) => {
                TransactionProgramResult::TransactionError(err)
            }
            (program_result, _) => program_result,
        };

        TransactionResult {
            compute_units_consumed: message_result.compute_units_consumed,
            execution_time: message_result.execution_time,
            program_result,
            raw_result,
            return_data: message_result.return_data,
            resulting_accounts,
            #[cfg(feature = "inner-instructions")]
            inner_instructions: message_result.inner_instructions,
            #[cfg(feature = "inner-instructions")]
            message: message_result.message,
            #[cfg(feature = "cpi-compute-units")]
            cpi_compute_units: message_result.cpi_compute_units,
        }
    }

    /// Process an instruction using the minified Solana Virtual Machine (SVM)
    /// environment, then perform checks on the result. Panics if any checks
    /// fail.
    ///
    /// For `fuzz` feature only:
    ///
    /// If the `EJECT_FUZZ_FIXTURES` environment variable is set, this function
    /// will convert the provided test to a fuzz fixture and write it to the
    /// provided directory.
    ///
    /// ```ignore
    /// EJECT_FUZZ_FIXTURES="./fuzz-fixtures" cargo test-sbf ...
    /// ```
    ///
    /// You can also provide `EJECT_FUZZ_FIXTURES_JSON` to write the fixture in
    /// JSON format.
    ///
    /// The `fuzz-fd` feature works the same way, but the variables require
    /// the `_FD` suffix, in case both features are active together
    /// (ie. `EJECT_FUZZ_FIXTURES_FD`). This will generate Firedancer fuzzing
    /// fixtures, which are structured a bit differently than Mollusk's own
    /// protobuf layouts.
    pub fn process_and_validate_instruction(
        &self,
        instruction: &Instruction,
        accounts: &[(Pubkey, Account)],
        checks: &[Check],
    ) -> InstructionResult {
        let result = self.process_instruction(instruction, accounts);
        result.run_checks(checks, &self.config);
        result
    }

    /// Process a chain of instructions using the minified Solana Virtual
    /// Machine (SVM) environment, then perform checks on the result.
    /// Panics if any checks fail.
    ///
    /// ### Instructions Sysvar Limitations
    ///
    /// The instructions sysvar will only reflect the current instruction
    /// for each instruction in the chain. Instruction chains are semantically
    /// just chained invocations of `Self::process_instruction`, so each
    /// invocation gets its own transaction context.
    ///
    /// If you need to use the instructions sysvar over multiple instructions,
    /// use `Self::process_and_validate_transaction_instructions`.
    ///
    /// ### Fuzz Fixtures
    ///
    /// For `fuzz` feature only:
    ///
    /// Similar to `process_and_validate_instruction`, if the
    /// `EJECT_FUZZ_FIXTURES` environment variable is set, this function will
    /// convert the provided test to a set of fuzz fixtures - each of which
    /// corresponds to a single instruction in the chain - and write them to
    /// the provided directory.
    ///
    /// ```ignore
    /// EJECT_FUZZ_FIXTURES="./fuzz-fixtures" cargo test-sbf ...
    /// ```
    ///
    /// You can also provide `EJECT_FUZZ_FIXTURES_JSON` to write the fixture in
    /// JSON format.
    ///
    /// The `fuzz-fd` feature works the same way, but the variables require
    /// the `_FD` suffix, in case both features are active together
    /// (ie. `EJECT_FUZZ_FIXTURES_FD`). This will generate Firedancer fuzzing
    /// fixtures, which are structured a bit differently than Mollusk's own
    /// protobuf layouts.
    ///
    /// Note: Unlike `process_and_validate_transaction_instructions`, this
    /// creates a new transaction context for each instruction, bypassing any
    /// transaction-level restrictions and treating each instruction in the
    /// chain as its own standalone invocation. However, account changes are
    /// persisted between invocations.
    pub fn process_and_validate_instruction_chain(
        &self,
        instructions: &[(&Instruction, &[Check])],
        accounts: &[(Pubkey, Account)],
    ) -> InstructionResult {
        let mut composite_result = InstructionResult {
            resulting_accounts: accounts.to_vec(),
            ..Default::default()
        };

        let fallback_accounts =
            self.get_account_fallbacks(instructions.iter().map(|(ix, _)| &ix.program_id), accounts);

        let sysvar_cache = self.sysvar_cache_for(accounts);
        let rent = self.effective_rent(&sysvar_cache);

        for (instruction, checks) in instructions.iter() {
            let this_result = self.process_instruction_chain_element(
                instruction,
                &composite_result.resulting_accounts,
                &fallback_accounts,
                &sysvar_cache,
                &rent,
            );

            this_result.run_checks(checks, &self.config);

            composite_result.absorb(this_result);

            if composite_result.program_result.is_err() {
                break;
            }
        }

        composite_result
    }

    /// Process multiple instructions using a single shared transaction context,
    /// then perform checks on the result. Panics if any checks fail.
    ///
    /// When a transaction fee `payer` is not provided, the message is compiled
    /// without one, so accounts only get the signer and writable flags their
    /// instructions give them.
    ///
    /// This API is the closest Mollusk offers to a transaction. All
    /// instructions are processed in the same message using the same
    /// transaction context. The result is atomic, meaning resulting accounts
    /// only reflect the end state of the entire instruction set if all are
    /// successful. Upon any error, the execution is returned immediately.
    ///
    /// The returned result is a `TransactionResult`, containing:
    ///
    /// * `compute_units_consumed`: The total compute units consumed across all
    ///   instructions.
    /// * `execution_time`: The total execution time across all instructions.
    /// * `program_result`: The result code of the last program's execution and
    ///   its index.
    /// * `resulting_accounts`: The resulting accounts after all instructions.
    pub fn process_and_validate_transaction_instructions(
        &self,
        instructions: &[Instruction],
        accounts: &[(Pubkey, Account)],
        checks: &[Check],
        payer: Option<&Pubkey>,
    ) -> TransactionResult {
        let result = self.process_transaction_instructions(instructions, accounts, payer);
        result.run_checks(checks, &self.config);
        result
    }

    #[cfg(feature = "fuzz")]
    /// Process a fuzz fixture using the minified Solana Virtual Machine (SVM)
    /// environment.
    ///
    /// Fixtures provide an API to `decode` a raw blob, as well as read
    /// fixtures from files. Those fixtures can then be provided to this
    /// function to process them and get a Mollusk result.
    ///
    /// Note: This is a mutable method on `Mollusk`, since loading a fixture
    /// into the test environment will alter `Mollusk` values, such as compute
    /// budget and sysvars. However, the program cache remains unchanged.
    ///
    /// Therefore, developers can provision a `Mollusk` instance, set up their
    /// desired program cache, and then run a series of fixtures against that
    /// `Mollusk` instance (and cache).
    pub fn process_fixture(
        &mut self,
        fixture: &mollusk_svm_fuzz_fixture::Fixture,
    ) -> InstructionResult {
        let fuzz::mollusk::ParsedFixtureContext {
            accounts,
            compute_budget,
            feature_set,
            instruction,
            sysvars,
        } = fuzz::mollusk::parse_fixture_context(&fixture.input);
        self.set_compute_budget_and_feature_set(compute_budget, feature_set);
        *self.sysvars_mut() = sysvars;
        self.process_instruction(&instruction, &accounts)
    }

    #[cfg(feature = "fuzz")]
    /// Process a fuzz fixture using the minified Solana Virtual Machine (SVM)
    /// environment and compare the result against the fixture's effects.
    ///
    /// Fixtures provide an API to `decode` a raw blob, as well as read
    /// fixtures from files. Those fixtures can then be provided to this
    /// function to process them and get a Mollusk result.
    ///
    ///
    /// Note: This is a mutable method on `Mollusk`, since loading a fixture
    /// into the test environment will alter `Mollusk` values, such as compute
    /// budget and sysvars. However, the program cache remains unchanged.
    ///
    /// Therefore, developers can provision a `Mollusk` instance, set up their
    /// desired program cache, and then run a series of fixtures against that
    /// `Mollusk` instance (and cache).
    pub fn process_and_validate_fixture(
        &mut self,
        fixture: &mollusk_svm_fuzz_fixture::Fixture,
    ) -> InstructionResult {
        let result = self.process_fixture(fixture);
        InstructionResult::from(&fixture.output).compare_with_config(
            &result,
            &Compare::everything(),
            &self.config,
        );
        result
    }

    #[cfg(feature = "fuzz")]
    /// a specific set of checks.
    ///
    /// This is useful for when you may not want to compare the entire effects,
    /// such as omitting comparisons of compute units consumed.
    /// Process a fuzz fixture using the minified Solana Virtual Machine (SVM)
    /// environment and compare the result against the fixture's effects using
    /// a specific set of checks.
    ///
    /// This is useful for when you may not want to compare the entire effects,
    /// such as omitting comparisons of compute units consumed.
    ///
    /// Fixtures provide an API to `decode` a raw blob, as well as read
    /// fixtures from files. Those fixtures can then be provided to this
    /// function to process them and get a Mollusk result.
    ///
    ///
    /// Note: This is a mutable method on `Mollusk`, since loading a fixture
    /// into the test environment will alter `Mollusk` values, such as compute
    /// budget and sysvars. However, the program cache remains unchanged.
    ///
    /// Therefore, developers can provision a `Mollusk` instance, set up their
    /// desired program cache, and then run a series of fixtures against that
    /// `Mollusk` instance (and cache).
    ///
    /// Note: To compare the result against the entire fixture effects, pass
    /// `&Compare::everything()` for `checks`.
    pub fn process_and_partially_validate_fixture(
        &mut self,
        fixture: &mollusk_svm_fuzz_fixture::Fixture,
        checks: &[Compare],
    ) -> InstructionResult {
        let result = self.process_fixture(fixture);
        let expected = InstructionResult::from(&fixture.output);
        expected.compare_with_config(&result, checks, &self.config);
        result
    }

    #[cfg(feature = "fuzz-fd")]
    /// Process a Firedancer fuzz fixture using the minified Solana Virtual
    /// Machine (SVM) environment.
    ///
    /// Fixtures provide an API to `decode` a raw blob, as well as read
    /// fixtures from files. Those fixtures can then be provided to this
    /// function to process them and get a Mollusk result.
    ///
    /// Note: This is a mutable method on `Mollusk`, since loading a fixture
    /// into the test environment will alter `Mollusk` values, such as compute
    /// budget and sysvars. However, the program cache remains unchanged.
    ///
    /// Therefore, developers can provision a `Mollusk` instance, set up their
    /// desired program cache, and then run a series of fixtures against that
    /// `Mollusk` instance (and cache).
    pub fn process_firedancer_fixture(
        &mut self,
        fixture: &mollusk_svm_fuzz_fixture_firedancer::Fixture,
    ) -> InstructionResult {
        let fuzz::firedancer::ParsedFixtureContext {
            accounts,
            compute_budget,
            feature_set,
            instruction,
            slot,
        } = fuzz::firedancer::parse_fixture_context(&fixture.input);
        self.set_compute_budget_and_feature_set(compute_budget, feature_set);
        self.slot = slot;
        self.process_instruction(&instruction, &accounts)
    }

    #[cfg(feature = "fuzz-fd")]
    /// Process a Firedancer fuzz fixture using the minified Solana Virtual
    /// Machine (SVM) environment and compare the result against the
    /// fixture's effects.
    ///
    /// Fixtures provide an API to `decode` a raw blob, as well as read
    /// fixtures from files. Those fixtures can then be provided to this
    /// function to process them and get a Mollusk result.
    ///
    ///
    /// Note: This is a mutable method on `Mollusk`, since loading a fixture
    /// into the test environment will alter `Mollusk` values, such as compute
    /// budget and sysvars. However, the program cache remains unchanged.
    ///
    /// Therefore, developers can provision a `Mollusk` instance, set up their
    /// desired program cache, and then run a series of fixtures against that
    /// `Mollusk` instance (and cache).
    pub fn process_and_validate_firedancer_fixture(
        &mut self,
        fixture: &mollusk_svm_fuzz_fixture_firedancer::Fixture,
    ) -> InstructionResult {
        let fuzz::firedancer::ParsedFixtureContext {
            accounts,
            compute_budget,
            feature_set,
            instruction,
            slot,
        } = fuzz::firedancer::parse_fixture_context(&fixture.input);
        self.set_compute_budget_and_feature_set(compute_budget, feature_set);
        self.slot = slot;

        let result = self.process_instruction(&instruction, &accounts);
        let expected_result = fuzz::firedancer::parse_fixture_effects(
            &accounts,
            self.compute_budget.compute_unit_limit,
            &fixture.output,
        );

        expected_result.compare_with_config(&result, &Compare::everything(), &self.config);
        result
    }

    #[cfg(feature = "fuzz-fd")]
    /// Process a Firedancer fuzz fixture using the minified Solana Virtual
    /// Machine (SVM) environment and compare the result against the
    /// fixture's effects using a specific set of checks.
    ///
    /// This is useful for when you may not want to compare the entire effects,
    /// such as omitting comparisons of compute units consumed.
    ///
    /// Fixtures provide an API to `decode` a raw blob, as well as read
    /// fixtures from files. Those fixtures can then be provided to this
    /// function to process them and get a Mollusk result.
    ///
    ///
    /// Note: This is a mutable method on `Mollusk`, since loading a fixture
    /// into the test environment will alter `Mollusk` values, such as compute
    /// budget and sysvars. However, the program cache remains unchanged.
    ///
    /// Therefore, developers can provision a `Mollusk` instance, set up their
    /// desired program cache, and then run a series of fixtures against that
    /// `Mollusk` instance (and cache).
    ///
    /// Note: To compare the result against the entire fixture effects, pass
    /// `&Compare::everything()` for `checks`.
    pub fn process_and_partially_validate_firedancer_fixture(
        &mut self,
        fixture: &mollusk_svm_fuzz_fixture_firedancer::Fixture,
        checks: &[Compare],
    ) -> InstructionResult {
        let fuzz::firedancer::ParsedFixtureContext {
            accounts,
            compute_budget,
            feature_set,
            instruction,
            slot,
        } = fuzz::firedancer::parse_fixture_context(&fixture.input);
        self.set_compute_budget_and_feature_set(compute_budget, feature_set);
        self.slot = slot;

        let result = self.process_instruction(&instruction, &accounts);
        let expected = fuzz::firedancer::parse_fixture_effects(
            &accounts,
            self.compute_budget.compute_unit_limit,
            &fixture.output,
        );

        expected.compare_with_config(&result, checks, &self.config);
        result
    }

    /// Convert this `Mollusk` instance into a `MolluskContext` for stateful
    /// testing.
    ///
    /// Creates a context wrapper that manages persistent state between
    /// instruction executions, starting with the provided account store.
    ///
    /// See [`MolluskContext`] for more details on how to use it.
    pub fn with_context<AS: AccountStore>(self, mut account_store: AS) -> MolluskContext<AS> {
        // For convenience, load all program accounts into the account store,
        // but only if they don't exist.
        self.program_cache
            .get_all_keyed_program_accounts()
            .into_iter()
            .for_each(|(pubkey, account)| {
                if account_store.get_account(&pubkey).is_none() {
                    account_store.store_account(pubkey, account);
                }
            });
        MolluskContext {
            mollusk: self,
            account_store: Rc::new(RefCell::new(account_store)),
            hydrate_store: true, // <-- Default
        }
    }
}

/// A stateful wrapper around `Mollusk` that provides additional context and
/// convenience features for testing programs.
///
/// `MolluskContext` maintains persistent state between instruction executions,
/// starting with an account store that automatically manages account
/// lifecycles. This makes it ideal for complex testing scenarios involving
/// multiple instructions, instruction chains, and stateful program
/// interactions.
///
/// Note: Account state is only persisted if the instruction execution
/// was successful. If an instruction fails, the account state will not
/// be updated.
///
/// The API is functionally identical to `Mollusk` but with enhanced state
/// management and a streamlined interface. Namely, the input `accounts` slice
/// is no longer required, and the returned result does not contain a
/// `resulting_accounts` field.
pub struct MolluskContext<AS: AccountStore> {
    pub mollusk: Mollusk,
    pub account_store: Rc<RefCell<AS>>,
    pub hydrate_store: bool,
}

impl<AS: AccountStore> MolluskContext<AS> {
    fn load_accounts_for_instructions<'a>(
        &self,
        instructions: impl Iterator<Item = &'a Instruction>,
    ) -> Vec<(Pubkey, Account)> {
        let mut accounts = Vec::new();

        // If hydration is enabled, add sysvars and program accounts regardless
        // of whether or not they exist already.
        if self.hydrate_store {
            self.mollusk
                .program_cache
                .get_all_keyed_program_accounts()
                .into_iter()
                .chain(self.mollusk.sysvars.get_all_keyed_sysvar_accounts())
                .for_each(|(pubkey, account)| {
                    accounts.push((pubkey, account));
                });
        }

        // Regardless of hydration, only add an account if the caller hasn't
        // already loaded it into the store.
        let mut seen = HashSet::new();
        let store = self.account_store.borrow();
        instructions.for_each(|instruction| {
            instruction
                .accounts
                .iter()
                .for_each(|AccountMeta { pubkey, .. }| {
                    if seen.insert(*pubkey) && pubkey != &solana_instructions_sysvar::id() {
                        // First try to load theirs, then see if it's a sysvar,
                        // then see if it's a cached program, then apply the
                        // default.
                        let account = store.get_account(pubkey).unwrap_or_else(|| {
                            self.mollusk
                                .sysvars
                                .maybe_create_sysvar_account(pubkey)
                                .unwrap_or_else(|| {
                                    self.mollusk
                                        .program_cache
                                        .maybe_create_program_account(pubkey)
                                        .unwrap_or_else(|| store.default_account(pubkey))
                                })
                        });
                        accounts.push((*pubkey, account));
                    }
                });
        });
        accounts
    }

    fn consume_mollusk_result(&self, result: &InstructionResult) {
        if result.program_result.is_ok() {
            // Only store resulting accounts if the result was success.
            let mut store = self.account_store.borrow_mut();
            for (pubkey, account) in result.resulting_accounts.iter() {
                store.store_account(*pubkey, account.clone());
            }
        }
    }

    fn consume_transaction_result(&self, result: &TransactionResult) {
        if result.program_result.is_ok() {
            let mut store = self.account_store.borrow_mut();
            for (pubkey, account) in result.resulting_accounts.iter() {
                store.store_account(*pubkey, account.clone());
            }
        }
    }

    /// Process an instruction using the minified Solana Virtual Machine (SVM)
    /// environment. Simply returns the result.
    pub fn process_instruction(&self, instruction: &Instruction) -> InstructionResult {
        let accounts = self.load_accounts_for_instructions(once(instruction));
        let result = self.mollusk.process_instruction(instruction, &accounts);
        self.consume_mollusk_result(&result);
        result
    }

    /// Process a chain of instructions using the minified Solana Virtual
    /// Machine (SVM) environment.
    pub fn process_instruction_chain(&self, instructions: &[Instruction]) -> InstructionResult {
        let accounts = self.load_accounts_for_instructions(instructions.iter());
        let result = self
            .mollusk
            .process_instruction_chain(instructions, &accounts);
        self.consume_mollusk_result(&result);
        result
    }

    /// Process an instruction using the minified Solana Virtual Machine (SVM)
    /// environment, then perform checks on the result.
    pub fn process_and_validate_instruction(
        &self,
        instruction: &Instruction,
        checks: &[Check],
    ) -> InstructionResult {
        let accounts = self.load_accounts_for_instructions(once(instruction));
        let result = self
            .mollusk
            .process_and_validate_instruction(instruction, &accounts, checks);
        self.consume_mollusk_result(&result);
        result
    }

    /// Process a chain of instructions using the minified Solana Virtual
    /// Machine (SVM) environment, then perform checks on the result.
    pub fn process_and_validate_instruction_chain(
        &self,
        instructions: &[(&Instruction, &[Check])],
    ) -> InstructionResult {
        let accounts = self.load_accounts_for_instructions(
            instructions.iter().map(|(instruction, _)| *instruction),
        );
        let result = self
            .mollusk
            .process_and_validate_instruction_chain(instructions, &accounts);
        self.consume_mollusk_result(&result);
        result
    }

    /// Process multiple instructions as a single transaction using the
    /// minified Solana Virtual Machine (SVM) environment, simply
    /// returning the result as `TransactionResult`.
    ///
    /// Unlike `process_instruction_chain`, this compiles all instructions
    /// into one transaction message and processes in one SVM invocation.
    pub fn process_transaction_instructions(
        &self,
        instructions: &[Instruction],
        payer: Option<&Pubkey>,
    ) -> TransactionResult {
        let accounts = self.load_accounts_for_instructions(instructions.iter());
        let result = self
            .mollusk
            .process_transaction_instructions(instructions, &accounts, payer);
        self.consume_transaction_result(&result);
        result
    }

    /// Process multiple instructions as a single transaction using the
    /// minified Solana Virtual Machine (SVM) environment, then perform
    /// checks on the result.
    pub fn process_and_validate_transaction_instructions(
        &self,
        instructions: &[Instruction],
        checks: &[Check],
        payer: Option<&Pubkey>,
    ) -> TransactionResult {
        let accounts = self.load_accounts_for_instructions(instructions.iter());
        let result = self.mollusk.process_and_validate_transaction_instructions(
            instructions,
            &accounts,
            checks,
            payer,
        );
        self.consume_transaction_result(&result);
        result
    }
}
