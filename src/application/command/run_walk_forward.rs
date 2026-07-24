/// Walk-forward is a mode of `RunOptimization` (see
/// `RunOptimizationRequestDto.{walk_forward,walk_forward_windows}`), not
/// a separate RPC — there is no dedicated wire request to alias here.
/// This command exists as the shape `RunOptimizationUseCase` would build
/// internally to drive `domain::simulation::{generate_windows,
/// aggregate_out_of_sample}` once walk-forward evaluation is wired all
/// the way through (tracked as a follow-up — the domain algorithms
/// themselves are already implemented and tested in
/// `domain::simulation::walk_forward`).
#[derive(Debug, Clone, Copy)]
pub struct RunWalkForwardCommand {
    pub windows: u32,
    pub rolling: bool,
}
