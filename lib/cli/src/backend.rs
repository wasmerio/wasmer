//! Common module with common used structures across different
//! commands.

// NOTE: A lot of this code depends on feature flags.
// To not go crazy with annotations, some lints are disabled for the whole
// module.
#![allow(dead_code, unused_imports, unused_variables)]

use std::num::NonZero;
use std::string::ToString;
use std::sync::Arc;
use std::{
    path::{Path, PathBuf},
    str::FromStr,
};

use anyhow::{Context, Result, bail};
#[cfg(feature = "sys")]
use wasmer::sys::*;
use wasmer::*;
use wasmer_types::{Features, target::Target};

#[cfg(feature = "compiler")]
use wasmer_compiler::{CompilerConfig, Debugger};

use wasmer::Engine;

/// The file that remembers the features of a module:
/// `<cache dir>/features/v1-<wasmer version>/<sha256 of the module>.txt`.
/// The version of Wasmer is in the folder name, so a later release never reads an answer that
/// an earlier release gave.
fn features_file(cache_dir: &Path, wasm_bytes: &[u8]) -> PathBuf {
    cache_dir
        .join("features")
        .join(concat!("v1-", env!("CARGO_PKG_VERSION")))
        .join(format!("{}.txt", wasmer_types::ModuleHash::new(wasm_bytes)))
}

fn features_to_text(features: &Features) -> String {
    let Features {
        threads,
        reference_types,
        simd,
        bulk_memory,
        multi_value,
        tail_call,
        module_linking,
        multi_memory,
        _memory64,
        exceptions,
        relaxed_simd,
        extended_const,
        wide_arithmetic,
    } = features;
    [
        threads,
        reference_types,
        simd,
        bulk_memory,
        multi_value,
        tail_call,
        module_linking,
        multi_memory,
        _memory64,
        exceptions,
        relaxed_simd,
        extended_const,
        wide_arithmetic,
    ]
    .into_iter()
    .map(|enabled| if *enabled { '1' } else { '0' })
    .collect()
}

fn features_from_text(text: &str) -> Option<Features> {
    let text = text.trim();
    if text.len() != 13 || !text.chars().all(|c| c == '0' || c == '1') {
        return None;
    }
    let mut flags = text.chars().map(|c| c == '1');
    let mut next = || flags.next().unwrap_or(false);
    Some(Features {
        threads: next(),
        reference_types: next(),
        simd: next(),
        bulk_memory: next(),
        multi_value: next(),
        tail_call: next(),
        module_linking: next(),
        multi_memory: next(),
        _memory64: next(),
        exceptions: next(),
        relaxed_simd: next(),
        extended_const: next(),
        wide_arithmetic: next(),
    })
}

/// Reads a features file. Only a regular file is read, and at most 64 bytes of it. The check is
/// made on the open file, so a link that is changed in between does not matter.
fn read_features_file(file: &Path) -> Option<Features> {
    use std::io::Read;

    let file = std::fs::File::open(file).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    file.take(64).read_to_string(&mut text).ok()?;
    features_from_text(&text)
}

/// Writes a features file under a random name that only this process can read, and then renames
/// it. A second process never reads half a file, and a link at a guessed name is never followed.
fn write_features_file(file: &Path, features: &Features) -> std::io::Result<()> {
    use std::io::Write;

    let dir = file
        .parent()
        .ok_or_else(|| std::io::Error::other("the features file has no folder"))?;
    std::fs::create_dir_all(dir)?;
    let mut temporary = tempfile::NamedTempFile::new_in(dir)?;
    temporary.write_all(features_to_text(features).as_bytes())?;
    temporary.persist(file).map_err(|err| err.error)?;
    Ok(())
}

