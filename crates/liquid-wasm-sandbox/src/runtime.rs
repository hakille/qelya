use std::time::Instant;

use serde::{Deserialize, Serialize};
use wasmtime::{Caller, Config, Engine, Extern, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, Trap};

use crate::error::SandboxError;
use crate::manifest::LiquidServiceManifest;

/// Result of a single isolated WebAssembly plugin execution inside [`WasmSandbox`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginExecutionResult {
    pub service_id: String,
    pub action: String,
    pub output_json: serde_json::Value,
    pub fuel_budget: u64,
    pub fuel_consumed: u64,
    pub duration_us: u64,
    pub egress_checks: Vec<(String, bool)>,
}

struct SandboxState {
    limits: StoreLimits,
    allowed_hosts: Vec<String>,
    egress_checks: Vec<(String, bool)>,
}

/// Capability-based Wasmtime sandbox with deterministic fuel metering, linear memory ceilings,
/// and zero-ambient-authority egress capability checks.
pub struct WasmSandbox {
    engine: Engine,
}

impl WasmSandbox {
    /// Initializes a Wasmtime [`Engine`] configured with deterministic fuel metering enabled.
    pub fn new() -> Result<Self, SandboxError> {
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config)
            .map_err(|err| SandboxError::WasmCompilation(format!("failed to create engine: {err}")))?;
        Ok(Self { engine })
    }

    /// Parses WebAssembly Text (WAT) and compiles it into a validated Wasmtime [`Module`].
    pub fn compile_wat(&self, wat_source: &str) -> Result<Module, SandboxError> {
        let wasm_bytes =
            wat::parse_str(wat_source).map_err(|err| SandboxError::WatCompilation(err.to_string()))?;
        self.compile_wasm(&wasm_bytes)
    }

    /// Compiles raw WebAssembly binary bytes into a validated Wasmtime [`Module`].
    pub fn compile_wasm(&self, wasm_bytes: &[u8]) -> Result<Module, SandboxError> {
        Module::new(&self.engine, wasm_bytes)
            .map_err(|err| SandboxError::WasmCompilation(err.to_string()))
    }

    /// Executes a compiled plugin [`Module`] in a fresh, isolated [`Store`] bounded by the
    /// manifest's `max_fuel`, `max_memory_bytes`, and `allowed_hosts` capabilities.
    ///
    /// Plugin ABI:
    /// - Imports optional `env::check_egress_allowed(ptr: i32, len: i32) -> i32`
    /// - Exports `memory` (linear memory)
    /// - Exports `execute_action(action_id: i32, param_i32: i32) -> i64` returning `(ptr << 32) | len`
    pub fn execute(
        &self,
        manifest: &LiquidServiceManifest,
        module: &Module,
        action_name: &str,
        action_id: i32,
        param_i32: i32,
    ) -> Result<PluginExecutionResult, SandboxError> {
        let started = Instant::now();

        let limits = StoreLimitsBuilder::new()
            .memory_size(manifest.max_memory_bytes)
            .instances(1)
            .tables(1)
            .memories(1)
            .build();

        let state = SandboxState {
            limits,
            allowed_hosts: manifest.allowed_hosts.clone(),
            egress_checks: Vec::new(),
        };

        let mut store = Store::new(&self.engine, state);
        store.limiter(|s| &mut s.limits);
        store
            .set_fuel(manifest.max_fuel)
            .map_err(|err| SandboxError::ExecutionFailed(format!("failed to set fuel: {err}")))?;

        let mut linker = Linker::new(&self.engine);
        linker
            .func_wrap(
                "env",
                "check_egress_allowed",
                |mut caller: Caller<'_, SandboxState>, ptr: i32, len: i32| -> i32 {
                    handle_egress_check(&mut caller, ptr, len)
                },
            )
            .map_err(|err| SandboxError::Instantiation(err.to_string()))?;

        let instance = linker.instantiate(&mut store, module).map_err(|err| {
            if let Some(Trap::OutOfFuel) = err.downcast_ref::<Trap>() {
                return SandboxError::FuelExhausted {
                    service_id: manifest.service_id.clone(),
                    action: action_name.to_string(),
                    fuel_budget: manifest.max_fuel,
                };
            }
            let msg = err.to_string();
            if msg.contains("memory minimum size")
                || msg.contains("exceeds memory limits")
                || msg.contains("memory size")
            {
                return SandboxError::MemoryLimitExceeded {
                    service_id: manifest.service_id.clone(),
                    action: action_name.to_string(),
                    max_memory_bytes: manifest.max_memory_bytes,
                };
            }
            SandboxError::Instantiation(msg)
        })?;

        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| SandboxError::MissingExport("memory".to_string()))?;

        let execute_action = instance
            .get_typed_func::<(i32, i32), i64>(&mut store, "execute_action")
            .map_err(|_| {
                SandboxError::MissingExport(
                    "execute_action(action_id: i32, param_i32: i32) -> i64".to_string(),
                )
            })?;

        let packed = match execute_action.call(&mut store, (action_id, param_i32)) {
            Ok(val) => val,
            Err(err) => {
                if let Some(trap) = err.downcast_ref::<Trap>() {
                    if *trap == Trap::OutOfFuel {
                        return Err(SandboxError::FuelExhausted {
                            service_id: manifest.service_id.clone(),
                            action: action_name.to_string(),
                            fuel_budget: manifest.max_fuel,
                        });
                    }
                    return Err(SandboxError::Trap {
                        service_id: manifest.service_id.clone(),
                        action: action_name.to_string(),
                        trap: trap.to_string(),
                    });
                }
                if store.get_fuel().ok() == Some(0) {
                    return Err(SandboxError::FuelExhausted {
                        service_id: manifest.service_id.clone(),
                        action: action_name.to_string(),
                        fuel_budget: manifest.max_fuel,
                    });
                }
                return Err(SandboxError::ExecutionFailed(err.to_string()));
            }
        };

        let packed_u64 = packed as u64;
        let ptr = (packed_u64 >> 32) as u32;
        let len = (packed_u64 & 0xFFFF_FFFF) as u32;

        let mem_bytes = memory.data(&store);
        let start = ptr as usize;
        let end = start
            .checked_add(len as usize)
            .ok_or(SandboxError::InvalidOutputPointer {
                ptr,
                len,
                memory_len: mem_bytes.len(),
            })?;
        if end > mem_bytes.len() {
            return Err(SandboxError::InvalidOutputPointer {
                ptr,
                len,
                memory_len: mem_bytes.len(),
            });
        }

        let json_str = std::str::from_utf8(&mem_bytes[start..end])?;
        let output_json: serde_json::Value = serde_json::from_str(json_str)?;

        let remaining_fuel = store.get_fuel().unwrap_or(0);
        let fuel_consumed = manifest.max_fuel.saturating_sub(remaining_fuel);
        let duration_us = started.elapsed().as_micros() as u64;
        let egress_checks = store.into_data().egress_checks;

        Ok(PluginExecutionResult {
            service_id: manifest.service_id.clone(),
            action: action_name.to_string(),
            output_json,
            fuel_budget: manifest.max_fuel,
            fuel_consumed,
            duration_us,
            egress_checks,
        })
    }
}

