-- Backtest and optimization job records. `result`/`error_message` are
-- populated once the job (run via `TaskExecutor::run_blocking` in a
-- background task, see `application::usecase::{run_backtest,
-- run_optimization}`) completes or fails; `status` transitions
-- QUEUED -> RUNNING -> {COMPLETED, FAILED, CANCELLED}.
--
-- `result` stores the domain `BacktestResult`/`OptimizationResult`
-- serialized as JSON (see the `Serialize`/`Deserialize` derives on
-- those types, documented as a narrow, deliberate exception to
-- "domain avoids serde" — see docs/decisions).

CREATE TABLE IF NOT EXISTS backtests (
    backtest_id UUID PRIMARY KEY,
    status TEXT NOT NULL,
    result JSONB,
    error_message TEXT,
    candles_processed BIGINT NOT NULL DEFAULT 0,
    total_candles BIGINT NOT NULL DEFAULT 0,
    trades_so_far BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS optimizations (
    optimization_id UUID PRIMARY KEY,
    status TEXT NOT NULL,
    result JSONB,
    error_message TEXT,
    iterations_evaluated INTEGER NOT NULL DEFAULT 0,
    total_iterations INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ
);

-- Training records: created at decision time (`EvaluateSignal`), updated
-- as `RegisterDecisionOutcome` and label computation arrive. This is the
-- table that must survive a process restart — outcomes can arrive
-- minutes to days after the original decision (see
-- docs/decisions on why Postgres is effectively required, not optional,
-- once this flow is exercised).
CREATE TABLE IF NOT EXISTS training_records (
    record_id UUID PRIMARY KEY,
    decision_id UUID NOT NULL UNIQUE,
    symbol TEXT NOT NULL,
    timeframe TEXT NOT NULL,
    observation_timestamp TIMESTAMPTZ NOT NULL,
    payload JSONB NOT NULL,
    outcome_registered_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_training_records_symbol_tf_obs
    ON training_records (symbol, timeframe, observation_timestamp);