/// `Features::detect_from_wasm` validates the whole module, twice. For a large module this takes
/// seconds on every start. A module that was seen before keeps its features in a file named by
/// its hash in the given cache dir. A missing or malformed file means that the features are
/// detected again. Without a cache dir nothing is remembered.
fn detect_features_remembered(
    wasm_bytes: &[u8],
    cache_dir: Option<&Path>,
) -> Result<Features, wasmparser::BinaryReaderError> {
    let Some(cache_dir) = cache_dir else {
        return Features::detect_from_wasm(wasm_bytes);
    };
    let file = features_file(cache_dir, wasm_bytes);
    if let Some(features) = read_features_file(&file) {
        return Ok(features);
    }
    let features = Features::detect_from_wasm(wasm_bytes)?;
    // A failed write is ignored: the next start detects the features again.
    let _ = write_features_file(&file, &features);
    Ok(features)
}

#[derive(Debug, clap::Parser, Clone, Default)]
/// The WebAssembly features that can be passed through the
/// Command Line args.
pub struct WasmFeatures {
    /// Enable support for the SIMD proposal.
    #[clap(long = "enable-simd")]
    pub simd: bool,

    /// Disable support for the threads proposal.
    #[clap(long = "disable-threads")]
    pub disable_threads: bool,

    /// Deprecated, threads are enabled by default.
    #[clap(long = "enable-threads")]
    pub _threads: bool,

    /// Enable support for the reference types proposal.
    #[clap(long = "enable-reference-types")]
    pub reference_types: bool,

    /// Enable support for the multi-value proposal. Singlepass support for multi-value is
    /// experimental and does not include integration with host functions returning multiple values.
    #[clap(long = "enable-multi-value")]
    pub multi_value: bool,

    /// Enable support for the bulk memory proposal.
    #[clap(long = "enable-bulk-memory")]
    pub bulk_memory: bool,

    /// Enable support for the tail call proposal.
    #[clap(long = "enable-tail-call")]
    pub tail_call: bool,

    /// Enable support for the module linking proposal.
    #[clap(long = "enable-module-linking")]
    pub module_linking: bool,

    /// Deprecated, multi memory is enabled by default.
    #[clap(long = "enable-multi-memory")]
    pub _multi_memory: bool,

    /// Unsupported feature.
    #[clap(long = "enable-memory64", hide = true)]
    pub memory64: bool,

    /// Enable support for the exceptions proposal.
    #[clap(long = "enable-exceptions")]
    pub exceptions: bool,

    /// Enable support for the relaxed SIMD proposal.
    #[clap(long = "enable-relaxed-simd")]
    pub relaxed_simd: bool,

    /// Enable support for the extended constant expressions proposal.
    #[clap(long = "enable-extended-const")]
    pub extended_const: bool,

    /// Enable support for the wide arithmetic proposal.
    #[clap(long = "wide-arithmetic")]
    pub wide_arithmetic: bool,

    /// Enable support for all pre-standard proposals.
    #[clap(long = "enable-all")]
    pub all: bool,
}