fn handle_egress_check(caller: &mut Caller<'_, SandboxState>, ptr: i32, len: i32) -> i32 {
    if ptr < 0 || len < 0 {
        caller
            .data_mut()
            .egress_checks
            .push(("<invalid-ptr>".to_string(), false));
        return 0;
    }

    let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
        caller
            .data_mut()
            .egress_checks
            .push(("<missing-memory>".to_string(), false));
        return 0;
    };

    let start = ptr as usize;
    let byte_len = len as usize;
    let Some(end) = start.checked_add(byte_len) else {
        caller
            .data_mut()
            .egress_checks
            .push(("<overflow-ptr>".to_string(), false));
        return 0;
    };

    let mem_data = memory.data(&*caller);
    if end > mem_data.len() {
        caller
            .data_mut()
            .egress_checks
            .push(("<oob-ptr>".to_string(), false));
        return 0;
    }

    let host = match std::str::from_utf8(&mem_data[start..end]) {
        Ok(valid) => valid.to_string(),
        Err(_) => {
            caller
                .data_mut()
                .egress_checks
                .push(("<invalid-utf8>".to_string(), false));
            return 0;
        }
    };

    let allowed = caller
        .data()
        .allowed_hosts
        .iter()
        .any(|allowed_host| allowed_host.eq_ignore_ascii_case(&host));

    caller.data_mut().egress_checks.push((host, allowed));
    if allowed {
        1
    } else {
        0
    }
}