#[derive(Debug, Clone, clap::Parser, Default)]
/// The compiler options
pub struct RuntimeOptions {
    /// Use Singlepass compiler.
    #[cfg(feature = "singlepass")]
    #[clap(short, long, conflicts_with_all = &Vec::<&str>::from_iter([
        #[cfg(feature = "llvm")]
        "llvm", 
        #[cfg(feature = "v8")]
        "v8", 
        #[cfg(feature = "cranelift")]
        "cranelift",         
    ]))]
    singlepass: bool,

    /// Use Cranelift compiler.
    #[cfg(feature = "cranelift")]
    #[clap(short, long, conflicts_with_all = &Vec::<&str>::from_iter([
        #[cfg(feature = "llvm")]
        "llvm", 
        #[cfg(feature = "v8")]
        "v8", 
        #[cfg(feature = "singlepass")]
        "singlepass", 
    ]))]
    cranelift: bool,

    /// Use LLVM compiler.
    #[cfg(feature = "llvm")]
    #[clap(short, long, conflicts_with_all = &Vec::<&str>::from_iter([
        #[cfg(feature = "cranelift")]
        "cranelift", 
        #[cfg(feature = "v8")]
        "v8", 
        #[cfg(feature = "singlepass")]
        "singlepass", 
    ]))]
    llvm: bool,

    /// Use the V8 runtime.
    #[cfg(feature = "v8")]
    #[clap(long, conflicts_with_all = &Vec::<&str>::from_iter([
        #[cfg(feature = "cranelift")]
        "cranelift", 
        #[cfg(feature = "llvm")]
        "llvm", 
        #[cfg(feature = "singlepass")]
        "singlepass", 
    ]))]
    v8: bool,

    /// Use the experimental artifact format.
    #[clap(long = "experimental-artifact")]
    experimental_artifact: bool,

    /// Enable compiler internal verification.
    ///
    /// Available for Cranelift (enabled always for LLVM).
    #[clap(long)]
    enable_verifier: bool,

    /// Debug directory, where IR and object files will be written to.
    ///
    /// Available for Cranelift, LLVM and Singlepass.
    #[clap(long, alias = "llvm-debug-dir")]
    pub(crate) compiler_debug_dir: Option<PathBuf>,

    /// Enable a profiler.
    ///
    /// Available for Cranelift, LLVM and Singlepass.
    #[clap(long, value_enum)]
    profiler: Option<Profiler>,

    /// Deprecated option as m0 optimization always play role if we use a static memory
    #[cfg(feature = "llvm")]
    #[clap(long, hide = true)]
    _enable_pass_params_opt: bool,

    /// For the LLVM compiler, disable passing the pointer to the first memory as a hidden argument.
    #[cfg(feature = "llvm")]
    #[clap(long)]
    disable_m0_pass_param_opt: bool,

    /// Sets the number of threads used to compile the input module(s).
    #[clap(long, alias = "llvm-num-threads")]
    compiler_threads: Option<NonZero<usize>>,

    /// Enable NaN canonicalization during compilation to produce deterministic
    /// canonical quiet NaNs (QNaNs) across architectures.
    #[clap(long = "enable-nan-canonicalization")]
    enable_nan_canonicalization: bool,

    /// Disable LLVM non-volatile memory operations.
    ///
    /// Available for LLVM.
    #[cfg(feature = "llvm")]
    #[clap(long = "disable-non-volatile-memops")]
    disable_non_volatile_memops: bool,

    /// Allow unaligned memory accesses.
    ///
    /// This feature is experimental and currently supports only Cranelift scalar types
    /// and Singlepass on RISC-V for integral types.
    #[clap(long = "enable-experimental-unaligned-memory-accesses")]
    enable_experimental_unaligned_memory_accesses: bool,

    #[clap(flatten)]
    features: WasmFeatures,
}

#[derive(Clone, Debug)]
pub enum Profiler {
    /// Perfmap-based profilers.
    Perfmap,
    /// GDB command file.
    Gdb,
    /// LLDB command file.
    Lldb,
}

impl FromStr for Profiler {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "perfmap" => Ok(Self::Perfmap),
            "gdb" => Ok(Self::Gdb),
            "lldb" => Ok(Self::Lldb),
            _ => Err(anyhow::anyhow!("Unrecognized profiler: {s}")),
        }
    }
}

impl RuntimeOptions {
    fn validate_options(&self) -> Result<()> {
        if self.experimental_artifact && !cfg!(any(target_os = "linux", target_os = "macos")) {
            bail!("--experimental-artifact is only supported on Linux and macOS");
        }
        if !self.experimental_artifact {
            match self.profiler {
                Some(Profiler::Gdb) => {
                    bail!("The gdb profiler requires --experimental-artifact")
                }
                Some(Profiler::Lldb) => {
                    bail!("The lldb profiler requires --experimental-artifact")
                }
                _ => {}
            }
        }
        if self.features.memory64 {
            bail!("--enable-memory64 is unsupported");
        }
        Ok(())
    }

    pub fn get_available_backends(&self) -> Result<Vec<BackendType>> {
        // If a specific backend is explicitly requested, use it
        #[cfg(feature = "cranelift")]
        {
            if self.cranelift {
                return Ok(vec![BackendType::Cranelift]);
            }
        }

        #[cfg(feature = "llvm")]
        {
            if self.llvm {
                return Ok(vec![BackendType::LLVM]);
            }
        }

        #[cfg(feature = "singlepass")]
        {
            if self.singlepass {
                return Ok(vec![BackendType::Singlepass]);
            }
        }

        #[cfg(feature = "v8")]
        {
            if self.v8 {
                return Ok(vec![BackendType::V8]);
            }
        }

        Ok(BackendType::enabled())
    }

    /// Filter enabled backends based on required WebAssembly features
    pub fn filter_backends_by_features(
        backends: Vec<BackendType>,
        required_features: &Features,
        target: &Target,
    ) -> Vec<BackendType> {
        backends
            .into_iter()
            .filter(|backend| backend.supports_features(required_features, target))
            .collect()
    }

    pub fn get_store(&self) -> Result<Store> {
        let engine = self.get_engine(&Target::default())?;
        Ok(Store::new(engine))
    }

    pub fn get_engine(&self, target: &Target) -> Result<Engine> {
        let backends = self.get_available_backends()?;
        let backend = backends.first().context("no compiler backend enabled")?;
        backend.get_engine(target, self)
    }

    pub fn get_engine_for_module(
        &self,
        module_contents: &[u8],
        target: &Target,
        cache_dir: Option<&Path>,
    ) -> Result<Engine> {
        let required_features = self
            .detect_features_from_wasm(module_contents, cache_dir)
            .unwrap_or_default();

        self.get_engine_for_features(&required_features, target)
    }

    pub fn get_engine_for_features(
        &self,
        required_features: &Features,
        target: &Target,
    ) -> Result<Engine> {
        let backends = self.get_available_backends()?;
        let filtered_backends =
            Self::filter_backends_by_features(backends.clone(), required_features, target);

        if filtered_backends.is_empty() {
            let enabled_backends = BackendType::enabled();
            if backends.len() == 1 && enabled_backends.len() > 1 {
                // If the user has chosen an specific backend, we can suggest to use another one
                let filtered_backends =
                    Self::filter_backends_by_features(enabled_backends, required_features, target);
                let extra_text: String = if !filtered_backends.is_empty() {
                    format!(". You can use --{} instead", filtered_backends[0])
                } else {
                    "".to_string()
                };
                bail!(
                    "The {} backend does not support the required features for the Wasm module{}",
                    backends[0],
                    extra_text
                );
            } else {
                bail!(
                    "No backends support the required features for the Wasm module. Feel free to open an issue at https://github.com/wasmerio/wasmer/issues"
                );
            }
        }
        filtered_backends.first().unwrap().get_engine(target, self)
    }

    #[cfg(feature = "compiler")]
    /// Get the enabled Wasm features.
    pub fn get_features(&self, default_features: &Features) -> Result<Features> {
        if self.features.all {
            return Ok(Features::all());
        }

        let mut result = default_features.clone();
        if !self.features.disable_threads {
            result.threads(true);
        }
        if self.features.disable_threads {
            result.threads(false);
        }
        if self.features.multi_value {
            result.multi_value(true);
        }
        if self.features.simd {
            result.simd(true);
        }
        if self.features.bulk_memory {
            result.bulk_memory(true);
        }
        if self.features.reference_types {
            result.reference_types(true);
        }
        Ok(result)
    }

    #[cfg(feature = "compiler")]
    /// Get a copy of the default features with user-configured options
    pub fn get_configured_features(&self) -> Result<Features> {
        let features = Features::default();
        self.get_features(&features)
    }

    /// Detect features from a WebAssembly module binary. With a cache dir, the features of a
    /// module that was seen before are read from a file in that dir.
    pub fn detect_features_from_wasm(
        &self,
        wasm_bytes: &[u8],
        cache_dir: Option<&Path>,
    ) -> Result<Features, wasmparser::BinaryReaderError> {
        if self.features.all {
            return Ok(Features::all());
        }

        let mut features = detect_features_remembered(wasm_bytes, cache_dir)?;

        // Merge with user-configured features
        if !self.features.disable_threads {
            features.threads(true);
        }
        if self.features.reference_types {
            features.reference_types(true);
        }
        if self.features.simd {
            features.simd(true);
        }
        if self.features.bulk_memory {
            features.bulk_memory(true);
        }
        if self.features.multi_value {
            features.multi_value(true);
        }
        if self.features.tail_call {
            features.tail_call(true);
        }
        if self.features.module_linking {
            features.module_linking(true);
        }
        if self.features.exceptions {
            features.exceptions(true);
        }

        Ok(features)
    }

    #[cfg(feature = "compiler")]
    pub fn get_sys_compiler_engine_for_target(
        &self,
        target: Target,
    ) -> std::result::Result<Engine, anyhow::Error> {
        let backends = self.get_available_backends()?;
        let compiler_config = self.get_sys_compiler_config(backends.first().unwrap())?;
        let default_features = compiler_config.default_features_for_target(&target);
        let features = self.get_features(&default_features)?;
        Ok(wasmer_compiler::EngineBuilder::new(compiler_config)
            .set_features(Some(features))
            .set_target(Some(target))
            .engine()
            .into())
    }

    #[allow(unused_variables)]
    #[cfg(feature = "compiler")]
    pub(crate) fn get_sys_compiler_config(
        &self,
        rt: &BackendType,
    ) -> Result<Box<dyn CompilerConfig>> {
        self.validate_options()?;
        let compiler_config: Box<dyn CompilerConfig> = match rt {
            BackendType::Headless => bail!("The headless engine can't be chosen"),
            #[cfg(feature = "singlepass")]
            BackendType::Singlepass => {
                let mut config = wasmer_compiler_singlepass::Singlepass::new();
                if self.enable_experimental_unaligned_memory_accesses {
                    config.allow_experimental_unaligned_memory_accesses(true);
                }
                if self.enable_nan_canonicalization {
                    config.canonicalize_nans(true);
                }
                if let Some(p) = &self.profiler {
                    match p {
                        Profiler::Perfmap => config.enable_perfmap(),
                        Profiler::Gdb => config.enable_debugger(Debugger::Gdb),
                        Profiler::Lldb => config.enable_debugger(Debugger::Lldb),
                    }
                }
                if let Some(mut debug_dir) = self.compiler_debug_dir.clone() {
                    use wasmer_compiler_singlepass::SinglepassCallbacks;

                    debug_dir.push("singlepass");
                    config.callbacks(Some(SinglepassCallbacks::new(debug_dir)?));
                }
                if let Some(num_threads) = self.compiler_threads {
                    config.num_threads(num_threads);
                }
                Box::new(config)
            }
            #[cfg(feature = "cranelift")]
            BackendType::Cranelift => {
                let mut config = wasmer_compiler_cranelift::Cranelift::new();
                if self.enable_experimental_unaligned_memory_accesses {
                    config.allow_experimental_unaligned_memory_accesses(true);
                }
                if self.enable_verifier {
                    config.enable_verifier();
                }
                if self.enable_nan_canonicalization {
                    config.canonicalize_nans(true);
                }
                if let Some(p) = &self.profiler {
                    match p {
                        Profiler::Perfmap => config.enable_perfmap(),
                        Profiler::Gdb => config.enable_debugger(Debugger::Gdb),
                        Profiler::Lldb => config.enable_debugger(Debugger::Lldb),
                    }
                }
                if let Some(mut debug_dir) = self.compiler_debug_dir.clone() {
                    use wasmer_compiler_cranelift::CraneliftCallbacks;

                    debug_dir.push("cranelift");
                    config.callbacks(Some(CraneliftCallbacks::new(debug_dir)?));
                }
                if let Some(num_threads) = self.compiler_threads {
                    config.num_threads(num_threads);
                }
                Box::new(config)
            }
            #[cfg(feature = "llvm")]
            BackendType::LLVM => {
                use wasmer_compiler_llvm::LLVMCallbacks;
                use wasmer_types::entity::EntityRef;
                let mut config = LLVM::new();
                if self.disable_m0_pass_param_opt {
                    config.enable_m0_pass_param(false);
                }
                if !self.disable_non_volatile_memops {
                    config.enable_non_volatile_memops();
                }
                config.enable_readonly_funcref_table();

                if let Some(num_threads) = self.compiler_threads {
                    config.num_threads(num_threads);
                }

                if let Some(mut debug_dir) = self.compiler_debug_dir.clone() {
                    debug_dir.push("llvm");
                    config.callbacks(Some(LLVMCallbacks::new(debug_dir)?));
                    config.verbose_asm(true);
                }
                if self.enable_nan_canonicalization {
                    config.canonicalize_nans(true);
                }
                if let Some(p) = &self.profiler {
                    match p {
                        Profiler::Perfmap => config.enable_perfmap(),
                        Profiler::Gdb => config.enable_debugger(Debugger::Gdb),
                        Profiler::Lldb => config.enable_debugger(Debugger::Lldb),
                    }
                }

                Box::new(config)
            }
            BackendType::V8 => unreachable!(),
            #[cfg(not(all(feature = "singlepass", feature = "cranelift", feature = "llvm")))]
            compiler => {
                bail!("The `{compiler}` compiler is not included in this binary.")
            }
        };

        #[allow(unreachable_code)]
        {
            let mut compiler_config = compiler_config;
            if self.experimental_artifact {
                compiler_config.experimental_artifact(true);
            }
            Ok(compiler_config)
        }
    }
}

/// The compiler used for the store
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[allow(clippy::upper_case_acronyms, dead_code)]
pub enum BackendType {
    /// Singlepass compiler
    Singlepass,

    /// Cranelift compiler
    Cranelift,

    /// LLVM compiler
    LLVM,

    /// V8 runtime
    V8,

    /// Headless compiler
    #[allow(dead_code)]
    Headless,
}

impl BackendType {
    /// Return all enabled compilers
    pub fn enabled() -> Vec<Self> {
        vec![
            #[cfg(feature = "cranelift")]
            Self::Cranelift,
            #[cfg(feature = "llvm")]
            Self::LLVM,
            #[cfg(feature = "singlepass")]
            Self::Singlepass,
            #[cfg(feature = "v8")]
            Self::V8,
        ]
    }

    /// Returns an engine for this backend type.
    /// We enable every feature the engine supports, since the same engine may later be used
    /// with a module that requires more features than the one used during engine detection.
    pub fn get_engine(&self, target: &Target, runtime_opts: &RuntimeOptions) -> Result<Engine> {
        runtime_opts.validate_options()?;
        match self {
            #[cfg(feature = "singlepass")]
            Self::Singlepass => {
                let mut config = wasmer_compiler_singlepass::Singlepass::new();
                if runtime_opts.experimental_artifact {
                    config.experimental_artifact(true);
                }
                if runtime_opts.enable_experimental_unaligned_memory_accesses {
                    config.allow_experimental_unaligned_memory_accesses(true);
                }
                let supported_features = config.supported_features_for_target(target);
                if runtime_opts.enable_nan_canonicalization {
                    config.canonicalize_nans(true);
                }
                if let Some(p) = &runtime_opts.profiler {
                    match p {
                        Profiler::Perfmap => config.enable_perfmap(),
                        Profiler::Gdb => config.enable_debugger(Debugger::Gdb),
                        Profiler::Lldb => config.enable_debugger(Debugger::Lldb),
                    }
                }
                if let Some(mut debug_dir) = runtime_opts.compiler_debug_dir.clone() {
                    use wasmer_compiler_singlepass::SinglepassCallbacks;

                    debug_dir.push("singlepass");
                    config.callbacks(Some(SinglepassCallbacks::new(debug_dir)?));
                }
                if let Some(num_threads) = runtime_opts.compiler_threads {
                    config.num_threads(num_threads);
                }
                let engine = wasmer_compiler::EngineBuilder::new(config)
                    .set_features(Some(supported_features))
                    .set_target(Some(target.clone()))
                    .engine()
                    .into();
                Ok(engine)
            }
            #[cfg(feature = "cranelift")]
            Self::Cranelift => {
                let mut config = wasmer_compiler_cranelift::Cranelift::new();
                if runtime_opts.experimental_artifact {
                    config.experimental_artifact(true);
                }
                if runtime_opts.enable_experimental_unaligned_memory_accesses {
                    config.allow_experimental_unaligned_memory_accesses(true);
                }
                let supported_features = config.supported_features_for_target(target);
                if runtime_opts.enable_verifier {
                    config.enable_verifier();
                }
                if runtime_opts.enable_nan_canonicalization {
                    config.canonicalize_nans(true);
                }
                if let Some(p) = &runtime_opts.profiler {
                    match p {
                        Profiler::Perfmap => config.enable_perfmap(),
                        Profiler::Gdb => config.enable_debugger(Debugger::Gdb),
                        Profiler::Lldb => config.enable_debugger(Debugger::Lldb),
                    }
                }
                if let Some(mut debug_dir) = runtime_opts.compiler_debug_dir.clone() {
                    use wasmer_compiler_cranelift::CraneliftCallbacks;

                    debug_dir.push("cranelift");
                    config.callbacks(Some(CraneliftCallbacks::new(debug_dir)?));
                }
                if let Some(num_threads) = runtime_opts.compiler_threads {
                    config.num_threads(num_threads);
                }
                let engine = wasmer_compiler::EngineBuilder::new(config)
                    .set_features(Some(supported_features))
                    .set_target(Some(target.clone()))
                    .engine()
                    .into();
                Ok(engine)
            }
            #[cfg(feature = "llvm")]
            Self::LLVM => {
                use wasmer_compiler_llvm::LLVMCallbacks;
                use wasmer_types::entity::EntityRef;

                let mut config = wasmer_compiler_llvm::LLVM::new();
                if runtime_opts.disable_m0_pass_param_opt {
                    config.enable_m0_pass_param(false);
                }
                if runtime_opts.experimental_artifact {
                    config.experimental_artifact(true);
                }
                if !runtime_opts.disable_non_volatile_memops {
                    config.enable_non_volatile_memops();
                }
                config.enable_readonly_funcref_table();

                let supported_features = config.supported_features_for_target(target);
                if let Some(mut debug_dir) = runtime_opts.compiler_debug_dir.clone() {
                    debug_dir.push("llvm");
                    config.callbacks(Some(LLVMCallbacks::new(debug_dir)?));
                    config.verbose_asm(true);
                }
                if runtime_opts.enable_nan_canonicalization {
                    config.canonicalize_nans(true);
                }

                if let Some(num_threads) = runtime_opts.compiler_threads {
                    config.num_threads(num_threads);
                }

                if let Some(p) = &runtime_opts.profiler {
                    match p {
                        Profiler::Perfmap => config.enable_perfmap(),
                        Profiler::Gdb => config.enable_debugger(Debugger::Gdb),
                        Profiler::Lldb => config.enable_debugger(Debugger::Lldb),
                    }
                }

                let engine = wasmer_compiler::EngineBuilder::new(config)
                    .set_features(Some(supported_features))
                    .set_target(Some(target.clone()))
                    .engine()
                    .into();
                Ok(engine)
            }
            #[cfg(feature = "v8")]
            Self::V8 => Ok(wasmer::v8::V8::new().into()),
            Self::Headless => bail!("Headless is not a valid runtime to instantiate directly"),
            #[allow(unreachable_patterns)]
            _ => bail!("Unsupported backend type"),
        }
    }

    /// Check if this backend supports all the required WebAssembly features
    #[allow(unreachable_code)]
    pub fn supports_features(&self, required_features: &Features, target: &Target) -> bool {
        // Map BackendType to the corresponding wasmer::BackendKind
        let backend_kind = match self {
            #[cfg(feature = "singlepass")]
            Self::Singlepass => wasmer::BackendKind::Singlepass,
            #[cfg(feature = "cranelift")]
            Self::Cranelift => wasmer::BackendKind::Cranelift,
            #[cfg(feature = "llvm")]
            Self::LLVM => wasmer::BackendKind::LLVM,
            #[cfg(feature = "v8")]
            Self::V8 => wasmer::BackendKind::V8,
            Self::Headless => return false, // Headless can't compile
            #[allow(unreachable_patterns)]
            _ => return false,
        };

        // Get the supported features from the backend
        let supported = wasmer::Engine::supported_features_for_backend(&backend_kind, target);

        // Check if the backend supports all required features
        if !supported.contains_features(required_features) {
            return false;
        }

        true
    }
}

impl From<&BackendType> for wasmer::BackendKind {
    fn from(backend_type: &BackendType) -> Self {
        match backend_type {
            #[cfg(feature = "singlepass")]
            BackendType::Singlepass => wasmer::BackendKind::Singlepass,
            #[cfg(feature = "cranelift")]
            BackendType::Cranelift => wasmer::BackendKind::Cranelift,
            #[cfg(feature = "llvm")]
            BackendType::LLVM => wasmer::BackendKind::LLVM,
            #[cfg(feature = "v8")]
            BackendType::V8 => wasmer::BackendKind::V8,
            _ => {
                #[cfg(feature = "sys")]
                {
                    wasmer::BackendKind::Headless
                }
                #[cfg(not(feature = "sys"))]
                {
                    unreachable!("No backend enabled!")
                }
            }
        }
    }
}

impl std::fmt::Display for BackendType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Singlepass => "singlepass",
                Self::Cranelift => "cranelift",
                Self::LLVM => "llvm",
                Self::V8 => "v8",
                Self::Headless => "headless",
            }
        )
    }
}

#[cfg(test)]
mod features_remembered_tests {
    use super::*;

    const EMPTY_MODULE: &[u8] = b"\0asm\x01\0\0\0";
    const ALL_ENABLED: &str = "1111111111111";

    #[test]
    fn the_text_of_features_reads_back() {
        for features in [Features::all(), Features::new(), Features::default()] {
            assert_eq!(
                features_from_text(&features_to_text(&features)),
                Some(features)
            );
        }
    }

    #[test]
    fn text_of_the_wrong_length_or_with_another_character_is_refused() {
        assert_eq!(features_from_text(""), None);
        assert_eq!(features_from_text("111111111111"), None);
        assert_eq!(features_from_text("11111111111111"), None);
        assert_eq!(features_from_text("111111111111x"), None);
        assert_eq!(features_from_text("11111111111 1"), None);
    }

    #[test]
    fn a_module_is_detected_once_and_then_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let file = features_file(dir.path(), EMPTY_MODULE);
        assert!(!file.exists());

        let detected = detect_features_remembered(EMPTY_MODULE, Some(dir.path())).unwrap();
        assert_eq!(detected, Features::detect_from_wasm(EMPTY_MODULE).unwrap());
        assert!(file.is_file());

        // The second call reads the file, so a changed file changes the answer.
        std::fs::write(&file, ALL_ENABLED).unwrap();
        let remembered = detect_features_remembered(EMPTY_MODULE, Some(dir.path())).unwrap();
        assert_eq!(remembered, features_from_text(ALL_ENABLED).unwrap());
    }

    #[test]
    fn a_folder_at_the_path_of_the_file_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let file = features_file(dir.path(), EMPTY_MODULE);
        std::fs::create_dir_all(&file).unwrap();

        let detected = detect_features_remembered(EMPTY_MODULE, Some(dir.path())).unwrap();

        assert_eq!(detected, Features::detect_from_wasm(EMPTY_MODULE).unwrap());
        assert!(file.is_dir());
    }

    #[test]
    fn a_file_that_is_too_long_is_ignored_and_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let file = features_file(dir.path(), EMPTY_MODULE);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "1".repeat(4096)).unwrap();

        let detected = detect_features_remembered(EMPTY_MODULE, Some(dir.path())).unwrap();

        assert_eq!(detected, Features::detect_from_wasm(EMPTY_MODULE).unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap().len(), 13);
    }
}
